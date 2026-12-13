// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use up_macro_kit::CEnum;

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum Operation {
    Unknown = 0,
    Uninstall = 1,
    Install = 2,
    Rollback = 3,
    Attach = 4,
    Detach = 5,
    Update = 6,
    Gc = 7,
    Pin = 8,
    ListPackages = 9,
    ListConfig = 10,
    ListDeploys = 11,
    ListHistory = 12,
    Diff = 13,
    SearchMeta = 14,
    SearchFiles = 15,
    SearchInMeta = 16,
    SearchInPackageFiles = 17,
    BootstrapImport = 18,
    BootstrapKernel = 19,
    BootstrapDeploy = 20,
    PartitionTable = 21,
    PartitionAdd = 22,
    Format = 23,
    Decode = 24,
    BootInstall = 25,
    BootSetOneShot = 26,
    BootSetDefault = 27,
}

pub const REQUEST_STATE: u32 = 0;

pub trait CommandState: Copy {
    const OPERATION: Operation;

    fn as_u32(self) -> u32;
}
