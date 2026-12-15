// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::cmp::Ordering;
use std::mem::size_of;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use up_macro_kit::{CEnum, CFree, CLayout, CNew, CStruct, CValidate};

use crate::error::ErrorKind;
use crate::ffi::{COwned, CSlice, CVec, FromC, IntoC};

pub const CONSTRAINT_LESS: u8 = 0b001;
pub const CONSTRAINT_EQUAL: u8 = 0b010;
pub const CONSTRAINT_GREATER: u8 = 0b100;
pub const CONSTRAINT_ANY: u8 = CONSTRAINT_LESS | CONSTRAINT_EQUAL | CONSTRAINT_GREATER;

pub type CPackageChecksum = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VersionToken<'raw> {
    Alpha(&'raw str),
    Numeric(&'raw str),
}

impl PartialOrd for VersionToken<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for VersionToken<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (VersionToken::Alpha(left), VersionToken::Alpha(right)) => left.cmp(right),
            (VersionToken::Numeric(left), VersionToken::Numeric(right)) => {
                left.len().cmp(&right.len()).then_with(|| left.cmp(right))
            }
            (VersionToken::Alpha(_), VersionToken::Numeric(_)) => Ordering::Less,
            (VersionToken::Numeric(_), VersionToken::Alpha(_)) => Ordering::Greater,
        }
    }
}

struct VersionTokens<'raw> {
    raw: &'raw str,
    index: usize,
}

impl<'raw> Iterator for VersionTokens<'raw> {
    type Item = VersionToken<'raw>;

    fn next(&mut self) -> Option<VersionToken<'raw>> {
        let bytes = self.raw.as_bytes();

        while self.index < bytes.len() && !bytes[self.index].is_ascii_alphanumeric() {
            self.index += 1;
        }
        if self.index == bytes.len() {
            return None;
        }

        let start = self.index;
        if bytes[start].is_ascii_digit() {
            while self.index < bytes.len() && bytes[self.index].is_ascii_digit() {
                self.index += 1;
            }
            let digits = &self.raw[start..self.index];
            Some(VersionToken::Numeric(digits.trim_start_matches('0')))
        } else {
            while self.index < bytes.len() && bytes[self.index].is_ascii_alphabetic() {
                self.index += 1;
            }
            Some(VersionToken::Alpha(&self.raw[start..self.index]))
        }
    }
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

impl Default for CVersion {
    fn default() -> Self {
        CVersion {
            struct_size: size_of::<CVersion>(),
            epoch: 0,
            raw: CSlice::default(),
        }
    }
}

#[derive(Debug, Clone, Default, CStruct)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[abi(lib = 4, decode = 4, size = 32, layout = 0x26bcfdb015388009)]
pub struct Version {
    pub epoch: u32,
    #[c(CSlice)]
    #[non_empty]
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

    fn tokens(&self) -> VersionTokens<'_> {
        VersionTokens { raw: &self.raw, index: 0 }
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Version {}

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

        let mut self_iter = self.tokens();
        let mut other_iter = other.tokens();

        loop {
            match (self_iter.next(), other_iter.next()) {
                (Some(a), Some(b)) => match a.cmp(&b) {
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

impl IntoC for PackageChecksum {
    type C = CPackageChecksum;

    fn into_c(self) -> CPackageChecksum {
        CPackageChecksum::from(self)
    }
}

impl<'data> FromC<'data> for PackageChecksum {
    type C = CPackageChecksum;

    fn from_c(value: &'data CPackageChecksum) -> Result<Self, ErrorKind> {
        PackageChecksum::try_from(value)
    }
}

#[repr(C)]
#[derive(CFree, CLayout, CNew, CValidate)]
#[abi(lib = 4, decode = 4, size = 64, layout = 0x6c425aa5886be937)]
pub struct CPackageDependency {
    pub struct_size: usize,

    pub name: CSlice,
    #[bitflags(CONSTRAINT_ANY)]
    pub constraint: u8,
    #[optional]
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
                    struct_size: 0,
                    epoch: 0,
                    raw: CSlice::default(),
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

impl IntoC for PackageDependency {
    type C = CPackageDependency;

    fn into_c(self) -> CPackageDependency {
        CPackageDependency::from(self)
    }
}

impl<'data> FromC<'data> for PackageDependency {
    type C = CPackageDependency;

    fn from_c(value: &'data CPackageDependency) -> Result<Self, ErrorKind> {
        PackageDependency::try_from(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, CStruct)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[abi(lib = 4, decode = 4, size = 32, layout = 0xa6d55c36a39c9917)]
pub struct PackageTrigger {
    #[c(u8)]
    pub position: TriggerPosition,
    #[c(CSlice)]
    #[non_empty]
    pub name: String,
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

#[derive(Debug, Clone, Default, CStruct)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[abi(lib = 4, decode = 4, size = 240, layout = 0x627e0d35efdeeb4b)]
pub struct PackageMeta {
    #[c(CSlice)]
    pub name: String,
    #[c(CVersion)]
    pub version: Version,
    #[c(CSlice)]
    pub arch: String,
    #[c(CSlice)]
    #[optional]
    pub arch_sub: Option<String>,
    #[c(CSlice)]
    #[cfg_attr(feature = "serde", serde(default))]
    pub format: String,
    #[c(CSlice)]
    #[cfg_attr(feature = "serde", serde(default))]
    #[optional]
    pub maintainer: Option<String>,
    #[c(CSlice)]
    #[cfg_attr(feature = "serde", serde(default))]
    #[optional]
    pub description: Option<String>,
    #[c(CSlice)]
    #[optional]
    pub license: Option<String>,
    #[c(CSlice)]
    #[optional]
    pub url: Option<String>,
    #[c(CPackageChecksum)]
    pub checksum: PackageChecksum,
    pub installed_size: u64,
    #[c(CVec<CPackageDependency>)]
    #[cfg_attr(feature = "serde", serde(default))]
    pub dependencies: Vec<PackageDependency>,
    #[c(CVec<CPackageTrigger>)]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub triggers: Vec<PackageTrigger>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, CStruct)]
#[abi(lib = 4, size = 56, layout = 0xdef6838e0635cc45)]
pub struct StorageId {
    #[c(CSlice)]
    pub name: String,
    #[c(CSlice)]
    pub arch: String,
    #[c(CSlice)]
    #[optional]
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
