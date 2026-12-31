// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::collections::BTreeSet;
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::fs::File;
use std::io::Read;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use composefs::erofs::reader::erofs_to_filesystem;
use composefs::fsverity::{FsVerityHashValue, Sha256HashValue};
use composefs::generic_tree::LeafContent::{BlockDevice, CharacterDevice, Fifo, Regular, Socket, Symlink};
use composefs::generic_tree::Stat;
use composefs::repository::Repository;
use composefs::tree::RegularFile::{External, ExternalNoVerity, Inline, Sparse};
use composefs::tree::{Directory, FileSystem, Inode, Leaf};

use serde::de::Error as DeserializeError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use up_abi_kit::FileDiffKind;
use up_abi_kit::error::ErrorKind;

use self::layout::ROOT_MODE;

pub mod layout {
    up_const_kit::constants!("src/tree/_constants.toml");
}

pub type ObjectID = Sha256HashValue;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Digest(ObjectID);

impl Digest {
    pub fn from_hex(hex: &str) -> Result<Self, ErrorKind> {
        ObjectID::from_hex(hex).map(Self).map_err(|_| ErrorKind::InvalidPath)
    }

    pub fn to_hex(&self) -> String {
        self.0.to_hex()
    }

    pub fn object_id(&self) -> &ObjectID {
        &self.0
    }
}

impl From<ObjectID> for Digest {
    fn from(object_id: ObjectID) -> Self {
        Self(object_id)
    }
}

impl Display for Digest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.to_hex())
    }
}

impl Serialize for Digest {
    fn serialize<Output: Serializer>(&self, serializer: Output) -> Result<Output::Ok, Output::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<Input: Deserializer<'de>>(deserializer: Input) -> Result<Self, Input::Error> {
        let hex = String::deserialize(deserializer)?;

        Digest::from_hex(&hex).map_err(|_| DeserializeError::custom("invalid composefs digest"))
    }
}

#[derive(Clone)]
pub struct Tree {
    filesystem: FileSystem<ObjectID>,
}

impl Tree {
    pub fn open(repository: &Repository<ObjectID>, digest: &Digest) -> Result<Self, ErrorKind> {
        let (image, _enable_verity) = repository.open_image(&digest.to_hex())?;

        let mut data = Vec::new();
        File::from(image).read_to_end(&mut data)?;

        Ok(Self {
            filesystem: erofs_to_filesystem(&data)?,
        })
    }

    pub fn contains(&self, path: impl AsRef<Path>) -> bool {
        self.dir(&path).is_ok() || self.leaf(&path).is_ok()
    }

    pub fn leaf(&self, path: impl AsRef<Path>) -> Result<&Leaf<ObjectID>, ErrorKind> {
        let (parent, filename) = self.filesystem.root.split(path.as_ref().as_os_str())?;

        Ok(self.filesystem.leaf(parent.leaf_id(filename)?))
    }

    pub fn dir(&self, path: impl AsRef<Path>) -> Result<&Directory<ObjectID>, ErrorKind> {
        Ok(self.filesystem.root.get_directory(path.as_ref().as_os_str())?)
    }

    pub fn edit(self) -> TreeBuilder {
        TreeBuilder::from(self)
    }

    pub fn walk(&self, path: impl AsRef<Path>) -> Result<Vec<(PathBuf, &Inode<ObjectID>)>, ErrorKind> {
        let parent = path.as_ref();
        let entries = self.dir(parent)?.sorted_entries();
        let mut nodes = Vec::with_capacity(entries.size_hint().0);

        for (name, inode) in entries {
            let mut path = PathBuf::with_capacity(parent.as_os_str().len() + 1 + name.len());
            path.push(parent);
            path.push(name);

            let children = match inode {
                Inode::Directory(_) => self.walk(&path)?,
                Inode::Leaf(..) => Vec::new(),
            };

            nodes.push((path, inode));
            nodes.extend(children);
        }

        Ok(nodes)
    }

    pub fn diff(&self, target: &Tree) -> Result<Vec<(PathBuf, FileDiffKind)>, ErrorKind> {
        let nodes = self.walk("")?.into_iter().chain(target.walk("")?);
        let paths: BTreeSet<PathBuf> = nodes.map(|(path, _)| path).collect();

        let mut changes = Vec::new();

        for path in paths {
            match (self.leaf(&path), target.leaf(&path)) {
                (Ok(from), Ok(to)) if Self::is_same(from, to) => {}
                (Ok(_), Ok(_)) => changes.push((path, FileDiffKind::Modified)),
                (Ok(_), Err(_)) => changes.push((path, FileDiffKind::Removed)),
                (Err(_), Ok(_)) => changes.push((path, FileDiffKind::Added)),
                (Err(_), Err(_)) => {}
            }
        }

        Ok(changes)
    }

    fn is_same(from: &Leaf<ObjectID>, to: &Leaf<ObjectID>) -> bool {
        let is_same_content = match (&from.content, &to.content) {
            (Regular(Inline(from)), Regular(Inline(to))) => from == to,
            (
                Regular(External(from, _) | ExternalNoVerity(from, _)),
                Regular(External(to, _) | ExternalNoVerity(to, _)),
            ) => from == to,
            (Symlink(from), Symlink(to)) => from == to,
            (Regular(Sparse(from)), Regular(Sparse(to)))
            | (BlockDevice(from), BlockDevice(to))
            | (CharacterDevice(from), CharacterDevice(to)) => from == to,
            (Fifo, Fifo) | (Socket, Socket) => true,
            _ => false,
        };

        is_same_content
            && from.stat.st_mode == to.stat.st_mode
            && from.stat.st_uid == to.stat.st_uid
            && from.stat.st_gid == to.stat.st_gid
            && from.stat.xattrs == to.stat.xattrs
    }
}

impl From<FileSystem<ObjectID>> for Tree {
    fn from(mut filesystem: FileSystem<ObjectID>) -> Self {
        filesystem.compact();

        Self { filesystem }
    }
}

pub struct TreeBuilder {
    tree: Tree,
}

impl TreeBuilder {
    pub fn new() -> Self {
        let tree = Tree {
            filesystem: FileSystem::new(Stat {
                st_mode: ROOT_MODE,
                ..Stat::uninitialized()
            }),
        };

        Self { tree }
    }

    pub fn insert(&mut self, leaf: Leaf<ObjectID>, paths: &[impl AsRef<Path>]) -> Result<(), ErrorKind> {
        let filesystem = &mut self.tree.filesystem;
        let leaf_id = filesystem.push_leaf(leaf.stat, leaf.content);

        for path in paths {
            let (parent, filename) = filesystem.root.split_mut(path.as_ref().as_os_str())?;

            if parent.lookup(filename).is_some() {
                return Err(ErrorKind::AlreadyExists);
            }

            parent.insert(filename, Inode::leaf(leaf_id));
        }

        Ok(())
    }

    pub fn insert_dir(&mut self, stat: Stat, path: impl AsRef<Path>) -> Result<(), ErrorKind> {
        let (parent, filename) = self.tree.filesystem.root.split_mut(path.as_ref().as_os_str())?;

        if parent.lookup(filename).is_some() {
            return Err(ErrorKind::AlreadyExists);
        }

        parent.insert(filename, Inode::Directory(Box::new(Directory::new(stat))));

        Ok(())
    }

    pub fn replace(&mut self, leaf: Leaf<ObjectID>, paths: &[impl AsRef<Path>]) -> Result<(), ErrorKind> {
        let filesystem = &mut self.tree.filesystem;
        let leaf_id = filesystem.push_leaf(leaf.stat, leaf.content);

        for path in paths {
            let (parent, filename) = filesystem.root.split_mut(path.as_ref().as_os_str())?;

            if let Some(Inode::Directory(_)) = parent.lookup(filename) {
                return Err(ErrorKind::InvalidEntry);
            }

            parent.insert(filename, Inode::leaf(leaf_id));
        }

        Ok(())
    }

    pub fn replace_dir(&mut self, stat: Stat, path: impl AsRef<Path>) -> Result<(), ErrorKind> {
        self.tree
            .filesystem
            .root
            .get_directory_mut(path.as_ref().as_os_str())?
            .stat = stat;

        Ok(())
    }

    pub fn remove(&mut self, path: impl AsRef<Path>) -> Result<(), ErrorKind> {
        let (parent, filename) = self.tree.filesystem.root.split_mut(path.as_ref().as_os_str())?;
        parent.remove(filename);

        Ok(())
    }

    pub fn commit(mut self, repository: &Repository<ObjectID>) -> Result<Digest, ErrorKind> {
        self.tree.filesystem.compact();

        Ok(self.tree.filesystem.commit_image(repository, None)?.into())
    }
}

impl Deref for TreeBuilder {
    type Target = Tree;

    fn deref(&self) -> &Tree {
        &self.tree
    }
}

impl Default for TreeBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Tree> for TreeBuilder {
    fn from(tree: Tree) -> Self {
        Self { tree }
    }
}
