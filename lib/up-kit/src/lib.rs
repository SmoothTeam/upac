// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering as AtomicOrdering};

use upac_macro::{CEnum, CFree, RustToC};

use self::error::ErrorKind;
use self::ffi::CSlice;

pub mod booter;
#[cfg(feature = "sysroot")]
pub mod config;
pub mod decoder;
#[cfg(feature = "sysroot")]
pub mod deploy;
pub mod entry;
pub mod error;
pub mod export;
pub mod ffi;
#[cfg(feature = "hooks")]
pub mod hooks;
#[cfg(feature = "image")]
pub mod image;
pub mod layout {
    include!(concat!(env!("OUT_DIR"), "/layout.rs"));
}
#[cfg(feature = "locale")]
pub mod locale;
pub mod package;
#[cfg(feature = "pki")]
pub mod pki;
pub mod request;
pub mod settings;
pub mod stage;
pub mod state;
#[cfg(feature = "store")]
pub mod store;
#[cfg(feature = "sysroot")]
pub mod sysroot;
pub mod transaction;
#[cfg(feature = "tree")]
pub mod tree;

pub const LIB_ABI_VERSION: u32 = 3;
pub const BOOT_ABI_VERSION: u32 = 3;
pub const DECODER_ABI_VERSION: u32 = 3;
pub const SETUP_ABI_VERSION: u32 = 3;

pub const PLUGIN_SUCCESS_STATUS: i32 = 0;

pub type HookMessageFn = unsafe extern "C" fn(event: *const CProgressEvent, ctx: *mut c_void);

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
