// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::error::{CError, Error, ErrorKind};
use crate::request::Output;
use crate::state::CommandState;
use crate::{FAILURE_STATUS, SUCCESS_STATUS};

/// # Safety
/// `err_out`, if non-null, must point to writable `CError` storage.
pub unsafe fn export_command<'request, CRequest, Request, State>(
    request: &'request CRequest, err_out: *mut CError,
    run: impl FnOnce(Request) -> Result<(), (State, ErrorKind, Option<String>)>,
) -> i32
where
    Request: TryFrom<&'request CRequest, Error = ErrorKind>,
    State: CommandState,
{
    let result = catch_unwind(AssertUnwindSafe(|| {
        let request = Request::try_from(request).map_err(|kind| Error::new(State::REQUEST, kind))?;
        run(request).map_err(|(state, kind, subject)| Error::new(state, kind).with_subject(subject))
    }));

    match result {
        Ok(Ok(())) => SUCCESS_STATUS,
        Ok(Err(error)) => unsafe { write_error(err_out, error) },
        Err(_) => unsafe { write_error(err_out, Error::new(State::REQUEST, ErrorKind::Unexpected)) },
    }
}

/// # Safety
/// `request`, if non-null, must point to a valid, writable `CRequest` whose output fields are empty, for the
/// duration of the call. `err_out`, if non-null, must point to writable `CError` storage.
pub unsafe fn export_command_with_output<'request, CRequest, Request, State, Value>(
    request: *mut CRequest, err_out: *mut CError,
    run: impl FnOnce(Request) -> Result<Value, (State, ErrorKind, Option<String>)>,
) -> i32
where
    CRequest: Output<'request, Value = Value> + 'request,
    Request: TryFrom<&'request CRequest, Error = ErrorKind>,
    State: CommandState,
{
    if !request.is_aligned() {
        return unsafe { write_error(err_out, Error::new(State::REQUEST, ErrorKind::InvalidEntry)) };
    }

    let Some(borrowed_request) = (unsafe { request.as_ref() }) else {
        return unsafe { write_error(err_out, Error::new(State::REQUEST, ErrorKind::InvalidEntry)) };
    };

    let result = catch_unwind(AssertUnwindSafe(|| {
        let converted_request = Request::try_from(borrowed_request).map_err(|kind| Error::new(State::REQUEST, kind))?;
        let value = run(converted_request)
            .map_err(|(state, kind, subject)| Error::new(state, kind).with_subject(subject))?;
        unsafe { (*request).write_output(value) };
        Ok(())
    }));

    match result {
        Ok(Ok(())) => SUCCESS_STATUS,
        Ok(Err(error)) => unsafe { write_error(err_out, error) },
        Err(_) => unsafe { write_error(err_out, Error::new(State::REQUEST, ErrorKind::Unexpected)) },
    }
}

unsafe fn write_error(err_out: *mut CError, error: Error) -> i32 {
    if !err_out.is_null() {
        unsafe { err_out.write(error.into()) };
    }

    FAILURE_STATUS
}
