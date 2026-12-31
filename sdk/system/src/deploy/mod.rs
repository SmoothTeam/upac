// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fs::{File, create_dir, read_dir, remove_dir_all, rename};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use rustix::fs::{AtFlags, IFlags, ioctl_getflags, ioctl_setflags, readlinkat, unlinkat};

use up_abi_kit::error::ErrorKind;

use self::layout::{
    CURRENT_REF, DEPLOY_REFS_DIR, ETC_DIR, IMAGES_DIR, NEXT_REF, STAGING_DIR, UPPER_DIR, VAR_LINK, VAR_LINK_TARGET,
};

use crate::sysroot::Sysroot;
use crate::sysroot::layout::DEPLOYS_DIR;
use crate::tree::Digest;

pub mod layout {
    up_const_kit::constants!("src/deploy/_constants.toml");
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deploy {
    digest: Digest,
    dir: PathBuf,
}

impl Deploy {
    pub fn create(sysroot: &Sysroot, digest: Digest, config_from: Option<&Self>) -> Result<Self, ErrorKind> {
        let sysroot_dir = sysroot.root().join(DEPLOYS_DIR).join(digest.to_hex());
        let deploy = Self {
            dir: sysroot_dir,
            digest,
        };

        sysroot.repository().open_digest(deploy.digest.object_id())?;

        if deploy.dir.try_exists()? {
            return Err(ErrorKind::AlreadyExists);
        }

        let staging_dir = sysroot.root().join(STAGING_DIR);
        if staging_dir.try_exists()? {
            remove_dir_all(&staging_dir)?;
        }

        create_dir(&staging_dir)?;
        create_dir(staging_dir.join(ETC_DIR))?;
        symlink(VAR_LINK_TARGET, staging_dir.join(VAR_LINK))?;

        if let Some(source) = config_from {
            source.copy_upper(&staging_dir)?;
        }

        deploy.write_ref(sysroot, Path::new(DEPLOY_REFS_DIR).join(deploy.digest.to_hex()))?;

        sysroot.repository().sync()?;
        rename(&staging_dir, &deploy.dir)?;

        Ok(deploy)
    }

    pub fn remove(self, sysroot: &Sysroot) -> Result<(), ErrorKind> {
        if self.is_pinned()? {
            return Err(ErrorKind::Busy);
        }

        for pointer in [Self::current(sysroot), Self::next(sysroot)] {
            match pointer {
                Ok(digest) if digest == self.digest => return Err(ErrorKind::Busy),
                Ok(_) | Err(ErrorKind::NotFound) => {}
                Err(error) => return Err(error),
            }
        }

        unlinkat(
            sysroot.repository().repo_fd(),
            Path::new(DEPLOY_REFS_DIR).join(self.digest.to_hex()),
            AtFlags::empty(),
        )?;

        Ok(remove_dir_all(self.dir)?)
    }

    pub fn open(sysroot: &Sysroot, digest: Digest) -> Result<Self, ErrorKind> {
        let deploy = Self {
            dir: sysroot.root().join(DEPLOYS_DIR).join(digest.to_hex()),
            digest,
        };

        if !deploy.dir.try_exists()? {
            return Err(ErrorKind::NotFound);
        }

        sysroot.repository().open_digest(deploy.digest.object_id())?;

        Ok(deploy)
    }

    pub fn list(sysroot: &Sysroot) -> Result<impl Iterator<Item = Result<Self, ErrorKind>>, ErrorKind> {
        Ok(read_dir(sysroot.root().join(DEPLOYS_DIR))?.map(|entry| {
            let entry = entry?;
            let name = entry.file_name();

            Ok(Self {
                digest: Digest::from_hex(name.to_str().ok_or(ErrorKind::InvalidEntry)?)?,
                dir: entry.path(),
            })
        }))
    }

    pub fn current(sysroot: &Sysroot) -> Result<Digest, ErrorKind> {
        Self::read_ref(sysroot, CURRENT_REF)
    }

    pub fn next(sysroot: &Sysroot) -> Result<Digest, ErrorKind> {
        Self::read_ref(sysroot, NEXT_REF)
    }

    pub fn set_current(&self, sysroot: &Sysroot) -> Result<(), ErrorKind> {
        self.write_ref(sysroot, CURRENT_REF)
    }

    pub fn set_next(&self, sysroot: &Sysroot) -> Result<(), ErrorKind> {
        self.write_ref(sysroot, NEXT_REF)
    }

    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    pub fn is_pinned(&self) -> Result<bool, ErrorKind> {
        Ok(ioctl_getflags(File::open(&self.dir)?)?.contains(IFlags::IMMUTABLE))
    }

    pub fn set_pinned(&self) -> Result<(), ErrorKind> {
        let dir = File::open(&self.dir)?;

        Ok(ioctl_setflags(&dir, ioctl_getflags(&dir)? | IFlags::IMMUTABLE)?)
    }

    pub fn unset_pinned(&self) -> Result<(), ErrorKind> {
        let dir = File::open(&self.dir)?;

        Ok(ioctl_setflags(&dir, ioctl_getflags(&dir)? - IFlags::IMMUTABLE)?)
    }

    fn copy_upper(&self, target_dir: &Path) -> Result<(), ErrorKind> {
        let upper_dir = self.dir.join(ETC_DIR).join(UPPER_DIR);
        if !upper_dir.try_exists()? {
            return Ok(());
        }

        let output = Command::new("cp")
            .args(["--archive", "--preserve=xattr"])
            .arg(upper_dir)
            .arg(target_dir.join(ETC_DIR))
            .output()
            .map_err(|_| ErrorKind::ToolNotInstalled)?;

        if !output.status.success() {
            return Err(ErrorKind::ToolFailed);
        }

        Ok(())
    }

    fn read_ref(sysroot: &Sysroot, path: &str) -> Result<Digest, ErrorKind> {
        let target = readlinkat(sysroot.repository().repo_fd(), path, Vec::new())?;
        let (_, hex) = target.to_str()?.rsplit_once('/').ok_or(ErrorKind::InvalidEntry)?;

        Digest::from_hex(hex)
    }

    fn write_ref(&self, sysroot: &Sysroot, path: impl AsRef<Path>) -> Result<(), ErrorKind> {
        let image_path = Path::new(IMAGES_DIR).join(self.digest.to_hex());

        Ok(sysroot.repository().symlink(path.as_ref(), image_path)?)
    }
}
