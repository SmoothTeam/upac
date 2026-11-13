// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use composefs::tree::Inode;

use super::error::ImageError;

use crate::layout::image::base::DIRS as BASE_DIRS;
use crate::layout::image::paths::CMP_DIR;
use crate::package::{PackageNode, StorageId};
use crate::store::error::DatabaseError;
use crate::store::package::PackageStore;
use crate::store::{PackageNodeId, PackageNodeKind};
use crate::tree::builder::TreeBuilder;
use crate::tree::error::RepoError;

pub enum Placement {
    Created(PackageNodeId),
    Shared(PackageNodeId),
}

pub struct Storage<'image> {
    builder: &'image mut TreeBuilder,
}

impl<'image> Storage<'image> {
    pub fn new(builder: &'image mut TreeBuilder) -> Self {
        Self { builder }
    }

    pub fn place(&mut self, place: &Path, node: &PackageNode) -> Result<Option<Placement>, ImageError> {
        let view = self.builder.view();

        let node_id = match node {
            PackageNode::Directory(_, stat) => {
                let node_id = PackageNodeId::from_directory(stat, place);

                if BASE_DIRS.iter().any(|base_dir| Path::new(base_dir) == place) {
                    return Ok(Some(Placement::Shared(node_id)));
                }

                node_id
            }
            PackageNode::Leaf(_, leaf) => match PackageNodeId::from_leaf(&leaf.content, &leaf.stat, place) {
                Ok(node_id) => node_id,
                Err(DatabaseError::UnsupportedNode) => return Ok(None),
                Err(error) => return Err(error.into()),
            },
            PackageNode::HardLink(_, original) => {
                PackageNodeId::from_leaf(&view.get(original)?, view.get_metadata(original)?, place)?
            }
        };

        match PackageNodeId::from_place(view, place)? {
            Some(existing) if existing == node_id => return Ok(Some(Placement::Shared(node_id))),
            Some(existing) if existing.kind() == PackageNodeKind::Dir && node_id.kind() == PackageNodeKind::Dir => {
                return Err(ImageError::DirectoryConflict);
            }
            Some(_) => return Err(ImageError::PathConflict),
            None => {}
        }

        let inserted = match node {
            PackageNode::Directory(_, stat) => self.builder.insert_dir(place, stat.clone()),
            PackageNode::Leaf(_, leaf) => self.builder.insert(place, leaf.content.clone(), leaf.stat.clone()),
            PackageNode::HardLink(_, original) => self.builder.insert_hard_link(place, original),
        };

        match inserted {
            Ok(()) => Ok(Some(Placement::Created(node_id))),
            Err(RepoError::NotFound) => Err(ImageError::MissingParent),
            Err(error) => Err(error.into()),
        }
    }

    pub fn register(&mut self, owner: &StorageId, nodes: &[(PackageNodeId, PathBuf)]) -> Result<(), ImageError> {
        let mut store = PackageStore::write(&mut *self.builder);
        store.create(owner)?;

        for (node, place) in nodes {
            store.insert(owner, node, place)?;
        }

        Ok(())
    }

    pub fn release(&mut self, owner: &StorageId) -> Result<(), ImageError> {
        let view = self.builder.view();
        let store = PackageStore::read(view);

        let mut shared = HashSet::new();

        for other in store.storages()? {
            if other != *owner {
                shared.extend(store.nodes(&other)?);
            }
        }

        let mut directories: Vec<PathBuf> = Vec::new();
        let mut leaves = HashSet::new();

        for node in store.nodes(owner)? {
            if shared.contains(&node) {
                continue;
            }

            match node.kind() {
                PackageNodeKind::Dir => directories.push(store.node_directory(owner, &node)?),
                PackageNodeKind::File | PackageNodeKind::Symlink => {
                    leaves.insert(store.node_leaf(owner, &node)?);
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

        PackageStore::write(&mut *self.builder).remove(owner)?;

        Ok(())
    }
}
