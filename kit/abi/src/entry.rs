// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use up_macro_kit::CStruct;

use crate::ffi::{CBool, CSlice, CVec};
use crate::package::{CVersion, Version};
use crate::state::Operation;
use crate::{FileDiffKind, PackageDiffKind};

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 32, layout = 0x60339f0371d1913e)]
pub struct DiffFileEntry {
    #[c(CSlice)]
    pub path: String,
    #[c(u8)]
    pub kind: FileDiffKind,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 80, layout = 0x231d3feeaae78511)]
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
#[abi(lib = 4, size = 48, layout = 0xf8dbfff5417fb188)]
pub struct SearchFileEntry {
    #[c(CSlice)]
    pub path: String,
    #[c(CSlice)]
    pub package_name: String,
    #[c(CBool)]
    pub is_user: bool,
}

#[derive(Debug, Clone, CStruct)]
#[abi(lib = 4, size = 32, layout = 0x928d8cc6836252e4)]
pub struct DeployEntry {
    #[c(CSlice)]
    pub digest: String,
    #[c(CBool)]
    pub pinned: bool,
    #[c(CBool)]
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, CStruct)]
#[abi(lib = 4, size = 80, layout = 0xc9377b3db81afca3)]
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
#[abi(lib = 4, size = 64, layout = 0x62e70caa3f1511d9)]
pub struct ConfigSnapshotEntry {
    pub timestamp: u128,
    #[c(CSlice)]
    pub digest: String,
    #[c(CSlice)]
    #[optional]
    pub message: Option<String>,
}
