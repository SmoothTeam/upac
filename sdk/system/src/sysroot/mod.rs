// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fs::{Permissions, create_dir_all, read_dir, remove_dir_all, set_permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use composefs::repository::{GcResult, Repository, RepositoryConfig};

use rustix::fs::{AtFlags, CWD, readlinkat, statat};
use rustix::io::Errno;
use rustix::mount::{MountFlags, MountPropagationFlags, mount_change, mount_remount};
use rustix::thread::{UnshareFlags, unshare_unsafe};

use up_abi_kit::error::ErrorKind;

use self::layout::{
    CURRENT_REF, DEPLOY_REFS, DEPLOYS_DIR, IMAGES_DIR, NEXT_REF, REFS_DIR, REPO_DIR, ROOT_DIR, SYSROOT_DIR,
    SYSROOT_ROOT_MODE, VAR_DIR,
};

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

    pub fn current(&self) -> Result<Digest, ErrorKind> {
        self.read_ref(CURRENT_REF)
    }

    pub fn next(&self) -> Result<Digest, ErrorKind> {
        self.read_ref(NEXT_REF)
    }

    pub fn set_current(&self, digest: &Digest) -> Result<(), ErrorKind> {
        self.write_ref(CURRENT_REF, digest)
    }

    pub fn set_next(&self, digest: &Digest) -> Result<(), ErrorKind> {
        self.write_ref(NEXT_REF, digest)
    }

    pub fn gc(&self, kept_images: Option<&[Digest]>) -> Result<GcResult, ErrorKind> {
        let refs_dir = Path::new(REFS_DIR).join(DEPLOY_REFS);

        for entry in read_dir(self.root.join(DEPLOYS_DIR))? {
            let entry = entry?;
            let ref_path = refs_dir.join(entry.file_name());

            match statat(self.repository.repo_fd(), ref_path, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(_) => {}
                Err(Errno::NOENT) => remove_dir_all(entry.path())?,
                Err(errno) => return Err(errno.into()),
            }
        }

        let digests: Vec<String> = kept_images.unwrap_or_default().iter().map(Digest::to_hex).collect();
        let names: Vec<&str> = digests.iter().map(String::as_str).collect();

        Ok(self.repository.gc(&names)?)
    }

    fn read_ref(&self, name: &str) -> Result<Digest, ErrorKind> {
        let target = readlinkat(self.repository.repo_fd(), Path::new(REFS_DIR).join(name), Vec::new())?;
        let (_, hex) = target.to_str()?.rsplit_once('/').ok_or(ErrorKind::InvalidEntry)?;

        Digest::from_hex(hex)
    }

    fn write_ref(&self, name: &str, digest: &Digest) -> Result<(), ErrorKind> {
        let refs_dir = Path::new(REFS_DIR);
        let deploy_ref = refs_dir.join(DEPLOY_REFS).join(digest.to_hex());
        statat(self.repository.repo_fd(), deploy_ref, AtFlags::empty())?;

        let image_path = Path::new(IMAGES_DIR).join(digest.to_hex());

        Ok(self.repository.symlink(refs_dir.join(name), image_path)?)
    }
}
