// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;

use corosensei::{CoroutineResult, ScopedCoroutine, Yielder};

use up_abi_kit::ProgressEvent;
use up_abi_kit::error::{Error, ErrorKind};
use up_abi_kit::request::RequestBase;
use up_abi_kit::state::CommandState;

use layout::LOCK_PATH;

pub mod layout {
    up_const_kit::constants!("src/orchestrator/_constants.toml");
}

pub type Control = Yielder<(), ProgressEvent<'static>>;

pub trait Stage {
    type Output;

    fn execute(self) -> Result<Self::Output, StageError>;
}

pub trait Orchestrator: Sized {
    type State: CommandState;
    type Lock;
    type Request;
    type Output;

    fn new(lock: Self::Lock, request: Self::Request) -> Result<Self, ErrorKind>;

    fn run(self, control: &Control) -> Result<Self::Output, Error>;

    fn stage<Work: Stage>(control: &Control, state: Self::State, stage: Work) -> Result<Work::Output, Error> {
        let progress_event = ProgressEvent::new(state.as_u32(), None, 0, 1);
        control.suspend(progress_event);

        stage
            .execute()
            .map_err(|error| Error::new(state, error.kind).with_subject(error.subject))
    }

    fn stages<Work: Stage>(
        control: &Control, state: Self::State, stages: Vec<Work>,
    ) -> Result<Vec<Work::Output>, Error> {
        let total = stages.len() as u64;
        let mut outputs = Vec::with_capacity(stages.len());

        for (current, stage) in stages.into_iter().enumerate() {
            let progress_event = ProgressEvent::new(state.as_u32(), None, current as u64, total);
            control.suspend(progress_event);

            let output = stage
                .execute()
                .map_err(|error| Error::new(state, error.kind).with_subject(error.subject))?;
            outputs.push(output);
        }

        Ok(outputs)
    }

    fn start(base: &RequestBase<'_>, lock: Self::Lock, request: Self::Request) -> Result<Self::Output, Error> {
        let coroutine = ScopedCoroutine::new(|control: &Control, ()| {
            Self::new(lock, request)
                .map_err(|kind| Error::new(Self::State::REQUEST, kind))?
                .run(control)
        });

        coroutine.scope(|mut coroutine| {
            loop {
                let event = match coroutine.resume(()) {
                    CoroutineResult::Return(result) => return result,
                    CoroutineResult::Yield(event) => event,
                };

                if base.cancel_token.is_cancelled() {
                    return Err(Error {
                        state: event.stage,
                        ..Error::new(Self::State::REQUEST, ErrorKind::Cancelled)
                    });
                }

                base.report_progress(&event);
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageError {
    kind: ErrorKind,
    subject: Option<String>,
}

impl StageError {
    pub fn new(kind: impl Into<ErrorKind>, subject: impl ToString) -> Self {
        StageError {
            kind: kind.into(),
            subject: Some(subject.to_string()),
        }
    }
}

impl<Cause: Into<ErrorKind>> From<Cause> for StageError {
    fn from(cause: Cause) -> Self {
        StageError {
            kind: cause.into(),
            subject: None,
        }
    }
}

pub struct Lock {
    _file: File,
}

impl Lock {
    pub fn acquire() -> Result<Self, ErrorKind> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(LOCK_PATH)?;

        file.try_lock()?;

        Ok(Lock { _file: file })
    }
}
