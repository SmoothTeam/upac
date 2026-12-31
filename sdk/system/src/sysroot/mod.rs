// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fs::{Permissions, create_dir_all, set_permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use composefs::repository::{GcResult, Repository, RepositoryConfig};

use rustix::fs::CWD;
use rustix::mount::{MountFlags, MountPropagationFlags, mount_change, mount_remount};
use rustix::thread::{UnshareFlags, unshare_unsafe};

use up_abi_kit::error::ErrorKind;

use self::layout::{DEPLOYS_DIR, REPO_DIR, ROOT_DIR, SYSROOT_DIR, SYSROOT_ROOT_MODE, VAR_DIR};

use crate::tree::{Digest, ObjectID};

pub mod layout {
    up_const_kit::constants!("src/sysroot/_constants.toml");
}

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
    root: PathBuf,
    repository: Repository<ObjectID>,
}

impl Sysroot {
    pub fn new(mode: SysrootMode) -> Result<Self, ErrorKind> {
        let root = Path::new(ROOT_DIR).join(SYSROOT_DIR);

        unsafe { unshare_unsafe(UnshareFlags::NEWNS) }?;
        mount_change(ROOT_DIR, MountPropagationFlags::REC | MountPropagationFlags::PRIVATE)?;
        mount_remount(&root, MountFlags::BIND | MountFlags::from(mode), "")?;

        let repository = Repository::open_path(CWD, root.join(REPO_DIR))?;

        Ok(Self { root, repository })
    }

    pub fn init(root: &Path) -> Result<Self, ErrorKind> {
        set_permissions(root, Permissions::from_mode(SYSROOT_ROOT_MODE))?;

        create_dir_all(root.join(DEPLOYS_DIR))?;
        create_dir_all(root.join(VAR_DIR))?;

        let (repository, _is_created) = Repository::init_path(CWD, root.join(REPO_DIR), RepositoryConfig::default())?;

        Ok(Self {
            root: root.to_owned(),
            repository,
        })
    }

    pub fn open(root: &Path) -> Result<Self, ErrorKind> {
        Ok(Self {
            root: root.to_owned(),
            repository: Repository::open_path(CWD, root.join(REPO_DIR))?,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn repository(&self) -> &Repository<ObjectID> {
        &self.repository
    }

    pub fn gc(&self, kept_images: Option<&[Digest]>) -> Result<GcResult, ErrorKind> {
        let digests: Vec<String> = kept_images.unwrap_or_default().iter().map(Digest::to_hex).collect();
        let names: Vec<&str> = digests.iter().map(String::as_str).collect();

        Ok(self.repository.gc(&names)?)
    }
}
