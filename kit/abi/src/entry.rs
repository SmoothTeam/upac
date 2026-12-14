// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use up_macro_kit::CStruct;

use crate::ffi::{CSlice, CVec};
use crate::package::{CVersion, Version};
use crate::state::Operation;
use crate::{FileDiffKind, PackageDiffKind};

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, layout = 0x60339f0371d1913e)]
pub struct DiffFileEntry {
    #[c(CSlice)]
    pub path: String,
    #[c(u8)]
    pub kind: FileDiffKind,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, layout = 0x231d3feeaae78511)]
pub struct DiffPackageEntry {
    #[c(CSlice)]
    pub name: String,
    #[c(u8)]
    pub kind: PackageDiffKind,
    #[c(CVersion)]
    pub version: Version,

    #[c(CVec<CDiffFileEntry>)]
    pub files: Vec<DiffFileEntry>,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, layout = 0xa08a9203c477c8bb)]
pub struct SearchFileEntry {
    #[c(CSlice)]
    pub path: String,
    #[c(CSlice)]
    pub package_name: String,
    pub is_user: bool,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, layout = 0xd30444b5f20b85a8)]
pub struct DeployEntry {
    #[c(CSlice)]
    pub digest: String,
    pub pinned: bool,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, CStruct)]
#[abi(lib = 4, layout = 0xc9377b3db81afca3)]
pub struct TransactionEntry {
    pub timestamp: u128,
    #[c(u32)]
    pub operation: Operation,
    #[c(CSlice)]
    pub subject: String,
    #[c(CSlice)]
    #[optional]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, CStruct)]
#[abi(lib = 4, layout = 0x62e70caa3f1511d9)]
pub struct ConfigSnapshotEntry {
    pub timestamp: u128,
    #[c(CSlice)]
    pub digest: String,
    #[c(CSlice)]
    #[optional]
    pub message: Option<String>,
}
