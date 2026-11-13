// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use upac_macro::{CFree, CNew, CTryToRust, CValidate, RustToC};

use crate::error::ErrorKind;
use crate::ffi::{COwned, CSlice, CVec};
use crate::package::{CVersion, Version};
use crate::transaction::TransactionKind;
use crate::{FileDiffKind, PackageDiffKind};

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CDiffFileEntry {
    pub struct_size: usize,

    pub path: CSlice,
    pub kind: u8,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DiffFileEntry {
    pub path: String,
    pub kind: FileDiffKind,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CDiffPackageEntry {
    pub struct_size: usize,

    pub name: CSlice,
    pub kind: u8,
    pub version: CVersion,
    pub files: CVec<CDiffFileEntry>,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DiffPackageEntry {
    pub name: String,
    pub kind: PackageDiffKind,
    pub version: Version,

    pub files: Vec<DiffFileEntry>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CSearchFileEntry {
    pub struct_size: usize,

    pub path: CSlice,
    pub package_name: CSlice,
    pub is_user: bool,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct SearchFileEntry {
    pub path: String,
    pub package_name: String,
    pub is_user: bool,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CDeployEntry {
    pub struct_size: usize,

    pub digest: CSlice,
    pub pinned: bool,
    pub current: bool,
}

#[derive(Debug, Clone, RustToC, CTryToRust)]
pub struct DeployEntry {
    pub digest: String,
    pub pinned: bool,
    pub current: bool,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CTransactionEntry {
    pub struct_size: usize,

    pub timestamp: u128,
    pub kind: u8,
    pub subject: CSlice,
    #[optional]
    pub message: CSlice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, RustToC, CTryToRust)]
pub struct TransactionEntry {
    pub timestamp: u128,
    pub kind: TransactionKind,
    pub subject: String,
    pub message: Option<String>,
}

impl TransactionEntry {
    pub fn new(kind: TransactionKind, subject: String, message: Option<String>) -> Self {
        Self {
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .as_nanos(),
            kind,
            subject,
            message,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CConfigSnapshotEntry {
    pub struct_size: usize,

    pub timestamp: u128,
    pub digest: CSlice,
    #[optional]
    pub message: CSlice,
}

#[derive(Debug, Clone, PartialEq, Eq, RustToC, CTryToRust)]
pub struct ConfigSnapshotEntry {
    pub timestamp: u128,
    pub digest: String,
    pub message: Option<String>,
}
