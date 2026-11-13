// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::os::fd::OwnedFd;

use rustix::io::Errno;
use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, bind, socket_with};

use crate::error::ErrorKind;

use crate::layout::stage::runtime::LOCK_ADDRESS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockError {
    Busy,
    ReadOnly,
    Denied,
    PathMissing,
    Unexpected(Errno),
}

impl From<Errno> for LockError {
    fn from(errno: Errno) -> Self {
        match errno {
            Errno::ADDRINUSE => LockError::Busy,
            Errno::ROFS => LockError::ReadOnly,
            Errno::PERM | Errno::ACCESS => LockError::Denied,
            Errno::NOENT => LockError::PathMissing,
            other => LockError::Unexpected(other),
        }
    }
}

impl From<LockError> for ErrorKind {
    fn from(error: LockError) -> Self {
        match error {
            LockError::Busy => ErrorKind::Unexpected,
            LockError::ReadOnly | LockError::Denied => ErrorKind::PermissionDenied,
            LockError::PathMissing => ErrorKind::InvalidPath,
            LockError::Unexpected(_) => ErrorKind::Unexpected,
        }
    }
}

pub(crate) struct Lock {
    _socket: OwnedFd,
}

impl Lock {
    pub(crate) fn acquire() -> Result<Lock, LockError> {
        let socket = socket_with(AddressFamily::UNIX, SocketType::STREAM, SocketFlags::CLOEXEC, None)?;
        let address = SocketAddrUnix::new_abstract_name(LOCK_ADDRESS.as_bytes())?;

        bind(&socket, &address)?;

        Ok(Lock { _socket: socket })
    }
}
