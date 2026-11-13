// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fs::{File, create_dir, create_dir_all, read_dir, remove_dir_all, remove_file};
use std::io::ErrorKind as IoErrorKind;
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, unlinkat};
use rustix::io::Errno;

use self::error::DeployError;

use crate::entry::ConfigSnapshotEntry;
use crate::layout::deploy::deployment::{CONFIG_DIR, HISTORY_DIR, PINNED_FILE, UPPER_DIR, WORK_DIR};
use crate::layout::sysroot::refs::{DEPLOY_PREFIX, IMAGES_DIR, REFS_DIR};
use crate::sysroot::Sysroot;
use crate::tree::Digest;
use crate::tree::error::RepoError;

pub mod error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemDeploy {
    digest: Digest,
    dir: PathBuf,
}

impl SystemDeploy {
    pub fn create(sysroot: &Sysroot, digest: Digest) -> Result<Self, DeployError> {
        let deploy = Self::new(sysroot, digest);

        match create_dir(&deploy.dir) {
            Ok(()) => {}
            Err(error) if error.kind() == IoErrorKind::AlreadyExists => return Err(DeployError::AlreadyExists),
            Err(error) => return Err(error.into()),
        }

        create_dir_all(deploy.upper_dir())?;
        create_dir(deploy.work_dir())?;
        create_dir(deploy.history_dir())?;

        sysroot
            .repo()
            .repository()
            .symlink(
                Self::ref_path(&deploy.digest),
                Path::new(IMAGES_DIR).join(deploy.digest.to_hex()),
            )
            .map_err(RepoError::from)?;

        Ok(deploy)
    }

    pub fn open(sysroot: &Sysroot, digest: Digest) -> Result<Self, DeployError> {
        let deploy = Self::new(sysroot, digest);

        if !deploy.dir.try_exists()? {
            return Err(DeployError::NotFound);
        }

        Ok(deploy)
    }

    pub fn remove(self, sysroot: &Sysroot) -> Result<(), DeployError> {
        match unlinkat(
            sysroot.repo().repository().repo_fd(),
            Self::ref_path(&self.digest),
            AtFlags::empty(),
        ) {
            Ok(()) | Err(Errno::NOENT) => {}
            Err(errno) => return Err(errno.into()),
        }

        Ok(remove_dir_all(self.dir)?)
    }

    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    pub fn upper_dir(&self) -> PathBuf {
        self.dir.join(CONFIG_DIR).join(UPPER_DIR)
    }

    pub fn work_dir(&self) -> PathBuf {
        self.dir.join(CONFIG_DIR).join(WORK_DIR)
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

    pub fn snapshots(&self) -> Result<Vec<ConfigSnapshotEntry>, DeployError> {
        let mut snapshots = Vec::new();
        for record in read_dir(self.history_dir())? {
            snapshots.push(ConfigSnapshotEntry::read(self, &record?.file_name())?);
        }

        snapshots.sort_by_key(|snapshot| snapshot.timestamp);

        Ok(snapshots)
    }

    pub fn add_snapshot(&self, snapshot: &ConfigSnapshotEntry) -> Result<(), DeployError> {
        snapshot.write(self)
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn history_dir(&self) -> PathBuf {
        self.dir.join(HISTORY_DIR)
    }

    fn new(sysroot: &Sysroot, digest: Digest) -> Self {
        Self {
            dir: sysroot.deploys_dir.join(digest.to_hex()),
            digest,
        }
    }

    fn ref_path(digest: &Digest) -> PathBuf {
        Path::new(REFS_DIR).join(DEPLOY_PREFIX).join(digest.to_hex())
    }
}
