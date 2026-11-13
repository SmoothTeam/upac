// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::OsStr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::buffer::spare_capacity;
use rustix::fs::{XattrFlags, fsetxattr, getxattr, getxattr_query};
use rustix::io::Errno;

use tempfile::NamedTempFile;

use crate::deploy::SystemDeploy;
use crate::deploy::error::DeployError;
use crate::entry::ConfigSnapshotEntry;
use crate::layout::config::snapshot::{DIGEST_XATTR, MESSAGE_XATTR};
use crate::tree::Digest;

impl ConfigSnapshotEntry {
    pub fn new(digest: &Digest, message: Option<String>) -> Self {
        Self {
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .as_nanos(),
            digest: digest.to_hex(),
            message,
        }
    }

    pub(crate) fn read(deploy: &SystemDeploy, record_name: &OsStr) -> Result<Self, DeployError> {
        fn read_xattr_text(record: &Path, name: &str) -> Result<Option<String>, DeployError> {
            let size = match getxattr_query(record, name) {
                Ok(size) => size,
                Err(Errno::NODATA) => return Ok(None),
                Err(errno) => return Err(errno.into()),
            };

            let mut value = Vec::with_capacity(size);
            getxattr(record, name, spare_capacity(&mut value))?;

            String::from_utf8(value)
                .map(Some)
                .map_err(|_| DeployError::InvalidSnapshot)
        }

        let record = deploy.history_dir().join(record_name);

        let timestamp = record_name
            .to_str()
            .and_then(|record_name| record_name.parse().ok())
            .ok_or(DeployError::InvalidSnapshot)?;

        let digest = read_xattr_text(&record, DIGEST_XATTR)?.ok_or(DeployError::InvalidSnapshot)?;
        Digest::from_hex(&digest).map_err(|_| DeployError::InvalidSnapshot)?;

        Ok(Self {
            timestamp,
            digest,
            message: read_xattr_text(&record, MESSAGE_XATTR)?,
        })
    }

    pub(crate) fn write(&self, deploy: &SystemDeploy) -> Result<(), DeployError> {
        let record = NamedTempFile::new_in(deploy.dir())?;
        fsetxattr(
            record.as_file(),
            DIGEST_XATTR,
            self.digest.as_bytes(),
            XattrFlags::empty(),
        )?;

        if let Some(message) = &self.message {
            fsetxattr(record.as_file(), MESSAGE_XATTR, message.as_bytes(), XattrFlags::empty())?;
        }

        record
            .persist_noclobber(deploy.history_dir().join(self.timestamp.to_string()))
            .map_err(|error| error.error)?;

        Ok(())
    }
}
