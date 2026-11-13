// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use crate::error::ErrorKind;

use crate::store::error::DatabaseError;
use crate::tree::error::RepoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageError {
    PackageExists,
    PackageNotInstalled,
    MissingBase,
    MissingParent,
    PathConflict,
    DirectoryConflict,
    HookConflict,
    Tree(RepoError),
    Database(DatabaseError),
}

impl From<RepoError> for ImageError {
    fn from(error: RepoError) -> Self {
        ImageError::Tree(error)
    }
}

impl From<DatabaseError> for ImageError {
    fn from(error: DatabaseError) -> Self {
        ImageError::Database(error)
    }
}

impl From<ImageError> for ErrorKind {
    fn from(error: ImageError) -> Self {
        match error {
            ImageError::PathConflict | ImageError::DirectoryConflict | ImageError::HookConflict => {
                ErrorKind::InvalidEntry
            }
            ImageError::PackageExists => ErrorKind::AlreadyExists,
            ImageError::PackageNotInstalled | ImageError::MissingBase | ImageError::MissingParent => {
                ErrorKind::NotFound
            }
            ImageError::Tree(error) => error.into(),
            ImageError::Database(error) => error.into(),
        }
    }
}
