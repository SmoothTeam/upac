// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use upac_macro::{CFree, CNew, CTryToRust, CValidate, RustToC};

use super::{CRequestBase, RequestBase};

use crate::error::ErrorKind;
use crate::ffi::{COwned, CSlice, CVec};
use crate::package::{CStorageId, StorageId};

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CInstallRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub packages: CVec<CSlice>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct InstallRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub packages: Vec<&'data str>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CUpdateRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub packages: CVec<CSlice>,

    pub allow_downgrade: bool,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct UpdateRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub packages: Vec<&'data str>,

    pub allow_downgrade: bool,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CUninstallRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub packages: CVec<CStorageId>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct UninstallRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub packages: Vec<StorageId>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CRollbackRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[non_empty]
    pub digest: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct RollbackRequest<'data> {
    pub base: RequestBase<'data>,
    pub digest: &'data str,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CFileTransfer {
    pub struct_size: usize,

    #[non_empty]
    pub source: CSlice,
    #[non_empty]
    pub target: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct FileTransfer<'data> {
    pub source: &'data str,
    pub target: &'data str,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CAttachRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub files: CVec<CFileTransfer>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct AttachRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub files: Vec<FileTransfer<'data>>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CDetachRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub files: CVec<CSlice>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DetachRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub files: Vec<&'data str>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CGcRequest {
    pub struct_size: usize,
    pub base: CRequestBase,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct GcRequest<'data> {
    pub base: RequestBase<'data>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CMimeSyncRequest {
    pub struct_size: usize,
    pub base: CRequestBase,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct MimeSyncRequest<'data> {
    pub base: RequestBase<'data>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CPinRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[non_empty]
    pub digest: CSlice,

    pub pinned: bool,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct PinRequest<'data> {
    pub base: RequestBase<'data>,
    pub digest: &'data str,
    pub pinned: bool,
}
