// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::FromBytesWithNulError;
use std::io::{Error as IoError, ErrorKind as IoErrorKind};
use std::mem::size_of;
use std::str::Utf8Error;

use up_macro_kit::{CEnum, CFree, CTryToRust, CValidate, RustToC};

use zerocopy::SizeError;

use crate::SUCCESS_STATUS;
use crate::ffi::CSlice;
use crate::state::{CommandState, Operation, REQUEST_STATE};

#[repr(C)]
#[derive(Clone, Copy, CFree, CValidate)]
pub struct CError {
    pub struct_size: usize,

    pub operation: u32,
    pub state: u32,
    pub kind: u32,
    #[optional]
    pub subject: CSlice,
}

impl Default for CError {
    fn default() -> Self {
        CError {
            struct_size: size_of::<CError>(),
            operation: 0,
            state: 0,
            kind: 0,
            subject: CSlice::from_slice(None),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, CTryToRust, RustToC)]
pub struct Error {
    pub operation: Operation,
    pub state: u32,
    pub kind: ErrorKind,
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

    pub fn request<State: CommandState>(kind: ErrorKind) -> Self {
        Error {
            operation: State::OPERATION,
            state: REQUEST_STATE,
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
