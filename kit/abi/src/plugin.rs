// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::mem::size_of;

use up_macro_kit::{CEnum, CLayout, CStruct};

use zerocopy::{FromBytes, Immutable, KnownLayout};

use crate::error::ErrorKind;
use crate::{BOOT_ABI_VERSION, BootResourceKind, DECODE_ABI_VERSION};

const NOTE_NAME: [u8; 4] = *b"up\0\0";
const NOTE_NAME_LENGTH: usize = 3;
const NOTE_TYPE: u32 = 1;

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum PluginKind {
    Decode = 1,
    Boot = 2,
}

impl PluginKind {
    pub const fn version_abi(self) -> u32 {
        match self {
            PluginKind::Decode => DECODE_ABI_VERSION,
            PluginKind::Boot => BOOT_ABI_VERSION,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, CStruct)]
#[no_struct_size]
#[abi(boot = 4, decode = 4, size = 12, layout = 0xa30ee1bb501e606b)]
#[c_derive(Debug, PartialEq, Eq, FromBytes, KnownLayout, Immutable)]
pub struct PluginAbi {
    #[c(u32)]
    pub kind: PluginKind,
    pub abi_version: u32,
    #[c(u8)]
    pub resource_kind: Option<BootResourceKind>,
}

impl PluginAbi {
    pub fn parse(name: &[u8], note_type: u32, desc: &[u8]) -> Option<Result<Self, ErrorKind>> {
        let owner = name.strip_suffix(&[0]).unwrap_or(name);

        if owner != &NOTE_NAME[..NOTE_NAME_LENGTH - 1] || note_type != NOTE_TYPE {
            return None;
        }

        match CPluginAbi::read_from_bytes(desc) {
            Ok(raw) => Some(PluginAbi::try_from(&raw)),
            Err(error) => Some(Err(ErrorKind::from(error))),
        }
    }

    pub fn check(plugin_abi: &PluginAbi, expected: PluginKind) -> Result<(), ErrorKind> {
        match plugin_abi.kind != expected || plugin_abi.abi_version != expected.version_abi() {
            true => Err(ErrorKind::AbiMismatch),
            false => Ok(()),
        }
    }
}

#[repr(C, align(4))]
#[derive(Debug, CLayout)]
#[abi(boot = 4, decode = 4, size = 28, layout = 0xef3fc9c37b9bd7bd)]
pub struct PluginNote {
    pub name_size: u32,
    pub desc_size: u32,
    pub note_type: u32,
    pub name: [u8; 4],
    pub desc: CPluginAbi,
}

impl PluginNote {
    const fn new(kind: PluginKind, resource_kind: u8) -> Self {
        PluginNote {
            name_size: NOTE_NAME_LENGTH as u32,
            desc_size: size_of::<CPluginAbi>() as u32,
            note_type: NOTE_TYPE,
            name: NOTE_NAME,
            desc: CPluginAbi {
                kind: kind as u32,
                abi_version: kind.version_abi(),
                resource_kind,
            },
        }
    }

    pub const fn decoder() -> Self {
        PluginNote::new(PluginKind::Decode, u8::MAX)
    }

    pub const fn boot(resource_kind: BootResourceKind) -> Self {
        PluginNote::new(PluginKind::Boot, resource_kind as u8)
    }
}
