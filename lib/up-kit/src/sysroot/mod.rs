// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::OsStr;
use std::fs::{Permissions, create_dir_all, set_permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, CWD, StatxAttributes, StatxFlags, statx};
use rustix::io::Errno;
use rustix::mount::{MountFlags, MountPropagationFlags, mount_change, mount_remount};
use rustix::thread::{UnshareFlags, unshare_unsafe};

use self::error::SysrootError;

use crate::deploy::SystemDeploy;
use crate::layout::sysroot::deployment::{DEPLOYS_DIR, REPO_DIR, ROOT_DIR, SYSROOT_DIR, SYSROOT_ROOT_MODE};
use crate::layout::sysroot::refs::{CURRENT, DEPLOY_PREFIX, IMAGES_DIR, PREFIX, REFS_DIR};
use crate::tree::error::RepoError;
use crate::tree::{Digest, Repo};

pub mod error;
pub mod fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysrootMode {
    ReadOnly,
    ReadWrite,
}

impl From<SysrootMode> for MountFlags {
    fn from(mode: SysrootMode) -> Self {
        match mode {
            SysrootMode::ReadOnly => MountFlags::RDONLY,
            SysrootMode::ReadWrite => MountFlags::empty(),
        }
    }
}

pub struct Sysroot {
    repo: Repo,
    pub(crate) deploys_dir: PathBuf,
}

impl Sysroot {
    pub fn new(mode: SysrootMode) -> Result<Self, SysrootError> {
        let sysroot_path = Path::new(ROOT_DIR).join(SYSROOT_DIR);

        let is_mounted = match statx(CWD, &sysroot_path, AtFlags::empty(), StatxFlags::BASIC_STATS) {
            Ok(status) => status.stx_attributes.contains(StatxAttributes::MOUNT_ROOT),
            Err(Errno::NOENT) => false,
            Err(errno) => return Err(errno.into()),
        };

        if !is_mounted {
            return Err(SysrootError::SysrootNotMounted);
        }

        unsafe { unshare_unsafe(UnshareFlags::NEWNS) }?;
        mount_change(ROOT_DIR, MountPropagationFlags::REC | MountPropagationFlags::PRIVATE)?;
        mount_remount(&sysroot_path, MountFlags::BIND | MountFlags::from(mode), "")?;

        Self::open(&sysroot_path)
    }

    pub fn init(root: &Path) -> Result<Self, SysrootError> {
        set_permissions(root, Permissions::from_mode(SYSROOT_ROOT_MODE))?;

        let deploys_dir = root.join(DEPLOYS_DIR);
        create_dir_all(&deploys_dir)?;

        let repo = Repo::init(&root.join(REPO_DIR))?;

        Ok(Self { repo, deploys_dir })
    }

    pub fn open(root: &Path) -> Result<Self, SysrootError> {
        let deploys_dir = root.join(DEPLOYS_DIR);
        if !deploys_dir.try_exists()? {
            return Err(SysrootError::DeploysDirNotFound);
        }

        let repo = Repo::open(&root.join(REPO_DIR))?;

        Ok(Self { repo, deploys_dir })
    }

    pub fn repo(&self) -> &Repo {
        &self.repo
    }

    pub fn list(&self) -> Result<impl Iterator<Item = Result<SystemDeploy, SysrootError>>, SysrootError> {
        let refs = self
            .repo
            .repository()
            .list_image_refs(DEPLOY_PREFIX)
            .map_err(RepoError::from)?;

        Ok(refs.into_iter().map(|(deploy_name, _)| {
            let digest = Digest::from_hex(&deploy_name).map_err(|_| SysrootError::InvalidDeploy)?;

            Ok(SystemDeploy::open(self, digest)?)
        }))
    }

    pub fn current(&self) -> Result<SystemDeploy, SysrootError> {
        let (_, target) = self
            .repo
            .repository()
            .list_image_refs(PREFIX)
            .map_err(RepoError::from)?
            .into_iter()
            .find(|(name, _)| name == CURRENT)
            .ok_or(SysrootError::PointerNotFound)?;

        let digest = Path::new(&target)
            .file_name()
            .and_then(OsStr::to_str)
            .and_then(|deploy_name| Digest::from_hex(deploy_name).ok())
            .ok_or(SysrootError::InvalidPointer)?;

        Ok(SystemDeploy::open(self, digest)?)
    }

    pub fn set_current(&self, deploy: &SystemDeploy) -> Result<(), SysrootError> {
        self.repo
            .repository()
            .symlink(
                Path::new(REFS_DIR).join(PREFIX).join(CURRENT),
                Path::new(IMAGES_DIR).join(deploy.digest().to_hex()),
            )
            .map_err(RepoError::from)?;

        Ok(())
    }
}
