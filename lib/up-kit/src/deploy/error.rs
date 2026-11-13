// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::io::{Error as IoError, ErrorKind as IoErrorKind};

use rustix::io::Errno;

use crate::error::ErrorKind;
use crate::tree::error::RepoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeployError {
    NotFound,
    AlreadyExists,
    InvalidSnapshot,
    Io(IoErrorKind),
    Repository(RepoError),
    System(Errno),
}

impl From<IoError> for DeployError {
    fn from(error: IoError) -> Self {
        DeployError::Io(error.kind())
    }
}

impl From<RepoError> for DeployError {
    fn from(error: RepoError) -> Self {
        DeployError::Repository(error)
    }
}

impl From<Errno> for DeployError {
    fn from(errno: Errno) -> Self {
        DeployError::System(errno)
    }
}

impl From<DeployError> for ErrorKind {
    fn from(error: DeployError) -> Self {
        match error {
            DeployError::NotFound => ErrorKind::NotFound,
            DeployError::AlreadyExists => ErrorKind::AlreadyExists,
            DeployError::InvalidSnapshot => ErrorKind::InvalidEntry,
            DeployError::Io(kind) => ErrorKind::from(IoError::from(kind)),
            DeployError::Repository(error) => error.into(),
            DeployError::System(_) => ErrorKind::Unexpected,
        }
    }
}
