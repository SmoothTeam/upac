// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::ffi::c_void;
use std::fs::File;
use std::path::Path;

use zerocopy::IntoBytes;

use upac_kit::decoder::{DecodeError, DecoderSymbols, ObjectFile};
use upac_kit::error::ErrorKind;
use upac_kit::package::{DecodedPackage, PackageChecksum, PackageMeta, PackageNode};
use upac_kit::request::{CDecodeRequest, DecodeRequest, Output};
use upac_kit::tree::Repo;
use upac_kit::{CancelToken, DECODER_ABI_VERSION, PLUGIN_SUCCESS_STATUS};

pub(crate) struct Decoder(DecoderSymbols);

impl Decoder {
    pub(crate) fn new(symbols: DecoderSymbols) -> Result<Self, ErrorKind> {
        if unsafe { (symbols.abi_version)() } != DECODER_ABI_VERSION {
            return Err(ErrorKind::AbiMismatch);
        }

        Ok(Self(symbols))
    }

    pub(crate) fn decode(
        &self, package_path: &Path, repo: &Repo, cancel: &CancelToken,
    ) -> Result<DecodedPackage, ErrorKind> {
        fn report_status(result: Result<(), DecodeError>) -> i32 {
            match result {
                Ok(()) => PLUGIN_SUCCESS_STATUS,
                Err(error) => error.into(),
            }
        }

        unsafe extern "C" fn create_file(store_ctx: *mut c_void, fd_out: *mut i32) -> i32 {
            fn create(store_ctx: *mut c_void, fd_out: *mut i32) -> Result<(), DecodeError> {
                let repo = unsafe { store_ctx.cast::<Repo>().as_ref() }.ok_or(DecodeError::InvalidRequest)?;
                let fd_out = unsafe { fd_out.as_mut() }.ok_or(DecodeError::InvalidRequest)?;

                let file = repo.repository().create_object_tmpfile().map_err(|_| DecodeError::Io)?;
                *fd_out = i32::from(ObjectFile::from(File::from(file)));

                Ok(())
            }

            report_status(create(store_ctx, fd_out))
        }

        unsafe extern "C" fn finish_file(
            store_ctx: *mut c_void, fd: i32, size: u64, object_id_out: *mut [u8; 32],
        ) -> i32 {
            fn finish(
                store_ctx: *mut c_void, fd: i32, size: u64, object_id_out: *mut [u8; 32],
            ) -> Result<(), DecodeError> {
                let file = unsafe { ObjectFile::from_raw(fd) }
                    .map_err(|_| DecodeError::InvalidRequest)?
                    .into_file();

                let repo = unsafe { store_ctx.cast::<Repo>().as_ref() }.ok_or(DecodeError::InvalidRequest)?;
                let object_id_out = unsafe { object_id_out.as_mut() }.ok_or(DecodeError::InvalidRequest)?;

                let (object_id, _method) = repo
                    .repository()
                    .finalize_object_tmpfile(file, size)
                    .map_err(|_| DecodeError::Io)?;
                *object_id_out = <[u8; 32]>::try_from(object_id.as_bytes()).map_err(|_| DecodeError::Io)?;

                Ok(())
            }

            report_status(finish(store_ctx, fd, size, object_id_out))
        }

        let checksum = PackageChecksum::compute(package_path, cancel)?;

        let mut request: CDecodeRequest = DecodeRequest {
            package_path: package_path.to_str().ok_or(ErrorKind::InvalidPath)?,
            checksum,
            create_file,
            finish_file,
            store_ctx: (repo as *const Repo).cast_mut().cast::<c_void>(),
            cancel_token: cancel,
            meta: PackageMeta::default(),
            dumpfile: String::new(),
        }
        .into();

        let status = unsafe { (self.0.decode)(&mut request) };

        let output = if status == PLUGIN_SUCCESS_STATUS {
            request.read_output()
        } else {
            Err(DecodeError::try_from(status).map_or(ErrorKind::Unexpected, ErrorKind::from))
        };

        unsafe { request.free() };

        let (meta, dumpfile) = output?;

        let files = dumpfile
            .lines()
            .map(PackageNode::parse)
            .collect::<Result<Vec<_>, _>>()?;

        repo.verify_objects(&files)?;

        Ok(DecodedPackage { meta, files })
    }
}
