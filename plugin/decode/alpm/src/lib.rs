// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::path::Path;

use upac_decoder_kit::decode_package;

use upac_kit::decoder::DecodeMeta;
use upac_kit::request::CDecodeRequest;
use upac_kit::{DECODER_ABI_VERSION, DecodedPackageMeta};

use self::archive::AlpmArchive;
use self::pkginfo::PkgInfo;

mod archive;
mod layout {
    include!(concat!(env!("OUT_DIR"), "/layout.rs"));
}
pub mod pkginfo;
pub mod triggers;

#[unsafe(no_mangle)]
pub extern "C" fn decode_abi_version() -> u32 {
    DECODER_ABI_VERSION
}

/// # Safety
/// `request`, if non-null, must point to a valid, writable `CDecodeRequest` whose output fields are empty, for
/// the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn decode(request: *mut CDecodeRequest) -> i32 {
    unsafe {
        decode_package(request, |decode_request, objects| {
            let package_path = Path::new(decode_request.package_path);
            let archive = AlpmArchive::read(package_path, objects, decode_request.cancel_token)?;

            let DecodedPackageMeta { meta, dependencies } =
                PkgInfo(&archive.pkginfo).decode(decode_request.checksum)?;
            let triggers = triggers::scan(archive.install.as_deref().unwrap_or_default());

            Ok((meta, archive.dumpfile, dependencies, triggers))
        })
    }
}
