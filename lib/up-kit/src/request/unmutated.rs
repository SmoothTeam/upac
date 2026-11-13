// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use upac_macro::{CFree, CNew, CTryToRust, CValidate, RustToC};

use super::{CRequestBase, RequestBase};

use crate::entry::{
    CConfigSnapshotEntry, CDeployEntry, CDiffFileEntry, CDiffPackageEntry, CSearchFileEntry, CTransactionEntry,
    ConfigSnapshotEntry, DeployEntry, DiffFileEntry, DiffPackageEntry, SearchFileEntry, TransactionEntry,
};
use crate::error::ErrorKind;
use crate::ffi::{COwned, CSlice, CVec};
use crate::package::{CPackageMeta, CStorageId, PackageMeta, StorageId};

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CListPackagesRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[out]
    pub metas: CVec<CPackageMeta>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct ListPackagesRequest<'data> {
    pub base: RequestBase<'data>,

    #[out]
    pub metas: Vec<PackageMeta>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CListDeploysRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[out]
    pub deploys: CVec<CDeployEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct ListDeploysRequest<'data> {
    pub base: RequestBase<'data>,

    #[out]
    pub deploys: Vec<DeployEntry>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CListHistoryRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[optional]
    pub digest: CSlice,

    #[out]
    pub transactions: CVec<CTransactionEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct ListHistoryRequest<'data> {
    pub base: RequestBase<'data>,
    pub digest: Option<&'data str>,

    #[out]
    pub transactions: Vec<TransactionEntry>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CListConfigRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[optional]
    pub digest: CSlice,

    #[out]
    pub snapshots: CVec<CConfigSnapshotEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct ListConfigRequest<'data> {
    pub base: RequestBase<'data>,
    pub digest: Option<&'data str>,

    #[out]
    pub snapshots: Vec<ConfigSnapshotEntry>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CDiffRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    #[optional]
    pub from_digest: CSlice,
    #[optional]
    pub to_digest: CSlice,

    #[out]
    pub packages: CVec<CDiffPackageEntry>,
    #[out]
    pub files: CVec<CDiffFileEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DiffRequest<'data> {
    pub base: RequestBase<'data>,
    pub from_digest: Option<&'data str>,
    pub to_digest: Option<&'data str>,

    #[out]
    pub packages: Vec<DiffPackageEntry>,
    #[out]
    pub files: Vec<DiffFileEntry>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSearchMetaRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub search: CSlice,
    pub is_regex: bool,

    #[out]
    pub metas: CVec<CPackageMeta>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SearchMetaRequest<'data> {
    pub base: RequestBase<'data>,
    pub search: &'data str,
    pub is_regex: bool,

    #[out]
    pub metas: Vec<PackageMeta>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSearchFilesRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub search: CSlice,
    pub is_regex: bool,

    #[out]
    pub files: CVec<CSearchFileEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SearchFilesRequest<'data> {
    pub base: RequestBase<'data>,
    pub search: &'data str,
    pub is_regex: bool,

    #[out]
    pub files: Vec<SearchFileEntry>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSearchInMetaRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub package: CStorageId,
    pub search: CSlice,
    pub is_regex: bool,

    #[out]
    pub metas: CVec<CPackageMeta>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SearchInMetaRequest<'data> {
    pub base: RequestBase<'data>,
    pub package: StorageId,
    pub search: &'data str,
    pub is_regex: bool,

    #[out]
    pub metas: Vec<PackageMeta>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSearchInPackageFilesRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub package: CStorageId,
    pub search: CSlice,
    pub is_regex: bool,

    #[out]
    pub files: CVec<CSearchFileEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SearchInPackageFilesRequest<'data> {
    pub base: RequestBase<'data>,
    pub package: StorageId,
    pub search: &'data str,
    pub is_regex: bool,

    #[out]
    pub files: Vec<SearchFileEntry>,
}
