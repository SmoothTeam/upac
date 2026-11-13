// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use composefs::generic_tree::LeafContent;
use composefs::tree::Leaf;

use super::ImageBuilder;
use super::error::ImageError;
use super::storage::{Placement, Storage};

use crate::layout::image::paths::{CMP_DIR, CONFIG_DEFAULTS_SOURCE_DIR, PACKAGE_CONFIG_DIR, ROOT_DIR};
use crate::package::{DecodedPackage, PackageNode, StorageId};
use crate::store::package::PackageStore;
use crate::tree::Repo;

impl ImageBuilder {
    pub fn install(&mut self, repo: &Repo, package: &DecodedPackage) -> Result<StorageId, ImageError> {
        fn relocate(package_path: &Path) -> PathBuf {
            let Ok(rest) = package_path.strip_prefix(PACKAGE_CONFIG_DIR) else {
                return Path::new(CMP_DIR).join(package_path);
            };
            let defaults = Path::new(CMP_DIR).join(CONFIG_DEFAULTS_SOURCE_DIR);

            if rest.as_os_str().is_empty() {
                defaults
            } else {
                defaults.join(rest)
            }
        }

        fn rewrite_symlink(package_path: &Path, target: &Path) -> PathBuf {
            let config_root = [PACKAGE_CONFIG_DIR, CONFIG_DEFAULTS_SOURCE_DIR]
                .into_iter()
                .map(Path::new)
                .find(|root| package_path.starts_with(root));

            let (Some(config_root), Some(parent), false) = (config_root, package_path.parent(), target.is_absolute())
            else {
                return target.to_path_buf();
            };

            let mut resolved: Vec<&OsStr> = parent.iter().collect();

            for component in target.components() {
                match component {
                    Component::ParentDir => {
                        resolved.pop();
                    }
                    Component::Normal(name) => resolved.push(name),
                    Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
                }
            }

            let resolved: PathBuf = resolved.into_iter().collect();

            if resolved.starts_with(config_root) {
                return target.to_path_buf();
            }

            Path::new(ROOT_DIR).join(resolved)
        }

        fn relocate_node(package_node: &PackageNode) -> PackageNode {
            match package_node {
                PackageNode::Leaf(package_path, leaf) => match &leaf.content {
                    LeafContent::Symlink(target) => PackageNode::Leaf(
                        package_path.clone(),
                        Leaf {
                            stat: leaf.stat.clone(),
                            content: LeafContent::Symlink(
                                rewrite_symlink(package_path, Path::new(target))
                                    .into_os_string()
                                    .into_boxed_os_str(),
                            ),
                        },
                    ),
                    _ => package_node.clone(),
                },
                PackageNode::HardLink(package_path, original) => {
                    PackageNode::HardLink(package_path.clone(), relocate(original))
                }
                PackageNode::Directory(..) => package_node.clone(),
            }
        }

        let storage_id = StorageId::from(&package.meta);

        if PackageStore::read(self.builder.view()).contains(&storage_id) {
            return Err(ImageError::PackageExists);
        }

        let (hard_links, files): (Vec<_>, Vec<_>) = package
            .files
            .iter()
            .partition(|package_node| matches!(package_node, PackageNode::HardLink(..)));
        let (configs, rest): (Vec<_>, Vec<_>) = files
            .into_iter()
            .partition(|package_node| package_node.path().starts_with(PACKAGE_CONFIG_DIR));

        let mut storage = Storage::new(&mut self.builder);
        let mut placed = Vec::new();

        for package_node in rest.into_iter().chain(configs).chain(hard_links) {
            let place = relocate(package_node.path());

            let Some(Placement::Created(node) | Placement::Shared(node)) =
                storage.place(&place, &relocate_node(package_node))?
            else {
                continue;
            };

            placed.push((node, place));
        }

        storage.register(&storage_id, &placed)?;

        PackageStore::write(&mut self.builder).set_meta(repo, &storage_id, &package.meta)?;

        Ok(storage_id)
    }
}
