// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use super::ImageBuilder;
use super::error::ImageError;
use super::storage::Storage;

use crate::package::StorageId;
use crate::store::package::PackageStore;

impl ImageBuilder {
    pub fn uninstall(&mut self, package: &StorageId) -> Result<(), ImageError> {
        if !PackageStore::read(self.builder.view()).contains(package) {
            return Err(ImageError::PackageNotInstalled);
        }

        Storage::new(&mut self.builder).release(package)
    }
}
