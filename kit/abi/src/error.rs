// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::FromBytesWithNulError;

#[cfg(feature = "io")]
use std::fs::TryLockError;
#[cfg(feature = "io")]
use std::io::{Error as IoError, ErrorKind as IoErrorKind};
use std::mem::size_of;
use std::str::Utf8Error;

#[cfg(feature = "composefs")]
use anyhow::Error as AnyhowError;

#[cfg(feature = "composefs")]
use composefs::ImageNotFound;
#[cfg(feature = "composefs")]
use composefs::erofs::reader::ErofsReaderError;
#[cfg(feature = "composefs")]
use composefs::fsverity::{CompareVerityError, EnableVerityError, MeasureVerityError};
#[cfg(feature = "composefs")]
use composefs::generic_tree::ImageError;
#[cfg(feature = "composefs")]
use composefs::repository::RepositoryOpenError;

#[cfg(feature = "rustix")]
use rustix::io::Errno;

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

#[cfg(feature = "io")]
impl From<IoErrorKind> for ErrorKind {
    fn from(kind: IoErrorKind) -> Self {
        match kind {
            IoErrorKind::NotFound => ErrorKind::NotFound,
            IoErrorKind::PermissionDenied => ErrorKind::PermissionDenied,
            IoErrorKind::AlreadyExists => ErrorKind::AlreadyExists,
            IoErrorKind::StorageFull => ErrorKind::NoSpaceLeft,
            _ => ErrorKind::Unexpected,
        }
    }
}

#[cfg(feature = "io")]
impl From<IoError> for ErrorKind {
    fn from(error: IoError) -> Self {
        error.kind().into()
    }
}

#[cfg(feature = "io")]
impl From<TryLockError> for ErrorKind {
    fn from(error: TryLockError) -> Self {
        match error {
            TryLockError::WouldBlock => ErrorKind::Busy,
            TryLockError::Error(error) => error.into(),
        }
    }
}

#[cfg(feature = "rustix")]
impl From<Errno> for ErrorKind {
    fn from(errno: Errno) -> Self {
        IoError::from(errno).into()
    }
}

#[cfg(feature = "composefs")]
impl From<RepositoryOpenError> for ErrorKind {
    fn from(error: RepositoryOpenError) -> Self {
        match error {
            RepositoryOpenError::MetadataMissing | RepositoryOpenError::OldFormatRepository => {
                ErrorKind::NotInitialized
            }
            RepositoryOpenError::MetadataInvalid(_) => ErrorKind::ReadFailed,
            RepositoryOpenError::Io(error) => error.into(),
            RepositoryOpenError::AlgorithmMismatch { .. }
            | RepositoryOpenError::UnsupportedVersion { .. }
            | RepositoryOpenError::IncompatibleFeatures(_) => ErrorKind::Unexpected,
        }
    }
}

#[cfg(feature = "composefs")]
impl From<ImageError> for ErrorKind {
    fn from(error: ImageError) -> Self {
        match error {
            ImageError::NotFound(_) => ErrorKind::NotFound,
            ImageError::InvalidFilename(_) => ErrorKind::InvalidPath,
            ImageError::NotADirectory(_) | ImageError::IsADirectory(_) | ImageError::IsNotRegular(_) => {
                ErrorKind::InvalidEntry
            }
            ImageError::LeafIdOutOfBounds(..) | ImageError::OrphanedLeaves(_) => ErrorKind::Unexpected,
        }
    }
}

#[cfg(feature = "composefs")]
impl From<&EnableVerityError> for ErrorKind {
    fn from(error: &EnableVerityError) -> Self {
        match error {
            EnableVerityError::FilesystemNotSupported => ErrorKind::UnsupportedFilesystem,
            EnableVerityError::Io(error) => error.kind().into(),
            _ => ErrorKind::Unexpected,
        }
    }
}

#[cfg(feature = "composefs")]
impl From<&CompareVerityError> for ErrorKind {
    fn from(error: &CompareVerityError) -> Self {
        match error {
            CompareVerityError::DigestMismatch { .. } => ErrorKind::ChecksumMismatch,
            CompareVerityError::Measure(MeasureVerityError::FilesystemNotSupported) => ErrorKind::UnsupportedFilesystem,
            CompareVerityError::Measure(MeasureVerityError::Io(error)) => error.kind().into(),
            CompareVerityError::Measure(_) => ErrorKind::Unexpected,
        }
    }
}

#[cfg(feature = "composefs")]
impl From<AnyhowError> for ErrorKind {
    fn from(error: AnyhowError) -> Self {
        if let Some(error) = error.downcast_ref::<IoError>() {
            error.kind().into()
        } else if let Some(errno) = error.downcast_ref::<Errno>() {
            (*errno).into()
        } else if let Some(error) = error.downcast_ref::<EnableVerityError>() {
            error.into()
        } else if let Some(error) = error.downcast_ref::<CompareVerityError>() {
            error.into()
        } else if error.is::<ImageNotFound>() {
            ErrorKind::NotFound
        } else if error.is::<ErofsReaderError>() {
            ErrorKind::ReadFailed
        } else {
            ErrorKind::Unexpected
        }
    }
}
