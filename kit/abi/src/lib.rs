// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering as AtomicOrdering};

use up_macro_kit::{CEnum, CFree, RustToC};

use self::error::{CError, ErrorKind};
use self::ffi::CSlice;
use self::request::{CBootPluginEntryRequest, CBootPluginInstallRequest, CDecodeRequest};

pub mod entry;
pub mod error;
pub mod export;
pub mod ffi;
pub mod package;
pub mod plugin;
pub mod request;
pub mod state;

pub const LIB_ABI_VERSION: u32 = 4;
pub const BOOT_ABI_VERSION: u32 = 4;
pub const DECODE_ABI_VERSION: u32 = 4;
pub const SETUP_ABI_VERSION: u32 = 3;

pub const SUCCESS_STATUS: i32 = 0;
pub const FAILURE_STATUS: i32 = -1;

pub type HookMessageFn = unsafe extern "C" fn(event: *const CProgressEvent, ctx: *mut c_void);

pub type DecodeFn = unsafe extern "C" fn(request: *mut CDecodeRequest, err_out: *mut CError) -> i32;

pub type BootInstallFn = unsafe extern "C" fn(request: *const CBootPluginInstallRequest, err_out: *mut CError) -> i32;

pub type BootEntryFn = unsafe extern "C" fn(request: *const CBootPluginEntryRequest, err_out: *mut CError) -> i32;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum BootResourceKind {
    Bls = 0,
    Uki = 1,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum FileDiffKind {
    Added = 0,
    Removed = 1,
    Modified = 2,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum PackageDiffKind {
    Added = 0,
    Removed = 1,
    Modified = 2,
    FilesChanged = 3,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum FsKind {
    Ext4 = 0,
    Btrfs = 1,
    Xfs = 2,
    Vfat = 3,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum PartitionKind {
    Esp = 0,
    Root = 1,
    Linux = 2,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum InitramfsGenerator {
    Dracut = 0,
    Mkinitcpio = 1,
}

#[repr(transparent)]
#[derive(Debug, Default)]
pub struct CancelToken(AtomicU8);

impl CancelToken {
    pub const fn new() -> Self {
        CancelToken(AtomicU8::new(0))
    }

    pub fn cancel(&self) {
        self.0.store(1, AtomicOrdering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(AtomicOrdering::Acquire) != 0
    }

    fn as_ptr(&self) -> *const AtomicU8 {
        &self.0
    }

    unsafe fn from_ptr<'token>(pointer: *const AtomicU8) -> Result<&'token CancelToken, ErrorKind> {
        unsafe { pointer.cast::<CancelToken>().as_ref() }.ok_or(ErrorKind::InvalidEntry)
    }
}

#[repr(C)]
#[derive(CFree)]
pub struct CProgressEvent {
    pub struct_size: usize,
    pub stage: u32,
    pub subject: CSlice,
    pub current: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, RustToC)]
pub struct ProgressEvent<'event> {
    pub stage: u32,
    pub subject: Option<&'event str>,
    pub current: u64,
    pub total: u64,
}
