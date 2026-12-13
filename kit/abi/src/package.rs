// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::cmp::Ordering;
use std::mem::size_of;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use up_macro_kit::{CEnum, CFree, CNew, CTryToRust, CValidate, RustToC};

use crate::error::ErrorKind;
use crate::ffi::{COwned, CSlice, CVec};

pub const CONSTRAINT_LESS: u8 = 0b001;
pub const CONSTRAINT_EQUAL: u8 = 0b010;
pub const CONSTRAINT_GREATER: u8 = 0b100;
pub const CONSTRAINT_ANY: u8 = CONSTRAINT_LESS | CONSTRAINT_EQUAL | CONSTRAINT_GREATER;

pub type CPackageChecksum = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum VersionToken<'raw> {
    Alpha(&'raw str),
    Numeric(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum VersionRequirement {
    Any,
    Bounded {
        constraint: VersionConstraint,
        version: Version,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum VersionConstraint {
    Less,
    LessOrEqual,
    Equal,
    NotEqual,
    GreaterOrEqual,
    Greater,
}

impl VersionConstraint {
    pub fn from_orderings(less: bool, equal: bool, greater: bool) -> Option<VersionConstraint> {
        match (less, equal, greater) {
            (true, false, false) => Some(VersionConstraint::Less),
            (true, true, false) => Some(VersionConstraint::LessOrEqual),
            (false, true, false) => Some(VersionConstraint::Equal),
            (true, false, true) => Some(VersionConstraint::NotEqual),
            (false, true, true) => Some(VersionConstraint::GreaterOrEqual),
            (false, false, true) => Some(VersionConstraint::Greater),
            _ => None,
        }
    }

    pub fn from_wire_bits(bits: u8) -> Option<VersionConstraint> {
        VersionConstraint::from_orderings(
            bits & CONSTRAINT_LESS != 0,
            bits & CONSTRAINT_EQUAL != 0,
            bits & CONSTRAINT_GREATER != 0,
        )
    }

    pub fn wire_bits(self) -> u8 {
        match self {
            VersionConstraint::Less => CONSTRAINT_LESS,
            VersionConstraint::LessOrEqual => CONSTRAINT_LESS | CONSTRAINT_EQUAL,
            VersionConstraint::Equal => CONSTRAINT_EQUAL,
            VersionConstraint::NotEqual => CONSTRAINT_LESS | CONSTRAINT_GREATER,
            VersionConstraint::GreaterOrEqual => CONSTRAINT_GREATER | CONSTRAINT_EQUAL,
            VersionConstraint::Greater => CONSTRAINT_GREATER,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, CEnum)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TriggerPosition {
    PreInstall = 0,
    PostInstall = 1,
    PreUpgrade = 2,
    PostUpgrade = 3,
    PreRemove = 4,
    PostRemove = 5,
}

impl TriggerPosition {
    pub const ALL: [TriggerPosition; 6] = [
        TriggerPosition::PreInstall,
        TriggerPosition::PostInstall,
        TriggerPosition::PreUpgrade,
        TriggerPosition::PostUpgrade,
        TriggerPosition::PreRemove,
        TriggerPosition::PostRemove,
    ];
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CVersion {
    pub struct_size: usize,

    pub epoch: u32,
    #[non_empty]
    pub raw: CSlice,
}

impl Default for CVersion {
    fn default() -> Self {
        CVersion {
            struct_size: size_of::<CVersion>(),
            epoch: 0,
            raw: CSlice::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, CTryToRust, RustToC)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Version {
    pub epoch: u32,
    pub raw: String,
}

impl Version {
    pub fn parse(raw: &str) -> Version {
        match raw.split_once(':') {
            Some((epoch, rest)) => Version {
                epoch: epoch.parse().unwrap_or(0),
                raw: rest.to_owned(),
            },
            None => Version {
                epoch: 0,
                raw: raw.to_owned(),
            },
        }
    }

    fn tokenize(&self) -> Vec<VersionToken<'_>> {
        let bytes = self.raw.as_bytes();
        let mut tokens = Vec::new();
        let mut index = 0;

        while index < bytes.len() {
            if !bytes[index].is_ascii_alphanumeric() {
                index += 1;
                continue;
            }

            let start = index;
            if bytes[index].is_ascii_digit() {
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
                let value = self.raw[start..index].parse().unwrap_or(u64::MAX);
                tokens.push(VersionToken::Numeric(value));
            } else {
                while index < bytes.len() && bytes[index].is_ascii_alphabetic() {
                    index += 1;
                }
                tokens.push(VersionToken::Alpha(&self.raw[start..index]));
            }
        }

        tokens
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.epoch != other.epoch {
            return self.epoch.cmp(&other.epoch);
        }

        let self_tokens = self.tokenize();
        let other_tokens = other.tokenize();

        let mut self_iter = self_tokens.iter();
        let mut other_iter = other_tokens.iter();

        loop {
            match (self_iter.next(), other_iter.next()) {
                (Some(a), Some(b)) => match a.cmp(b) {
                    Ordering::Equal => continue,
                    ordering => return ordering,
                },
                (Some(VersionToken::Numeric(_)), None) => return Ordering::Greater,
                (Some(VersionToken::Alpha(_)), None) => return Ordering::Less,
                (None, Some(VersionToken::Numeric(_))) => return Ordering::Less,
                (None, Some(VersionToken::Alpha(_))) => return Ordering::Greater,
                (None, None) => return Ordering::Equal,
            }
        }
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PackageChecksum(pub [u8; 32]);

impl From<PackageChecksum> for CPackageChecksum {
    fn from(checksum: PackageChecksum) -> Self {
        checksum.0
    }
}

impl TryFrom<&CPackageChecksum> for PackageChecksum {
    type Error = ErrorKind;

    fn try_from(checksum: &CPackageChecksum) -> Result<Self, ErrorKind> {
        Ok(Self(*checksum))
    }
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CPackageDependency {
    pub struct_size: usize,

    pub name: CSlice,
    #[bitflags(CONSTRAINT_ANY)]
    pub constraint: u8,
    #[skip_if(constraint == CONSTRAINT_ANY)]
    pub version: CVersion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PackageDependency {
    pub name: String,
    pub requirement: VersionRequirement,
}

impl From<PackageDependency> for CPackageDependency {
    fn from(dependency: PackageDependency) -> Self {
        let (constraint, version) = match dependency.requirement {
            VersionRequirement::Any => (
                CONSTRAINT_ANY,
                CVersion {
                    struct_size: size_of::<CVersion>(),
                    epoch: 0,
                    raw: CSlice::from_slice(None),
                },
            ),
            VersionRequirement::Bounded { constraint, version } => (constraint.wire_bits(), CVersion::from(version)),
        };

        CPackageDependency {
            struct_size: size_of::<CPackageDependency>(),
            name: CSlice::from_owned(dependency.name.into_bytes()),
            constraint,
            version,
        }
    }
}

impl TryFrom<&CPackageDependency> for PackageDependency {
    type Error = ErrorKind;

    fn try_from(dependency: &CPackageDependency) -> Result<Self, ErrorKind> {
        unsafe { dependency.validate()? };

        let requirement = match dependency.constraint {
            CONSTRAINT_ANY => VersionRequirement::Any,
            bits => VersionRequirement::Bounded {
                constraint: VersionConstraint::from_wire_bits(bits).ok_or(ErrorKind::InvalidEntry)?,
                version: Version::try_from(&dependency.version)?,
            },
        };

        Ok(PackageDependency {
            name: <&str>::try_from(&dependency.name)?.to_owned(),
            requirement,
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CPackageTrigger {
    pub struct_size: usize,

    pub position: u8,
    #[non_empty]
    pub name: CSlice,
}

#[derive(Debug, Clone, PartialEq, Eq, CTryToRust, RustToC)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PackageTrigger {
    pub position: TriggerPosition,
    pub name: String,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CPackageMeta {
    pub struct_size: usize,
    pub name: CSlice,
    pub version: CVersion,
    pub arch: CSlice,

    #[optional]
    pub arch_sub: CSlice,
    pub format: CSlice,
    #[optional]
    pub maintainer: CSlice,
    #[optional]
    pub description: CSlice,
    #[optional]
    pub license: CSlice,
    #[optional]
    pub url: CSlice,
    pub checksum: CPackageChecksum,
    pub installed_size: u64,

    pub dependencies: CVec<CPackageDependency>,
    pub triggers: CVec<CPackageTrigger>,
}

impl Default for CPackageMeta {
    fn default() -> Self {
        CPackageMeta {
            struct_size: size_of::<CPackageMeta>(),
            name: CSlice::default(),
            version: CVersion::default(),
            arch: CSlice::default(),
            arch_sub: CSlice::default(),
            format: CSlice::default(),
            maintainer: CSlice::default(),
            description: CSlice::default(),
            license: CSlice::default(),
            url: CSlice::default(),
            checksum: CPackageChecksum::default(),
            installed_size: 0,
            dependencies: CVec::default(),
            triggers: CVec::default(),
        }
    }
}

#[derive(Debug, Clone, Default, CTryToRust, RustToC)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PackageMeta {
    pub name: String,
    pub version: Version,
    pub arch: String,
    pub arch_sub: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub format: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub maintainer: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub description: Option<String>,
    pub license: Option<String>,
    pub url: Option<String>,
    pub checksum: PackageChecksum,
    pub installed_size: u64,
    #[cfg_attr(feature = "serde", serde(default))]
    pub dependencies: Vec<PackageDependency>,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub triggers: Vec<PackageTrigger>,
}

#[repr(C)]
#[derive(Clone, Copy, CFree, CNew, CValidate)]
pub struct CStorageId {
    pub struct_size: usize,
    pub name: CSlice,
    pub arch: CSlice,
    #[optional]
    pub arch_sub: CSlice,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, CTryToRust, RustToC)]
pub struct StorageId {
    pub name: String,
    pub arch: String,
    pub arch_sub: Option<String>,
}

impl From<&PackageMeta> for StorageId {
    fn from(meta: &PackageMeta) -> Self {
        StorageId {
            name: meta.name.clone(),
            arch: meta.arch.clone(),
            arch_sub: meta.arch_sub.clone(),
        }
    }
}
