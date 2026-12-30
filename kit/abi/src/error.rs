// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::FromBytesWithNulError;
use std::fs::TryLockError;
use std::io::{Error as IoError, ErrorKind as IoErrorKind};
use std::mem::size_of;
use std::str::Utf8Error;

use up_macro_kit::{CEnum, CStruct};

use zerocopy::SizeError;

use crate::SUCCESS_STATUS;
use crate::ffi::CSlice;
use crate::state::{CommandState, Operation};

impl Default for CError {
    fn default() -> Self {
        CError {
            struct_size: size_of::<CError>(),
            operation: 0,
            state: 0,
            kind: 0,
            subject: CSlice::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, CStruct)]
#[abi(lib = 4, boot = 4, decode = 4, setup = 3, size = 40, layout = 0x8fc6537f9d3ae1de)]
pub struct Error {
    #[c(u32)]
    pub operation: Operation,
    pub state: u32,
    #[c(u32)]
    pub kind: ErrorKind,
    #[c(CSlice)]
    #[optional]
    pub subject: Option<String>,
}

impl Error {
    pub fn new<State: CommandState>(state: State, kind: ErrorKind) -> Self {
        Error {
            operation: State::OPERATION,
            state: state.as_u32(),
            kind,
            subject: None,
        }
    }

    pub fn with_subject(mut self, subject: Option<String>) -> Self {
        self.subject = subject;
        self
    }

    pub fn check(code: i32, error: &CError) -> Result<Self, ErrorKind> {
        if code == SUCCESS_STATUS {
            return Err(ErrorKind::ErrorNotFound);
        }

        Error::try_from(error)
    }
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, CEnum)]
pub enum ErrorKind {
    Unexpected = 1,
    OutOfMemory = 2,
    NotFound = 3,
    AlreadyExists = 4,
    PermissionDenied = 5,
    InvalidPath = 6,
    NoSpaceLeft = 7,
    Cancelled = 8,
    ReadFailed = 9,
    WriteFailed = 10,
    NotInitialized = 11,
    AbiMismatch = 12,
    InvalidEntry = 13,
    NotAPartition = 14,
    WrongPartitionType = 15,
    UnsupportedFilesystem = 16,
    ToolNotInstalled = 17,
    ToolFailed = 18,
    RollbackFailed = 19,
    ChecksumMismatch = 20,
    UnsupportedFormat = 21,
    MissingMetadata = 22,
    MalformedMetadata = 23,
    EfiUnavailable = 24,
    ErrorNotFound = 25,
    Busy = 26,
}

impl From<IoError> for ErrorKind {
    fn from(error: IoError) -> Self {
        match error.kind() {
            IoErrorKind::NotFound => ErrorKind::NotFound,
            IoErrorKind::PermissionDenied => ErrorKind::PermissionDenied,
            IoErrorKind::AlreadyExists => ErrorKind::AlreadyExists,
            IoErrorKind::StorageFull => ErrorKind::NoSpaceLeft,
            _ => ErrorKind::Unexpected,
        }
    }
}

impl From<FromBytesWithNulError> for ErrorKind {
    fn from(_: FromBytesWithNulError) -> Self {
        ErrorKind::InvalidEntry
    }
}

impl From<Utf8Error> for ErrorKind {
    fn from(_: Utf8Error) -> Self {
        ErrorKind::InvalidEntry
    }
}

impl<Source, Destination: ?Sized> From<SizeError<Source, Destination>> for ErrorKind {
    fn from(_: SizeError<Source, Destination>) -> Self {
        ErrorKind::AbiMismatch
    }
}

impl From<TryLockError> for ErrorKind {
    fn from(error: TryLockError) -> Self {
        match error {
            TryLockError::WouldBlock => ErrorKind::Busy,
            TryLockError::Error(error) => error.into(),
        }
    }
}
