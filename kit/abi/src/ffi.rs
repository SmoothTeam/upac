// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::alloc::{Layout, handle_alloc_error};
use std::ffi::{CStr, c_void};
use std::marker::PhantomData;
use std::mem::size_of;
use std::ptr::{copy_nonoverlapping, null, null_mut, read};
use std::slice::{from_raw_parts, from_raw_parts_mut};
use std::str::from_utf8;
use std::sync::atomic::AtomicU8;

use up_macro_kit::CLayout;

use crate::error::ErrorKind;
use crate::request::{CreateFileFn, FinishFileFn};
use crate::{DecodeFn, HookMessageFn};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

pub trait COwned {
    type Owned;

    fn from_owned(value: Self::Owned) -> Self;

    /// # Safety
    /// `self` must actually own the memory it represents (produced via `from_owned`, not a borrowed/
    /// foreign view), since this consumes it and hands ownership to the returned value.
    unsafe fn into_owned(self) -> Self::Owned;
}

pub trait IntoC {
    type C;

    fn into_c(self) -> Self::C;
}

pub trait FromC<'data>: Sized {
    type C;

    fn from_c(value: &'data Self::C) -> Result<Self, ErrorKind>;

    /// # Safety
    /// `value` must already be validated, e.g. by the `validate()` of the struct that contains it.
    unsafe fn from_c_unchecked(value: &'data Self::C) -> Result<Self, ErrorKind> {
        Self::from_c(value)
    }
}

pub trait CFreeable: Sized {
    /// # Safety
    /// The receiver must own the memory it points to and must not be freed more than once.
    unsafe fn free(self);
}

pub trait CValidatable {
    /// # Safety
    /// Same contract as the inherent `validate()` this forwards to — the receiver must be a
    /// freshly-received C-ABI struct that hasn't yet been trusted for reads.
    unsafe fn validate(&self) -> Result<(), ErrorKind>;

    fn is_none_marker(&self) -> bool {
        false
    }
}

#[repr(C)]
#[derive(CLayout)]
#[abi(lib = 4, boot = 4, decode = 4, setup = 3, size = 16, layout = 0xbe7fa9111c56d7a4)]
pub struct CSlice {
    pub ptr: *const u8,
    pub len: usize,
}

#[repr(C)]
#[derive(CLayout)]
#[abi(lib = 4, decode = 4, layout = 0x3cac1a3984940882)]
pub struct CVec<Element> {
    pub ptr: *mut Element,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, CLayout)]
#[abi(lib = 4, boot = 4, decode = 4, setup = 3, size = 16, layout = 0xbe7fa9111c56d7a4)]
pub struct CSliceRef<'data> {
    ptr: *const u8,
    len: usize,
    lifetime: PhantomData<&'data CStr>,
}

#[repr(C)]
#[derive(CLayout)]
#[abi(lib = 4, decode = 4, layout = 0x176da3386dac135b)]
pub struct CVecRef<'data, Element> {
    ptr: *const Element,
    len: usize,
    lifetime: PhantomData<&'data [Element]>,
}

impl CSlice {
    fn copy_from(bytes: &[u8]) -> CSlice {
        let len = bytes.len();
        let ptr = unsafe { alloc_bytes(len + 1) };

        unsafe {
            copy_nonoverlapping(bytes.as_ptr(), ptr, len);
            *ptr.add(len) = 0;
        }

        CSlice { ptr, len }
    }

    /// # Safety
    /// `self.ptr`, if non-null, must point to at least `self.len + 1` readable bytes, the last of which
    /// is the NUL terminator, valid for the lifetime of the returned reference.
    pub unsafe fn as_cstr(&self) -> Result<&CStr, ErrorKind> {
        if self.ptr.is_null() {
            return Err(ErrorKind::InvalidEntry);
        }
        let size = self
            .len
            .checked_add(1)
            .filter(|&size| size <= isize::MAX as usize)
            .ok_or(ErrorKind::InvalidEntry)?;
        let bytes = unsafe { from_raw_parts(self.ptr, size) };
        Ok(CStr::from_bytes_with_nul(bytes)?)
    }

    /// # Safety
    /// `self.ptr`, if non-null, must point to at least `self.len` readable bytes valid for the lifetime
    /// of the returned reference.
    pub unsafe fn as_slice(&self) -> &[u8] {
        if self.ptr.is_null() {
            return &[];
        }
        unsafe { from_raw_parts(self.ptr, self.len) }
    }

    /// # Safety
    /// Same contract as `as_cstr`.
    pub unsafe fn as_str(&self) -> Result<&str, ErrorKind> {
        Ok(unsafe { self.as_cstr()?.to_str()? })
    }

    /// # Safety
    /// Same contract as `as_cstr` — this is the entry point that checks an untrusted, C-supplied
    /// slice is safe to read further.
    pub unsafe fn validate(&self) -> Result<(), ErrorKind> {
        unsafe { self.as_cstr().map(|_| ()) }
    }

    /// # Safety
    /// Same contract as `free_cslice`.
    pub unsafe fn free(self) {
        unsafe { free_cslice(self) }
    }
}

impl Default for CSlice {
    fn default() -> Self {
        CSlice { ptr: null(), len: 0 }
    }
}

impl<'slice> TryFrom<&'slice CSlice> for &'slice str {
    type Error = ErrorKind;

    fn try_from(slice: &'slice CSlice) -> Result<Self, ErrorKind> {
        unsafe { slice.as_str() }
    }
}

impl<'slice> TryFrom<&'slice CSlice> for Option<&'slice str> {
    type Error = ErrorKind;

    fn try_from(slice: &'slice CSlice) -> Result<Self, ErrorKind> {
        if slice.ptr.is_null() {
            return Ok(None);
        }
        Ok(Some(slice.try_into()?))
    }
}

impl COwned for CSlice {
    type Owned = Vec<u8>;

    fn from_owned(value: Vec<u8>) -> Self {
        CSlice::copy_from(&value)
    }

    unsafe fn into_owned(self) -> Vec<u8> {
        let owned = unsafe { self.as_slice() }.to_vec();
        unsafe { free_cslice(self) };
        owned
    }
}

impl From<Option<String>> for CSlice {
    fn from(value: Option<String>) -> Self {
        match value {
            Some(value) => CSlice::copy_from(value.as_bytes()),
            None => CSlice::default(),
        }
    }
}

impl From<Option<&str>> for CSlice {
    fn from(value: Option<&str>) -> Self {
        match value {
            Some(value) => CSlice::copy_from(value.as_bytes()),
            None => CSlice::default(),
        }
    }
}

impl<'data> CSliceRef<'data> {
    pub fn new(value: &'data CStr) -> Self {
        CSliceRef {
            ptr: value.as_ptr().cast(),
            len: value.count_bytes(),
            lifetime: PhantomData,
        }
    }

    pub fn as_cstr(&self) -> &'data CStr {
        unsafe { CStr::from_bytes_with_nul_unchecked(from_raw_parts(self.ptr, self.len + 1)) }
    }

    pub fn as_slice(&self) -> &'data [u8] {
        unsafe { from_raw_parts(self.ptr, self.len) }
    }

    pub fn as_str(&self) -> Result<&'data str, ErrorKind> {
        Ok(self.as_cstr().to_str()?)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<'data> From<&'data CStr> for CSliceRef<'data> {
    fn from(value: &'data CStr) -> Self {
        CSliceRef::new(value)
    }
}

impl<'data, Element> CVecRef<'data, Element> {
    pub fn new(value: &'data [Element]) -> Self {
        CVecRef {
            ptr: value.as_ptr(),
            len: value.len(),
            lifetime: PhantomData,
        }
    }

    pub fn as_slice(&self) -> &'data [Element] {
        unsafe { from_raw_parts(self.ptr, self.len) }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<Element> Clone for CVecRef<'_, Element> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Element> Copy for CVecRef<'_, Element> {}

impl<'data, Element> From<&'data [Element]> for CVecRef<'data, Element> {
    fn from(value: &'data [Element]) -> Self {
        CVecRef::new(value)
    }
}

impl<Element> CVec<Element> {
    fn validate_header(&self) -> Result<(), ErrorKind> {
        if self.ptr.is_null() && self.len > 0 {
            return Err(ErrorKind::InvalidEntry);
        }
        if self.len > isize::MAX as usize / size_of::<Element>().max(1) {
            return Err(ErrorKind::InvalidEntry);
        }
        if self.len > 0 && !self.ptr.is_aligned() {
            return Err(ErrorKind::InvalidEntry);
        }
        Ok(())
    }

    /// # Safety
    /// `self.ptr`, if non-null, must point to `self.len` valid, initialized `Element` values for the lifetime
    /// of the returned slice.
    pub unsafe fn as_slice(&self) -> &[Element] {
        if self.ptr.is_null() || self.len == 0 {
            return &[];
        }
        unsafe { from_raw_parts(self.ptr, self.len) }
    }

    /// # Safety
    /// Same contract as `as_slice`, plus the caller must guarantee exclusive access — no other live
    /// reference to this buffer — for the lifetime of the returned slice.
    pub unsafe fn as_mut_slice(&mut self) -> &mut [Element] {
        if self.ptr.is_null() || self.len == 0 {
            return &mut [];
        }
        unsafe { from_raw_parts_mut(self.ptr, self.len) }
    }

    /// # Safety
    /// Same contract as `free_cvec`.
    unsafe fn free_buffer(self) {
        unsafe { free_cvec(self) }
    }

    /// # Safety
    /// Same contract as `free_cvec_owning`.
    pub unsafe fn free_owning(self, free_elem: impl FnMut(Element)) {
        unsafe { free_cvec_owning(self, free_elem) }
    }
}

impl<Element> Default for CVec<Element> {
    fn default() -> Self {
        CVec {
            ptr: null_mut(),
            len: 0,
        }
    }
}

impl<'vec, Element> TryFrom<&'vec CVec<Element::C>> for Vec<Element>
where
    Element: FromC<'vec>,
    Element::C: CValidatable,
{
    type Error = ErrorKind;

    fn try_from(vec: &'vec CVec<Element::C>) -> Result<Self, ErrorKind> {
        Self::from_c(vec)
    }
}

impl<Element> COwned for CVec<Element> {
    type Owned = Vec<Element>;

    fn from_owned(mut value: Vec<Element>) -> Self {
        let len = value.len();
        if len == 0 {
            return CVec {
                ptr: null_mut(),
                len: 0,
            };
        }

        let ptr = unsafe { alloc_bytes(len * size_of::<Element>()) } as *mut Element;
        unsafe {
            copy_nonoverlapping(value.as_ptr(), ptr, len);
            value.set_len(0);
        }

        CVec { ptr, len }
    }

    unsafe fn into_owned(self) -> Vec<Element> {
        let mut owned = Vec::with_capacity(self.len);

        if !self.ptr.is_null() && self.len > 0 {
            unsafe {
                copy_nonoverlapping(self.ptr, owned.as_mut_ptr(), self.len);
                owned.set_len(self.len);
            }
        }

        unsafe { self.free_buffer() };
        owned
    }
}

pub fn check_size<Element>(struct_size: usize) -> Result<(), ErrorKind> {
    if struct_size != size_of::<Element>() {
        return Err(ErrorKind::AbiMismatch);
    }
    Ok(())
}

/// # Safety
/// The returned pointer is null only when `count == 0`; otherwise it holds `count` uninitialized bytes
/// allocated via the C allocator. Allocation failure aborts the process via `handle_alloc_error`.
/// The caller must fully initialize it before reading, and must free it through a matching helper
/// (`free_cslice`/`free_cvec`) exactly once.
pub unsafe fn alloc_bytes(count: usize) -> *mut u8 {
    if count == 0 {
        return null_mut();
    }
    let ptr = unsafe { malloc(count) as *mut u8 };
    if ptr.is_null() {
        handle_alloc_error(Layout::from_size_align(count, 1).unwrap_or(Layout::new::<u8>()));
    }
    ptr
}

/// # Safety
/// `string.ptr` must be null or have been allocated via `alloc_bytes`/`CSlice::from_owned`, and must not
/// be freed more than once.
pub unsafe fn free_cslice(string: CSlice) {
    if string.ptr.is_null() {
        return;
    }
    unsafe { free(string.ptr as *mut c_void) };
}

/// # Safety
/// `array.ptr` must be null or point to `array.len` elements of `Element` allocated via `alloc_bytes`/`CVec::from_owned`,
/// and must not be freed more than once.
pub unsafe fn free_cvec<Element>(array: CVec<Element>) {
    if array.ptr.is_null() {
        return;
    }
    unsafe { free(array.ptr as *mut c_void) };
}

/// # Safety
/// Same contract as `free_cvec`. `free_elem` must fully release any resources owned by each element
/// before the backing buffer itself is freed.
pub unsafe fn free_cvec_owning<Element>(array: CVec<Element>, mut free_elem: impl FnMut(Element)) {
    if array.ptr.is_null() {
        return;
    }
    unsafe {
        for index in 0..array.len {
            free_elem(read(array.ptr.add(index)));
        }
        free(array.ptr as *mut c_void);
    }
}

macro_rules! plain_c_types {
    ($($ty:ty),* $(,)?) => {
        $(
            impl IntoC for $ty {
                type C = $ty;

                fn into_c(self) -> $ty {
                    self
                }
            }

            impl<'data> FromC<'data> for $ty {
                type C = $ty;

                fn from_c(value: &'data $ty) -> Result<$ty, ErrorKind> {
                    Ok(*value)
                }
            }

            impl CValidatable for $ty {
                unsafe fn validate(&self) -> Result<(), ErrorKind> {
                    Ok(())
                }
            }

            impl CFreeable for $ty {
                unsafe fn free(self) {}
            }
        )*
    };
}

plain_c_types!(
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    f32,
    f64,
    *mut c_void,
    *const AtomicU8,
    Option<HookMessageFn>,
);

macro_rules! required_c_fns {
    ($($ty:ty),* $(,)?) => {
        $(
            impl IntoC for $ty {
                type C = Option<$ty>;

                fn into_c(self) -> Option<$ty> {
                    Some(self)
                }
            }

            impl<'data> FromC<'data> for $ty {
                type C = Option<$ty>;

                fn from_c(value: &'data Option<$ty>) -> Result<$ty, ErrorKind> {
                    value.ok_or(ErrorKind::InvalidEntry)
                }
            }

            impl CValidatable for Option<$ty> {
                unsafe fn validate(&self) -> Result<(), ErrorKind> {
                    match self {
                        Some(_) => Ok(()),
                        None => Err(ErrorKind::InvalidEntry),
                    }
                }
            }

            impl CFreeable for Option<$ty> {
                unsafe fn free(self) {}
            }
        )*
    };
}

required_c_fns!(DecodeFn, CreateFileFn, FinishFileFn);

#[repr(transparent)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CBool(u8);

impl From<bool> for CBool {
    fn from(value: bool) -> Self {
        CBool(u8::from(value))
    }
}

impl TryFrom<CBool> for bool {
    type Error = ErrorKind;

    fn try_from(value: CBool) -> Result<Self, ErrorKind> {
        match value.0 {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ErrorKind::InvalidEntry),
        }
    }
}

impl IntoC for bool {
    type C = CBool;

    fn into_c(self) -> CBool {
        CBool::from(self)
    }
}

impl<'data> FromC<'data> for bool {
    type C = CBool;

    fn from_c(value: &'data CBool) -> Result<bool, ErrorKind> {
        bool::try_from(*value)
    }
}

impl CValidatable for CBool {
    unsafe fn validate(&self) -> Result<(), ErrorKind> {
        bool::try_from(*self).map(|_| ())
    }
}

impl CFreeable for CBool {
    unsafe fn free(self) {}
}

impl<const LENGTH: usize> CValidatable for [u8; LENGTH] {
    unsafe fn validate(&self) -> Result<(), ErrorKind> {
        Ok(())
    }
}

impl<const LENGTH: usize> CFreeable for [u8; LENGTH] {
    unsafe fn free(self) {}
}

impl CValidatable for CSlice {
    unsafe fn validate(&self) -> Result<(), ErrorKind> {
        unsafe { CSlice::validate(self) }
    }

    fn is_none_marker(&self) -> bool {
        self.ptr.is_null()
    }
}

impl CFreeable for CSlice {
    unsafe fn free(self) {
        unsafe { free_cslice(self) }
    }
}

impl<Element: CValidatable> CValidatable for CVec<Element> {
    unsafe fn validate(&self) -> Result<(), ErrorKind> {
        self.validate_header()?;

        for element in unsafe { self.as_slice() } {
            unsafe { element.validate()? };
        }

        Ok(())
    }
}

impl<Element: CFreeable> CFreeable for CVec<Element> {
    unsafe fn free(self) {
        unsafe { free_cvec_owning(self, |element| element.free()) }
    }
}

impl IntoC for String {
    type C = CSlice;

    fn into_c(self) -> CSlice {
        CSlice::copy_from(self.as_bytes())
    }
}

impl IntoC for &str {
    type C = CSlice;

    fn into_c(self) -> CSlice {
        CSlice::copy_from(self.as_bytes())
    }
}

impl IntoC for Option<String> {
    type C = CSlice;

    fn into_c(self) -> CSlice {
        CSlice::from(self)
    }
}

impl IntoC for Option<&str> {
    type C = CSlice;

    fn into_c(self) -> CSlice {
        CSlice::from(self)
    }
}

impl<'data> FromC<'data> for &'data str {
    type C = CSlice;

    fn from_c(value: &'data CSlice) -> Result<Self, ErrorKind> {
        value.try_into()
    }

    unsafe fn from_c_unchecked(value: &'data CSlice) -> Result<Self, ErrorKind> {
        Ok(from_utf8(unsafe { value.as_slice() })?)
    }
}

impl<'data> FromC<'data> for Option<&'data str> {
    type C = CSlice;

    fn from_c(value: &'data CSlice) -> Result<Self, ErrorKind> {
        value.try_into()
    }

    unsafe fn from_c_unchecked(value: &'data CSlice) -> Result<Self, ErrorKind> {
        if value.is_none_marker() {
            return Ok(None);
        }
        Ok(Some(unsafe { <&str>::from_c_unchecked(value)? }))
    }
}

impl<'data> FromC<'data> for String {
    type C = CSlice;

    fn from_c(value: &'data CSlice) -> Result<Self, ErrorKind> {
        <&str>::try_from(value).map(str::to_owned)
    }

    unsafe fn from_c_unchecked(value: &'data CSlice) -> Result<Self, ErrorKind> {
        unsafe { <&str>::from_c_unchecked(value) }.map(str::to_owned)
    }
}

impl<'data> FromC<'data> for Option<String> {
    type C = CSlice;

    fn from_c(value: &'data CSlice) -> Result<Self, ErrorKind> {
        Option::<&str>::try_from(value).map(|value| value.map(str::to_owned))
    }

    unsafe fn from_c_unchecked(value: &'data CSlice) -> Result<Self, ErrorKind> {
        unsafe { Option::<&str>::from_c_unchecked(value) }.map(|value| value.map(str::to_owned))
    }
}

impl<Element: IntoC> IntoC for Vec<Element> {
    type C = CVec<Element::C>;

    fn into_c(self) -> CVec<Element::C> {
        let len = self.len();
        if len == 0 {
            return CVec { ptr: null_mut(), len: 0 };
        }

        let ptr = unsafe { alloc_bytes(len * size_of::<Element::C>()) } as *mut Element::C;
        for (index, element) in self.into_iter().enumerate() {
            unsafe { ptr.add(index).write(element.into_c()) };
        }

        CVec { ptr, len }
    }
}

impl<'data, Element> FromC<'data> for Vec<Element>
where
    Element: FromC<'data>,
    Element::C: CValidatable,
{
    type C = CVec<Element::C>;

    fn from_c(value: &'data CVec<Element::C>) -> Result<Self, ErrorKind> {
        unsafe { CValidatable::validate(value)? };
        unsafe { Self::from_c_unchecked(value) }
    }

    unsafe fn from_c_unchecked(value: &'data CVec<Element::C>) -> Result<Self, ErrorKind> {
        let elements = unsafe { value.as_slice() };
        let mut owned = Vec::with_capacity(elements.len());
        for element in elements {
            owned.push(unsafe { Element::from_c_unchecked(element)? });
        }
        Ok(owned)
    }
}
