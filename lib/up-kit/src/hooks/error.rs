// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::io::Error as IoError;
use std::io::ErrorKind as IoErrorKind;
use std::str::Utf8Error;

use nix::errno::Errno;
use toml::de::Error as TomlError;

use upac_types::error::ErrorKind;

use crate::pki::error::PkiError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookError {
    Parse,
    NoTrigger,
    Io(IoErrorKind),
    Encoding,
    MalformedSignature,
    InvalidSignature,
    DuplicateHook(String),
    TriggerConflict {
        format: String,
        name: String,
        hooks: (String, String),
    },
    InvalidPath,
    Command(Option<i32>),
    Cancelled,
}

impl From<TomlError> for HookError {
    fn from(_: TomlError) -> Self {
        HookError::Parse
    }
}

impl From<IoError> for HookError {
    fn from(error: IoError) -> Self {
        HookError::Io(error.kind())
    }
}

impl From<Errno> for HookError {
    fn from(error: Errno) -> Self {
        HookError::Io(IoError::from(error).kind())
    }
}

impl From<Utf8Error> for HookError {
    fn from(_: Utf8Error) -> Self {
        HookError::Encoding
    }
}

impl From<PkiError> for HookError {
    fn from(error: PkiError) -> Self {
        match error {
            PkiError::Malformed => HookError::MalformedSignature,
            PkiError::InvalidSignature => HookError::InvalidSignature,
            PkiError::Generation => HookError::Parse,
        }
    }
}

impl From<HookError> for ErrorKind {
    fn from(error: HookError) -> Self {
        match error {
            HookError::Parse => ErrorKind::InvalidEntry,
            HookError::NoTrigger => ErrorKind::InvalidEntry,
            HookError::Io(_) => ErrorKind::ReadFailed,
            HookError::Encoding => ErrorKind::InvalidEntry,
            HookError::MalformedSignature => ErrorKind::InvalidEntry,
            HookError::InvalidSignature => ErrorKind::InvalidEntry,
            HookError::DuplicateHook(_) => ErrorKind::AlreadyExists,
            HookError::TriggerConflict { .. } => ErrorKind::InvalidEntry,
            HookError::InvalidPath => ErrorKind::InvalidPath,
            HookError::Command(_) => ErrorKind::ToolFailed,
            HookError::Cancelled => ErrorKind::Cancelled,
        }
    }
}
