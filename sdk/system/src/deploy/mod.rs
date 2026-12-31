// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::CStr;
use std::fs::{File, copy, create_dir, read_link, remove_dir_all, set_permissions, symlink_metadata};
use std::io::Error;
use std::os::unix::fs::{MetadataExt, lchown, symlink};
use std::path::{Path, PathBuf};

use rustix::fs::{
    AtFlags, CWD, FileType, IFlags, Mode, XattrFlags, ioctl_getflags, ioctl_setflags, lgetxattr, lgetxattr_query,
    llistxattr, llistxattr_query, lsetxattr, mknodat, statat, unlinkat,
};

use walkdir::WalkDir;

use up_abi_kit::error::ErrorKind;

use self::layout::{ETC_DIR, UPPER_DIR, VAR_LINK, VAR_LINK_TARGET};

use crate::sysroot::Sysroot;
use crate::sysroot::layout::{DEPLOY_REFS, DEPLOYS_DIR, IMAGES_DIR, REFS_DIR};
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

        create_dir(&deploy.dir)?;
        create_dir(deploy.dir.join(ETC_DIR))?;
        symlink(VAR_LINK_TARGET, deploy.dir.join(VAR_LINK))?;

        if let Some(source) = config_from {
            let upper_dir = source.dir.join(ETC_DIR).join(UPPER_DIR);

            if upper_dir.try_exists()? {
                Self::copy_config(&upper_dir, &deploy.dir.join(ETC_DIR).join(UPPER_DIR))?;
            }
        }

        sysroot.repository().sync()?;

        let image_path = Path::new(IMAGES_DIR).join(deploy.digest.to_hex());
        sysroot.repository().symlink(deploy.ref_path(), image_path)?;

        Ok(deploy)
    }

    pub fn remove(self, sysroot: &Sysroot) -> Result<(), ErrorKind> {
        if self.is_pinned()? {
            return Err(ErrorKind::Busy);
        }

        for pointer in [sysroot.current(), sysroot.next()] {
            match pointer {
                Ok(digest) if digest == self.digest => return Err(ErrorKind::Busy),
                Ok(_) | Err(ErrorKind::NotFound) => {}
                Err(error) => return Err(error),
            }
        }

        unlinkat(sysroot.repository().repo_fd(), self.ref_path(), AtFlags::empty())?;

        Ok(remove_dir_all(self.dir)?)
    }

    pub fn open(sysroot: &Sysroot, digest: Digest) -> Result<Self, ErrorKind> {
        let deploy = Self {
            dir: sysroot.root().join(DEPLOYS_DIR).join(digest.to_hex()),
            digest,
        };

        statat(sysroot.repository().repo_fd(), deploy.ref_path(), AtFlags::empty())?;
        sysroot.repository().open_digest(deploy.digest.object_id())?;

        Ok(deploy)
    }

    pub fn list(sysroot: &Sysroot) -> Result<impl Iterator<Item = Result<Self, ErrorKind>>, ErrorKind> {
        let refs = sysroot.repository().list_image_refs(DEPLOY_REFS)?;

        Ok(refs.into_iter().map(|(name, _)| {
            Ok(Self {
                digest: Digest::from_hex(&name)?,
                dir: sysroot.root().join(DEPLOYS_DIR).join(name),
            })
        }))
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

    fn copy_config(from: &Path, to: &Path) -> Result<(), ErrorKind> {
        for entry in WalkDir::new(from) {
            let entry = entry.map_err(Error::from)?;
            let source = entry.path();
            let target = to.join(source.strip_prefix(from).map_err(|_| ErrorKind::InvalidEntry)?);

            let metadata = symlink_metadata(source)?;
            let mode = metadata.mode();
            let file_type = FileType::from_raw_mode(mode);

            match file_type {
                FileType::Directory => create_dir(&target)?,
                FileType::Symlink => symlink(read_link(source)?, &target)?,
                FileType::RegularFile => {
                    copy(source, &target)?;
                    File::open(&target)?.set_modified(metadata.modified()?)?;
                }
                _ => mknodat(CWD, &target, file_type, Mode::from_raw_mode(mode), metadata.rdev())?,
            }

            lchown(&target, Some(metadata.uid()), Some(metadata.gid()))?;

            if file_type != FileType::Symlink {
                set_permissions(&target, metadata.permissions())?;
            }

            let mut names = vec![0; llistxattr_query(source)?];
            llistxattr(source, &mut names)?;

            for name in names.split_inclusive(|byte| *byte == 0) {
                let name = CStr::from_bytes_with_nul(name)?;

                let mut value = vec![0; lgetxattr_query(source, name)?];
                lgetxattr(source, name, &mut value)?;
                lsetxattr(&target, name, &value, XattrFlags::empty())?;
            }
        }

        Ok(())
    }

    fn ref_path(&self) -> PathBuf {
        Path::new(REFS_DIR).join(DEPLOY_REFS).join(self.digest.to_hex())
    }
}
