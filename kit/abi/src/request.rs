// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::os::raw::c_void;
use std::sync::atomic::AtomicU8;

use up_macro_kit::CStruct;

use crate::error::ErrorKind;
use crate::ffi::{CBool, CSlice, CVec};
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

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, setup = 3, size = 32, layout = 0x78c6d0dfb260e56c)]
pub struct RequestBase<'data> {
    pub on_hook: Option<HookMessageFn>,
    pub hook_ctx: *mut c_void,
    #[c(*const AtomicU8)]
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

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 32, layout = 0xa7c24f14bdb65e16)]
pub struct PackageSource<'data> {
    #[c(CSlice)]
    #[non_empty]
    pub path: &'data str,
    #[c(Option<DecodeFn>)]
    pub decode: DecodeFn,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 96, layout = 0xda75f5ac399fc68f)]
pub struct InstallRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub subject: &'data str,
    #[c(CSlice)]
    #[optional]
    pub message: Option<&'data str>,

    #[c(CVec<CPackageSource<'data>>)]
    pub packages: Vec<PackageSource<'data>>,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 96, layout = 0xac5582af88db4af0)]
pub struct UpdateRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub subject: &'data str,
    #[c(CSlice)]
    #[optional]
    pub message: Option<&'data str>,

    #[c(CVec<CPackageSource<'data>>)]
    pub packages: Vec<PackageSource<'data>>,

    #[c(CBool)]
    pub allow_downgrade: bool,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 96, layout = 0xe0e2e3e97dde7356)]
pub struct UninstallRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub subject: &'data str,
    #[c(CSlice)]
    #[optional]
    pub message: Option<&'data str>,

    #[c(CVec<CStorageId>)]
    pub packages: Vec<StorageId>,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 56, layout = 0x27dcd2a2f31652d4)]
pub struct RollbackRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    #[non_empty]
    pub digest: &'data str,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 40, layout = 0x20224e7ba11365eb)]
pub struct FileTransfer<'data> {
    #[c(CSlice)]
    #[non_empty]
    pub source: &'data str,
    #[c(CSlice)]
    #[non_empty]
    pub target: &'data str,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 96, layout = 0xd3dc942a20e1b85b)]
pub struct AttachRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub subject: &'data str,
    #[c(CSlice)]
    #[optional]
    pub message: Option<&'data str>,

    #[c(CVec<CFileTransfer<'data>>)]
    pub files: Vec<FileTransfer<'data>>,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 96, layout = 0xb06a096b51033a44)]
pub struct DetachRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub subject: &'data str,
    #[c(CSlice)]
    #[optional]
    pub message: Option<&'data str>,

    #[c(CVec<CSlice>)]
    pub files: Vec<&'data str>,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 48, layout = 0xb43a4ce549d0ea6d)]
pub struct GcRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    pub retention_depth: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 64, layout = 0x74d555056b19d352)]
pub struct PinRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    #[non_empty]
    pub digest: &'data str,
    #[c(CBool)]
    pub pinned: bool,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 56, layout = 0x78beb3db76277062)]
pub struct ListPackagesRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CVec<CPackageMeta>)]
    #[out]
    pub metas: Vec<PackageMeta>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 56, layout = 0xffa961abfbfe6c98)]
pub struct ListDeploysRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CVec<CDeployEntry>)]
    #[out]
    pub deploys: Vec<DeployEntry>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 72, layout = 0x80e1349ea0a15e5e)]
pub struct ListHistoryRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    #[optional]
    pub digest: Option<&'data str>,

    #[c(CVec<CTransactionEntry>)]
    #[out]
    pub transactions: Vec<TransactionEntry>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 72, layout = 0xa8212c2acf935cbe)]
pub struct ListConfigRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    #[optional]
    pub digest: Option<&'data str>,

    #[c(CVec<CConfigSnapshotEntry>)]
    #[out]
    pub snapshots: Vec<ConfigSnapshotEntry>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 104, layout = 0x3f53dc7de08d2d77)]
pub struct DiffRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    #[optional]
    pub from_digest: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub to_digest: Option<&'data str>,

    #[c(CVec<CDiffPackageEntry>)]
    #[out]
    pub packages: Vec<DiffPackageEntry>,
    #[c(CVec<CDiffFileEntry>)]
    #[out]
    pub files: Vec<DiffFileEntry>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 80, layout = 0x8e977036e2dcf5a2)]
pub struct SearchMetaRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    pub search: &'data str,
    #[c(CBool)]
    pub is_regex: bool,

    #[c(CVec<CPackageMeta>)]
    #[out]
    pub metas: Vec<PackageMeta>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 80, layout = 0x96080d988b381980)]
pub struct SearchFilesRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,
    #[c(CSlice)]
    pub search: &'data str,
    #[c(CBool)]
    pub is_regex: bool,

    #[c(CVec<CSearchFileEntry>)]
    #[out]
    pub files: Vec<SearchFileEntry>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, decode = 4, size = 344, layout = 0x0e23c4cd90ac0043)]
pub struct DecodeRequest<'data> {
    #[c(CSlice)]
    pub package_path: &'data str,
    #[c(CPackageChecksum)]
    pub checksum: PackageChecksum,
    #[c(Option<CreateFileFn>)]
    pub create_file: CreateFileFn,
    #[c(Option<FinishFileFn>)]
    pub finish_file: FinishFileFn,
    pub store_ctx: *mut c_void,
    #[c(*const AtomicU8)]
    pub cancel_token: &'data CancelToken,

    #[c(CPackageMeta)]
    #[out]
    pub meta: PackageMeta,
    #[c(CSlice)]
    #[out]
    pub dumpfile: String,
}

#[derive(Debug, Clone, CStruct)]
#[abi(boot = 4, size = 24, layout = 0xa0725c410156b626)]
pub struct BootPluginInstallRequest {
    #[c(CSlice)]
    pub esp_mount_point: String,
}

#[derive(Debug, Clone, CStruct)]
#[abi(boot = 4, size = 56, layout = 0x562f94c91e6534c8)]
pub struct BootPluginEntryRequest {
    #[c(CSlice)]
    pub esp_mount_point: String,

    #[c(CSlice)]
    pub entry_id: String,
    #[c(CSlice)]
    pub entry_path: String,
}

#[derive(Debug, Clone, CStruct)]
#[abi(setup = 3, size = 88, layout = 0xc1731d3144b5a443)]
pub struct SetupFormatRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub device_path: &'data str,
    #[c(CSlice)]
    #[optional]
    pub label: Option<&'data str>,
    #[c(u8)]
    pub fs_kind: FsKind,
    #[c(CBool)]
    pub require_esp: bool,
    #[c(CBool)]
    pub force_wipe: bool,
    pub btrfs_node_size: u32,
    pub btrfs_sector_size: u32,
}

#[derive(Debug, Clone, CStruct)]
#[abi(setup = 3, size = 64, layout = 0xda380a508cd53a29)]
pub struct SetupPartitionTableRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub device_path: &'data str,
    #[c(CBool)]
    pub force_wipe: bool,
}

#[derive(Debug, Clone, CStruct)]
#[abi(setup = 3, size = 120, layout = 0xac2f3d67bad87be2)]
pub struct SetupPartitionAddRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    pub device_path: &'data str,
    #[c(CSlice)]
    pub label: &'data str,
    pub size_mib: u64,
    #[c(u8)]
    pub kind: PartitionKind,

    #[c(CSlice)]
    #[out]
    pub partition_label: String,
    #[c(CSlice)]
    #[out]
    pub partition_device_path: String,
}

#[derive(Debug, Clone, CStruct)]
#[abi(setup = 3, size = 136, layout = 0x2d24cd58379ce5d9)]
pub struct SetupBootstrapImportRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    #[optional]
    pub disk: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub deploy_device: Option<&'data str>,

    #[c(CSlice)]
    #[optional]
    pub mount_point: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub tmp_path: Option<&'data str>,
    #[c(CSlice)]
    pub source: &'data str,

    #[c(CSlice)]
    #[out]
    pub image_digest: String,
}

#[derive(Debug, Clone, CStruct)]
#[abi(setup = 3, size = 144, layout = 0xeca1011f61bc4513)]
pub struct SetupBootstrapKernelRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    #[optional]
    pub disk: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub deploy_device: Option<&'data str>,

    #[c(CSlice)]
    #[optional]
    pub mount_point: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub tmp_path: Option<&'data str>,
    #[c(CSlice)]
    pub digest: &'data str,
    #[c(u8)]
    pub initramfs_generator: InitramfsGenerator,

    #[c(CSlice)]
    #[out]
    pub image_digest: String,
}

#[derive(Debug, Clone, CStruct)]
#[abi(setup = 3, size = 144, layout = 0x304c04054e921804)]
pub struct SetupBootstrapDeployRequest<'data> {
    #[c(CRequestBase<'data>)]
    pub base: RequestBase<'data>,

    #[c(CSlice)]
    #[optional]
    pub disk: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub esp_device: Option<&'data str>,
    #[c(CSlice)]
    #[optional]
    pub deploy_device: Option<&'data str>,

    #[c(CSlice)]
    #[optional]
    pub mount_point: Option<&'data str>,
    #[c(CSlice)]
    pub digest: &'data str,
    #[c(CSlice)]
    pub boot_plugin: &'data str,
    #[c(CBool)]
    pub pinned: bool,
}
