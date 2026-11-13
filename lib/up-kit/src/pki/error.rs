// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::array::TryFromSliceError;

use der::Error as DerError;

use ed25519_dalek::pkcs8::Error as Pkcs8Error;

use rustix::io::Errno;

use x509_cert::builder::Error as BuilderError;
use x509_cert::spki::Error as SpkiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PkiError {
    Malformed,
    InvalidSignature,
    Generation,
}

impl From<DerError> for PkiError {
    fn from(_: DerError) -> Self {
        PkiError::Malformed
    }
}

impl From<Pkcs8Error> for PkiError {
    fn from(_: Pkcs8Error) -> Self {
        PkiError::Malformed
    }
}

impl From<SpkiError> for PkiError {
    fn from(_: SpkiError) -> Self {
        PkiError::Malformed
    }
}

impl From<BuilderError> for PkiError {
    fn from(_: BuilderError) -> Self {
        PkiError::Generation
    }
}

impl From<Errno> for PkiError {
    fn from(_: Errno) -> Self {
        PkiError::Generation
    }
}

impl From<TryFromSliceError> for PkiError {
    fn from(_: TryFromSliceError) -> Self {
        PkiError::Malformed
    }
}
