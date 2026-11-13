// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use composefs::tree::Inode;

use super::ImageBuilder;
use super::error::ImageError;

use crate::layout::image::base::DIRS as BASE_DIRS;
use crate::layout::image::paths::CMP_DIR;
use crate::package::PackageId;
use crate::store::PackageNodeKind;
use crate::store::package::PackageStore;
use crate::tree::Repo;

impl ImageBuilder {
    pub fn uninstall(&mut self, repo: &Repo, package: &PackageId) -> Result<(), ImageError> {
        let view = self.builder.view();
        let store = PackageStore::read(view);

        if !store.contains(package) {
            return Err(ImageError::PackageNotInstalled);
        }

        let mut shared = HashSet::new();

        for other in store.list(repo)? {
            let other = PackageId::from(&other);

            if other != *package {
                shared.extend(store.nodes(&other)?);
            }
        }

        let mut directories: Vec<PathBuf> = Vec::new();
        let mut leaves = HashSet::new();

        for node in store.nodes(package)? {
            if shared.contains(&node) {
                continue;
            }

            match node.kind() {
                PackageNodeKind::Dir => directories.push(store.node_directory(package, &node)?),
                PackageNodeKind::File | PackageNodeKind::Symlink => {
                    leaves.insert(store.node_leaf(package, &node)?);
                }
            }
        }

        let places: Vec<PathBuf> = view
            .walk(CMP_DIR)?
            .filter_map(|(place, inode)| match inode {
                Inode::Leaf(leaf_id, _) if leaves.contains(leaf_id) => Some(place),
                _ => None,
            })
            .collect();

        for place in &places {
            self.builder.remove(place)?;
        }

        directories.retain(|directory| !BASE_DIRS.iter().any(|base_dir| Path::new(base_dir) == directory));
        directories.sort();

        for directory in directories.iter().rev() {
            if self
                .builder
                .view()
                .list(directory)
                .is_ok_and(|entries| entries.is_empty())
            {
                self.builder.remove(directory)?;
            }
        }

        PackageStore::write(&mut self.builder).remove(package)?;

        Ok(())
    }
}
