// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fs::{File, create_dir, create_dir_all, read_dir, remove_dir_all, remove_file};
use std::io::ErrorKind as IoErrorKind;
use std::path::{Path, PathBuf};

use self::error::DeployError;

use crate::config::ConfigSnapshot;
use crate::layout::deploy::deployment::{CONFIG_DIR, HISTORY_DIR, PINNED_FILE, UPPER_DIR, WORK_DIR};
use crate::sysroot::Sysroot;
use crate::tree::Digest;

pub mod error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemDeploy {
    digest: Digest,
    dir: PathBuf,
}

impl SystemDeploy {
    pub fn create(sysroot: &Sysroot, digest: Digest) -> Result<Self, DeployError> {
        fn new(sysroot: &Sysroot, digest: Digest) -> SystemDeploy {
            SystemDeploy {
                dir: sysroot.deploys_dir.join(digest.to_hex()),
                digest,
            }
        }

        let deploy = new(sysroot, digest);

        if deploy.dir.try_exists()? {
            return Err(DeployError::AlreadyExists);
        }

        create_dir(&deploy.dir)?;

        Ok(deploy)
    }

    pub fn open(sysroot: &Sysroot, digest: Digest) -> Result<Self, DeployError> {
        fn new(sysroot: &Sysroot, digest: Digest) -> SystemDeploy {
            SystemDeploy {
                dir: sysroot.deploys_dir.join(digest.to_hex()),
                digest,
            }
        }

        let deploy = new(sysroot, digest);

        if !deploy.dir.try_exists()? {
            return Err(DeployError::NotFound);
        }

        Ok(deploy)
    }

    pub fn remove(self) -> Result<(), DeployError> {
        Ok(remove_dir_all(self.dir)?)
    }

    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    pub fn is_pinned(&self) -> Result<bool, DeployError> {
        Ok(self.dir.join(PINNED_FILE).try_exists()?)
    }

    pub fn set_pinned(&self) -> Result<(), DeployError> {
        File::create(self.dir.join(PINNED_FILE))?;

        Ok(())
    }

    pub fn unset_pinned(&self) -> Result<(), DeployError> {
        remove_file(self.dir.join(PINNED_FILE))?;

        Ok(())
    }

    pub fn snapshots(&self) -> Result<Vec<ConfigSnapshot>, DeployError> {
        let mut snapshots = Vec::new();
        for record in read_dir()? {
            snapshots.push(ConfigSnapshot::read(self, &record?.file_name())?);
        }

        snapshots.sort_by_key(ConfigSnapshot::timestamp);

        Ok(snapshots)
    }

    pub fn add_snapshot(&self, snapshot: &ConfigSnapshot) -> Result<(), DeployError> {
        snapshot.write(self)
    }
}
