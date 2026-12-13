// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::{CStr, c_void};
use std::mem::size_of;
use std::ptr::{copy_nonoverlapping, null, null_mut};
use std::slice::{from_raw_parts, from_raw_parts_mut};

use crate::error::ErrorKind;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

pub trait CBorrowed {
    type Borrowed: ?Sized;

    fn from_borrowed(value: &Self::Borrowed) -> Self;

    /// # Safety
    /// `self` must currently hold a valid, validated view onto `Self::Borrowed` (e.g. checked via
    /// `validate()`) for the lifetime of the returned reference.
    unsafe fn as_borrowed(&self) -> &Self::Borrowed;
}

pub trait COwned {
    type Owned;

    fn from_owned(value: Self::Owned) -> Self;

    /// # Safety
    /// `self` must actually own the memory it represents (produced via `from_owned`, not a borrowed/
    /// foreign view), since this consumes it and hands ownership to the returned value.
    unsafe fn into_owned(self) -> Self::Owned;
}

pub trait CValidatable {
    /// # Safety
    /// Same contract as the inherent `validate()` this forwards to — the receiver must be a
    /// freshly-received C-ABI struct that hasn't yet been trusted for reads.
    unsafe fn validate(&self) -> Result<(), ErrorKind>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CSlice {
    pub ptr: *const u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CVec<Element> {
    pub ptr: *mut Element,
    pub len: usize,
}

impl CSlice {
    /// # Safety
    /// `self.ptr`, if non-null, must point to at least `self.len + 1` readable bytes, the last of which
    /// is the NUL terminator, valid for the lifetime of the returned reference.
    pub unsafe fn as_cstr(&self) -> Result<&CStr, ErrorKind> {
        if self.ptr.is_null() {
            return Err(ErrorKind::InvalidEntry);
        }
        let bytes = unsafe { from_raw_parts(self.ptr, self.len + 1) };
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

    pub fn from_slice(slice: Option<&[u8]>) -> CSlice {
        match slice {
            None => CSlice { ptr: null(), len: 0 },
            Some(string) => CSlice {
                ptr: string.as_ptr(),
                len: string.len(),
            },
        }
    }

    /// # Safety
    /// Same contract as `as_cstr` — this is the entry point that checks an untrusted, C-supplied
    /// slice is safe to read further.
    pub unsafe fn validate(&self) -> Result<(), ErrorKind> {
        unsafe { self.as_cstr().map(|_| ()) }
    }

    /// # Safety
    /// Same contract as `free_cslice`.
    pub unsafe fn free(&self) {
        unsafe { free_cslice(self) }
    }
}

impl Default for CSlice {
    fn default() -> Self {
        CSlice { ptr: null(), len: 0 }
    }
}

impl CBorrowed for CSlice {
    type Borrowed = [u8];

    fn from_borrowed(value: &[u8]) -> Self {
        CSlice::from_slice(Some(value))
    }

    unsafe fn as_borrowed(&self) -> &[u8] {
        unsafe { self.as_slice() }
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
        let len = value.len();
        let ptr = unsafe { alloc_bytes(len + 1) };

        unsafe {
            copy_nonoverlapping(value.as_ptr(), ptr, len);
            *ptr.add(len) = 0;
        }

        CSlice { ptr, len }
    }

    unsafe fn into_owned(self) -> Vec<u8> {
        let owned = unsafe { self.as_slice() }.to_vec();
        unsafe { free_cslice(&self) };
        owned
    }
}

impl From<Option<String>> for CSlice {
    fn from(value: Option<String>) -> Self {
        match value {
            Some(value) => CSlice::from_owned(value.into_bytes()),
            None => CSlice { ptr: null(), len: 0 },
        }
    }
}

impl From<Option<&str>> for CSlice {
    fn from(value: Option<&str>) -> Self {
        match value {
            Some(value) => CSlice::from_owned(value.as_bytes().to_vec()),
            None => CSlice { ptr: null(), len: 0 },
        }
    }
}

impl<Element> CVec<Element> {
    /// # Safety
    /// `self.ptr`, if non-null, must point to `self.len` valid, initialized `Element` values — this is the
    /// entry point that checks an untrusted, C-supplied vector is safe to read further.
    pub unsafe fn validate(&self) -> Result<(), ErrorKind> {
        if self.ptr.is_null() && self.len > 0 {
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
    pub unsafe fn free(&self) {
        unsafe { free_cvec(self) }
    }

    /// # Safety
    /// Same contract as `free_cvec_owning`.
    pub unsafe fn free_owning(&self, free_elem: impl FnMut(&Element)) {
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

impl<Element> CBorrowed for CVec<Element> {
    type Borrowed = [Element];

    fn from_borrowed(value: &[Element]) -> Self {
        CVec {
            ptr: value.as_ptr() as *mut Element,
            len: value.len(),
        }
    }

    unsafe fn as_borrowed(&self) -> &[Element] {
        unsafe { self.as_slice() }
    }
}

impl<'vec, CElement, Element> TryFrom<&'vec CVec<CElement>> for Vec<Element>
where
    Element: TryFrom<&'vec CElement>,
    Element::Error: From<ErrorKind>,
{
    type Error = Element::Error;

    fn try_from(vec: &'vec CVec<CElement>) -> Result<Self, Element::Error> {
        unsafe { vec.validate()? };
        unsafe { vec.as_slice() }.iter().map(Element::try_from).collect()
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

        unsafe { free_cvec(&self) };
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
/// The returned pointer (if non-null) holds `count` uninitialized bytes allocated via the C allocator.
/// The caller must fully initialize it before reading, and must free it through a matching helper
/// (`free_cslice`/`free_cvec`) exactly once.
pub unsafe fn alloc_bytes(count: usize) -> *mut u8 {
    if count == 0 {
        return null_mut();
    }
    unsafe { malloc(count) as *mut u8 }
}

/// # Safety
/// `string.ptr` must be null or have been allocated via `alloc_bytes`/`CSlice::from_owned`, and must not
/// be freed more than once.
pub unsafe fn free_cslice(string: &CSlice) {
    if string.ptr.is_null() {
        return;
    }
    unsafe { free(string.ptr as *mut c_void) };
}

/// # Safety
/// `array.ptr` must be null or point to `array.len` elements of `Element` allocated via `alloc_bytes`/`CVec::from_owned`,
/// and must not be freed more than once.
pub unsafe fn free_cvec<Element>(array: &CVec<Element>) {
    if array.ptr.is_null() || array.len == 0 {
        return;
    }
    unsafe { free(array.ptr as *mut c_void) };
}

/// # Safety
/// Same contract as `free_cvec`. `free_elem` must fully release any resources owned by each element
/// before the backing buffer itself is freed.
pub unsafe fn free_cvec_owning<Element>(array: &CVec<Element>, mut free_elem: impl FnMut(&Element)) {
    if array.ptr.is_null() || array.len == 0 {
        return;
    }
    unsafe {
        let slice = from_raw_parts(array.ptr, array.len);
        for element in slice {
            free_elem(element);
        }
        free(array.ptr as *mut c_void);
    }
}
