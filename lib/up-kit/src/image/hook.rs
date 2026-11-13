// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use composefs::erofs::format::{XATTR_OVERLAY_OPAQUE_ROOT, XATTR_OVERLAY_PREFIX};
use composefs::generic_tree::{LeafContent, Stat};
use composefs::tree::Leaf;

use super::ImageBuilder;
use super::error::ImageError;
use super::storage::{Placement, Storage};

use crate::package::{PackageNode, StorageId};
use crate::store::package::PackageStore;

impl ImageBuilder {
    pub fn apply_hook(&mut self, hook: &StorageId, files: &[PackageNode]) -> Result<(), ImageError> {
        fn strip_overlay_xattrs(stat: &Stat) -> Result<Stat, ImageError> {
            if stat.xattrs.contains_key(OsStr::from_bytes(XATTR_OVERLAY_OPAQUE_ROOT)) {
                return Err(ImageError::HookConflict);
            }

            let mut stat = stat.clone();
            stat.xattrs
                .retain(|name, _| !name.as_bytes().starts_with(XATTR_OVERLAY_PREFIX));

            Ok(stat)
        }

        fn clean_node(package_node: &PackageNode) -> Result<PackageNode, ImageError> {
            match package_node {
                PackageNode::Directory(path, stat) => {
                    Ok(PackageNode::Directory(path.clone(), strip_overlay_xattrs(stat)?))
                }
                PackageNode::Leaf(_, leaf) if matches!(leaf.content, LeafContent::CharacterDevice(0)) => {
                    Err(ImageError::HookConflict)
                }
                PackageNode::Leaf(path, leaf) => Ok(PackageNode::Leaf(
                    path.clone(),
                    Leaf {
                        stat: strip_overlay_xattrs(&leaf.stat)?,
                        content: leaf.content.clone(),
                    },
                )),
                PackageNode::HardLink(..) => Ok(package_node.clone()),
            }
        }

        let is_applied = PackageStore::read(self.builder.view()).contains(hook);
        let mut storage = Storage::new(&mut self.builder);

        if is_applied {
            storage.release(hook)?;
        }

        let (hard_links, nodes): (Vec<_>, Vec<_>) = files
            .iter()
            .partition(|package_node| matches!(package_node, PackageNode::HardLink(..)));

        let mut owned = Vec::new();

        for package_node in nodes.into_iter().chain(hard_links) {
            let package_node = clean_node(package_node)?;
            let place = package_node.path().to_path_buf();

            match storage.place(&place, &package_node) {
                Ok(Some(Placement::Created(node))) => owned.push((node, place)),
                Ok(Some(Placement::Shared(_)) | None) => {}
                Err(ImageError::PathConflict | ImageError::DirectoryConflict) => return Err(ImageError::HookConflict),
                Err(error) => return Err(error),
            }
        }

        storage.register(hook, &owned)
    }
}
