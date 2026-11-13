// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{Read, copy};
use std::os::raw::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path};

use composefs::MAX_INLINE_CONTENT;
use composefs::generic_tree::{LeafContent, Stat};
use composefs::tree::{Leaf, RegularFile};

use nix::sys::stat::Mode;

use tar::{Entry, EntryType};

use zerocopy::FromBytes;

use upac_composefs::tree::entry::TreeEntry;

use upac_types::decoder::{DecodeError, ObjectFile, PackageTrigger};
use upac_types::package::{OWNER_SEPARATOR, OWNER_XATTR, ObjectID};
use upac_types::request::{CDecodeRequest, CreateFileFn, DecodeRequest, FinishFileFn, Output};
use upac_types::{PLUGIN_SUCCESS_STATUS, PackageDependency, PackageMeta};

use self::layout::owners::ROOT as ROOT_OWNER;
use self::layout::tar::XATTR_PREFIX;

mod layout {
    include!(concat!(env!("OUT_DIR"), "/layout.rs"));
}

/// # Safety
/// `request`, if non-null, must point to a valid, writable `CDecodeRequest` whose output fields are empty, for
/// the duration of the call.
#[allow(clippy::type_complexity)]
pub unsafe fn decode_package(
    request: *mut CDecodeRequest,
    decode: impl FnOnce(
        &DecodeRequest<'_>,
        &ObjectStore,
    ) -> Result<(PackageMeta, String, Vec<PackageDependency>, Vec<PackageTrigger>), DecodeError>,
) -> i32 {
    let Some(borrowed_request) = (unsafe { request.as_ref() }) else {
        return DecodeError::InvalidRequest.into();
    };

    let decoded = DecodeRequest::try_from(borrowed_request)
        .map_err(DecodeError::from)
        .and_then(|decode_request| {
            decode_request
                .checksum
                .verify(Path::new(decode_request.package_path), decode_request.cancel_token)?;

            let objects = ObjectStore::new(
                decode_request.create_file,
                decode_request.finish_file,
                decode_request.store_ctx,
            );

            decode(&decode_request, &objects)
        });

    match decoded {
        Ok(output) => {
            unsafe { (*request).write_output(output) };

            PLUGIN_SUCCESS_STATUS
        }
        Err(error) => error.into(),
    }
}

pub struct ObjectStore {
    create_file: CreateFileFn,
    finish_file: FinishFileFn,
    store_ctx: *mut c_void,
}

impl ObjectStore {
    pub fn new(create_file: CreateFileFn, finish_file: FinishFileFn, store_ctx: *mut c_void) -> Self {
        Self {
            create_file,
            finish_file,
            store_ctx,
        }
    }

    pub fn store<Reader: Read>(&self, reader: &mut Reader, size: u64) -> Result<RegularFile<ObjectID>, DecodeError> {
        if size <= MAX_INLINE_CONTENT as u64 {
            let mut content = Vec::new();
            reader.read_to_end(&mut content)?;

            return Ok(RegularFile::Inline(content.into()));
        }

        let mut fd = 0;
        let status = unsafe { (self.create_file)(self.store_ctx, &mut fd) };
        if status != PLUGIN_SUCCESS_STATUS {
            return Err(DecodeError::try_from(status).unwrap_or(DecodeError::Io));
        }

        let mut file = unsafe { ObjectFile::from_raw(fd) }.map_err(|_| DecodeError::Io)?;

        if copy(reader, &mut file)? != size {
            return Err(DecodeError::MalformedMetadata);
        }

        let mut object_id = [0u8; 32];
        let status = unsafe { (self.finish_file)(self.store_ctx, i32::from(file), size, &mut object_id) };
        if status != PLUGIN_SUCCESS_STATUS {
            return Err(DecodeError::try_from(status).unwrap_or(DecodeError::Io));
        }

        let object_id = ObjectID::read_from_bytes(&object_id).map_err(|_| DecodeError::Io)?;

        Ok(RegularFile::External(object_id, size))
    }

    pub fn write_entry<Reader: Read>(
        &self, dumpfile: &mut String, entry: &mut Entry<'_, Reader>,
    ) -> Result<(), DecodeError> {
        self.write(dumpfile, entry, None)
    }

    pub fn write_entry_with<Reader: Read>(
        &self, dumpfile: &mut String, entry: &mut Entry<'_, Reader>, content: &[u8],
    ) -> Result<(), DecodeError> {
        self.write(dumpfile, entry, Some(content))
    }

    fn write<Reader: Read>(
        &self, dumpfile: &mut String, entry: &mut Entry<'_, Reader>, content: Option<&[u8]>,
    ) -> Result<(), DecodeError> {
        fn read_stat<Reader: Read>(entry: &mut Entry<'_, Reader>) -> Result<Stat, DecodeError> {
            let header = entry.header();

            let st_mode = Mode::from_bits_truncate(header.mode()?).bits();
            let st_uid = u32::try_from(header.uid()?).map_err(|_| DecodeError::MalformedMetadata)?;
            let st_gid = u32::try_from(header.gid()?).map_err(|_| DecodeError::MalformedMetadata)?;
            let st_mtim_sec = i64::try_from(header.mtime()?).map_err(|_| DecodeError::MalformedMetadata)?;

            let user = header
                .username()
                .map_err(|_| DecodeError::InvalidUtf8)?
                .map(str::to_owned);
            let group = header
                .groupname()
                .map_err(|_| DecodeError::InvalidUtf8)?
                .map(str::to_owned);

            let mut xattrs = BTreeMap::new();

            if let (Some(user), Some(group)) = (user, group)
                && !user.is_empty()
                && !group.is_empty()
                && !(user == ROOT_OWNER && group == ROOT_OWNER)
            {
                xattrs.insert(
                    Box::from(OsStr::new(OWNER_XATTR)),
                    Box::from(format!("{user}{OWNER_SEPARATOR}{group}").as_bytes()),
                );
            }

            if let Some(extensions) = entry.pax_extensions()? {
                for extension in extensions {
                    let extension = extension?;

                    if let Some(name) = extension.key_bytes().strip_prefix(XATTR_PREFIX.as_bytes()) {
                        xattrs.insert(Box::from(OsStr::from_bytes(name)), Box::from(extension.value_bytes()));
                    }
                }
            }

            Ok(Stat {
                st_mode,
                st_uid,
                st_gid,
                st_mtim_sec,
                st_mtim_nsec: 0,
                xattrs,
            })
        }

        let path = entry.path()?.into_owned();
        if path
            .components()
            .all(|component| matches!(component, Component::CurDir | Component::RootDir))
        {
            return Ok(());
        }

        let entry_type = entry.header().entry_type();
        let stat = read_stat(entry)?;

        let content = match entry_type {
            EntryType::Directory => {
                return TreeEntry::Directory(path, stat)
                    .write(dumpfile)
                    .map_err(|_| DecodeError::MalformedMetadata);
            }
            EntryType::Link => {
                let original = entry.link_name()?.ok_or(DecodeError::MalformedMetadata)?;

                return TreeEntry::HardLink(path, original.into_owned())
                    .write(dumpfile)
                    .map_err(|_| DecodeError::MalformedMetadata);
            }
            EntryType::Regular | EntryType::Continuous => LeafContent::Regular(match content {
                Some(mut content) => {
                    let size = content.len() as u64;

                    self.store(&mut content, size)?
                }
                None => {
                    let size = entry.size();

                    self.store(entry, size)?
                }
            }),
            EntryType::Symlink => LeafContent::Symlink(
                entry
                    .link_name()?
                    .ok_or(DecodeError::MalformedMetadata)?
                    .as_os_str()
                    .into(),
            ),
            _ => return Ok(()),
        };

        TreeEntry::Leaf(path, Leaf { stat, content })
            .write(dumpfile)
            .map_err(|_| DecodeError::MalformedMetadata)
    }
}
