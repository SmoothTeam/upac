// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::os::raw::c_void;
use std::sync::atomic::AtomicU8;

use up_macro_kit::{CFree, CNew, CTryToRust, CValidate, RustToC};

use crate::error::ErrorKind;
use crate::ffi::{COwned, CSlice, CVec};
use crate::package::{CPackageChecksum, CPackageMeta, CStorageId, PackageChecksum, PackageMeta, StorageId};
use crate::{
    CProgressEvent, CancelToken, DecodeFn, FsKind, HookMessageFn, InitramfsGenerator, PartitionKind, ProgressEvent,
};

use crate::entry::{
    CConfigSnapshotEntry, CDeployEntry, CDiffFileEntry, CDiffPackageEntry, CSearchFileEntry, CTransactionEntry,
    ConfigSnapshotEntry, DeployEntry, DiffFileEntry, DiffPackageEntry, SearchFileEntry, TransactionEntry,
};

pub type CreateFileFn = unsafe extern "C" fn(store_ctx: *mut c_void, fd_out: *mut i32) -> i32;

pub type FinishFileFn =
    unsafe extern "C" fn(store_ctx: *mut c_void, fd: i32, size: u64, object_id_out: *mut [u8; 32]) -> i32;

pub trait Output<'data> {
    type Value;

    fn read_output(&'data self) -> Result<Self::Value, ErrorKind>;
    fn write_output(&mut self, value: Self::Value);
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CRequestBase {
    pub struct_size: usize,

    pub on_hook: Option<HookMessageFn>,
    pub hook_ctx: *mut c_void,

    pub cancel_token: *const AtomicU8,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct RequestBase<'data> {
    pub on_hook: Option<HookMessageFn>,
    pub hook_ctx: *mut c_void,
    pub cancel_token: &'data CancelToken,
}

impl RequestBase<'_> {
    pub fn report_progress(&self, event: &ProgressEvent<'_>) {
        let Some(on_hook) = self.on_hook else {
            return;
        };

        let c_event = CProgressEvent::from(event.clone());
        unsafe { on_hook(&c_event, self.hook_ctx) };
        unsafe { c_event.free() };
    }
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CPackageSource {
    pub struct_size: usize,

    #[non_empty]
    pub path: CSlice,
    pub decode: DecodeFn,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct PackageSource<'data> {
    pub path: &'data str,
    pub decode: DecodeFn,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CInstallRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub packages: CVec<CPackageSource>,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct InstallRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub packages: Vec<PackageSource<'data>>,

    pub retention_depth: u32,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CUpdateRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub subject: CSlice,
    #[optional]
    pub message: CSlice,

    pub packages: CVec<CPackageSource>,

    pub allow_downgrade: bool,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct UpdateRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub packages: Vec<PackageSource<'data>>,

    pub allow_downgrade: bool,

    pub retention_depth: u32,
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

    pub retention_depth: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct UninstallRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub packages: Vec<StorageId>,

    pub retention_depth: u32,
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

    pub retention_depth: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct AttachRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub files: Vec<FileTransfer<'data>>,

    pub retention_depth: u32,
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

    pub retention_depth: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DetachRequest<'data> {
    pub base: RequestBase<'data>,

    pub subject: &'data str,
    pub message: Option<&'data str>,

    pub files: Vec<&'data str>,

    pub retention_depth: u32,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CGcRequest {
    pub struct_size: usize,
    pub base: CRequestBase,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct GcRequest<'data> {
    pub base: RequestBase<'data>,

    pub retention_depth: u32,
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
#[derive(CFree, CNew, CValidate)]
pub struct CDecodeRequest {
    pub struct_size: usize,

    pub package_path: CSlice,

    pub checksum: CPackageChecksum,

    pub create_file: CreateFileFn,
    pub finish_file: FinishFileFn,
    pub store_ctx: *mut c_void,

    pub cancel_token: *const AtomicU8,

    #[out]
    pub meta: CPackageMeta,
    #[out]
    pub dumpfile: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DecodeRequest<'data> {
    pub package_path: &'data str,
    pub checksum: PackageChecksum,
    pub create_file: CreateFileFn,
    pub finish_file: FinishFileFn,
    pub store_ctx: *mut c_void,
    pub cancel_token: &'data CancelToken,

    #[out]
    pub meta: PackageMeta,
    #[out]
    pub dumpfile: String,
}

#[repr(C)]
#[derive(CFree, CNew, CValidate)]
pub struct CBootPluginInstallRequest {
    pub struct_size: usize,

    pub esp_mount_point: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct BootPluginInstallRequest {
    pub esp_mount_point: String,
}

#[repr(C)]
#[derive(CFree, CNew, CValidate)]
pub struct CBootPluginEntryRequest {
    pub struct_size: usize,

    pub esp_mount_point: CSlice,
    pub entry_id: CSlice,
    pub entry_path: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct BootPluginEntryRequest {
    pub esp_mount_point: String,

    pub entry_id: String,
    pub entry_path: String,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSetupFormatRequest {
    pub struct_size: usize,

    pub base: CRequestBase,

    pub device_path: CSlice,
    #[optional]
    pub label: CSlice,
    pub fs_kind: u8,
    pub require_esp: bool,
    pub force_wipe: bool,
    pub btrfs_node_size: u32,
    pub btrfs_sector_size: u32,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SetupFormatRequest<'data> {
    pub base: RequestBase<'data>,

    pub device_path: &'data str,
    pub label: Option<&'data str>,
    pub fs_kind: FsKind,
    pub require_esp: bool,
    pub force_wipe: bool,
    pub btrfs_node_size: u32,
    pub btrfs_sector_size: u32,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSetupPartitionTableRequest {
    pub struct_size: usize,

    pub base: CRequestBase,

    pub device_path: CSlice,
    pub force_wipe: bool,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SetupPartitionTableRequest<'data> {
    pub base: RequestBase<'data>,

    pub device_path: &'data str,
    pub force_wipe: bool,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSetupPartitionAddRequest {
    pub struct_size: usize,

    pub base: CRequestBase,

    pub device_path: CSlice,
    pub label: CSlice,
    pub size_mib: u64,
    pub kind: u8,

    #[out]
    pub partition_label: CSlice,
    #[out]
    pub partition_device_path: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SetupPartitionAddRequest<'data> {
    pub base: RequestBase<'data>,

    pub device_path: &'data str,
    pub label: &'data str,
    pub size_mib: u64,
    pub kind: PartitionKind,

    #[out]
    pub partition_label: String,
    #[out]
    pub partition_device_path: String,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSetupBootstrapImportRequest {
    pub struct_size: usize,

    pub base: CRequestBase,

    #[optional]
    pub disk: CSlice,
    #[optional]
    pub deploy_device: CSlice,

    #[optional]
    pub mount_point: CSlice,
    #[optional]
    pub tmp_path: CSlice,
    pub source: CSlice,

    #[out]
    pub image_digest: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SetupBootstrapImportRequest<'data> {
    pub base: RequestBase<'data>,

    pub disk: Option<&'data str>,
    pub deploy_device: Option<&'data str>,

    pub mount_point: Option<&'data str>,
    pub tmp_path: Option<&'data str>,
    pub source: &'data str,

    #[out]
    pub image_digest: String,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSetupBootstrapKernelRequest {
    pub struct_size: usize,

    pub base: CRequestBase,

    #[optional]
    pub disk: CSlice,
    #[optional]
    pub deploy_device: CSlice,

    #[optional]
    pub mount_point: CSlice,
    #[optional]
    pub tmp_path: CSlice,
    pub digest: CSlice,
    pub initramfs_generator: u8,

    #[out]
    pub image_digest: CSlice,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SetupBootstrapKernelRequest<'data> {
    pub base: RequestBase<'data>,

    pub disk: Option<&'data str>,
    pub deploy_device: Option<&'data str>,

    pub mount_point: Option<&'data str>,
    pub tmp_path: Option<&'data str>,
    pub digest: &'data str,
    pub initramfs_generator: InitramfsGenerator,

    #[out]
    pub image_digest: String,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSetupBootstrapDeployRequest {
    pub struct_size: usize,

    pub base: CRequestBase,

    #[optional]
    pub disk: CSlice,
    #[optional]
    pub esp_device: CSlice,
    #[optional]
    pub deploy_device: CSlice,

    #[optional]
    pub mount_point: CSlice,
    pub digest: CSlice,
    pub boot_plugin: CSlice,
    pub pinned: bool,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SetupBootstrapDeployRequest<'data> {
    pub base: RequestBase<'data>,

    pub disk: Option<&'data str>,
    pub esp_device: Option<&'data str>,
    pub deploy_device: Option<&'data str>,

    pub mount_point: Option<&'data str>,
    pub digest: &'data str,
    pub boot_plugin: &'data str,
    pub pinned: bool,
}
