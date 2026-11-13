// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::io::{Error as IoError, ErrorKind as IoErrorKind};

use crate::error::ErrorKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeployError {
    NotFound,
    AlreadyExists,
    InvalidSnapshot,
    Io(IoErrorKind),
}

impl From<IoError> for DeployError {
    fn from(error: IoError) -> Self {
        DeployError::Io(error.kind())
    }
}

impl From<DeployError> for ErrorKind {
    fn from(error: DeployError) -> Self {
        match error {
            DeployError::NotFound => ErrorKind::NotFound,
            DeployError::AlreadyExists => ErrorKind::AlreadyExists,
            DeployError::InvalidSnapshot => ErrorKind::InvalidEntry,
            DeployError::Io(kind) => ErrorKind::from(IoError::from(kind)),
        }
    }
}
