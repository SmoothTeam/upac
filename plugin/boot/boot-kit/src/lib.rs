// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use upac_kit::booter::{BootError, BootResourceKind};
use upac_kit::error::ErrorKind;
use upac_kit::request::{BootPluginEntryRequest, BootPluginInstallRequest, CBootPluginDescriptorRequest, Output};
use upac_kit::{BOOT_ABI_VERSION, PLUGIN_SUCCESS_STATUS};

pub trait BootBackend: Sized {
    const KIND: BootResourceKind;

    fn new() -> Result<Self, BootError>;
    fn install(&mut self, request: &BootPluginInstallRequest) -> Result<(), BootError>;
    fn set_one_shot(&mut self, request: &BootPluginEntryRequest) -> Result<(), BootError>;
    fn set_default(&mut self, request: &BootPluginEntryRequest) -> Result<(), BootError>;
}

/// # Safety
/// `request`, if non-null, must point to a valid, writable `CBootPluginDescriptorRequest` whose output fields are
/// empty, for the duration of the call.
pub unsafe fn export_boot_descriptor<Backend: BootBackend>(request: *mut CBootPluginDescriptorRequest) -> i32 {
    let Some(descriptor_request) = (unsafe { request.as_mut() }) else {
        return BootError::InvalidRequest.into();
    };

    if unsafe { descriptor_request.validate() }.is_err() {
        return BootError::InvalidRequest.into();
    }

    descriptor_request.write_output((BOOT_ABI_VERSION, Backend::KIND));

    PLUGIN_SUCCESS_STATUS
}

/// # Safety
/// `request`, if non-null, must point to a valid, initialized `CRequest` for the duration of the call.
pub unsafe fn export_boot_command<Backend, CRequest, Request>(
    request: *const CRequest, command: impl FnOnce(&mut Backend, &Request) -> Result<(), BootError>,
) -> i32
where
    Backend: BootBackend,
    Request: for<'request> TryFrom<&'request CRequest, Error = ErrorKind>,
{
    let Some(borrowed_request) = (unsafe { request.as_ref() }) else {
        return BootError::InvalidRequest.into();
    };

    let result = Request::try_from(borrowed_request)
        .map_err(BootError::from)
        .and_then(|converted_request| command(&mut Backend::new()?, &converted_request));

    match result {
        Ok(()) => PLUGIN_SUCCESS_STATUS,
        Err(error) => error.into(),
    }
}
