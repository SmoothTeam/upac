// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::fmt::Write;

use clap::builder::styling::Styles;
use clap::error::{ContextKind, ContextValue, Error, ErrorKind};

use crate::{Loader, Localize};

impl Localize for &Error {
    type Output = String;

    fn localize(self, loader: &Loader) -> String {
        let context = |kind| self.get(kind).map(ContextValue::to_string).unwrap_or_default();

        let message = match self.kind() {
            ErrorKind::MissingRequiredArgument => loader.message(
                "clap-error-missing-argument",
                &[("arguments", context(ContextKind::InvalidArg).as_str())],
            ),
            ErrorKind::InvalidValue | ErrorKind::ValueValidation => loader.message(
                "clap-error-invalid-value",
                &[
                    ("value", context(ContextKind::InvalidValue).as_str()),
                    ("argument", context(ContextKind::InvalidArg).as_str()),
                ],
            ),
            ErrorKind::UnknownArgument => loader.message(
                "clap-error-unknown-argument",
                &[("argument", context(ContextKind::InvalidArg).as_str())],
            ),
            ErrorKind::InvalidSubcommand => loader.message(
                "clap-error-unknown-subcommand",
                &[("subcommand", context(ContextKind::InvalidSubcommand).as_str())],
            ),
            ErrorKind::MissingSubcommand => loader.message(
                "clap-error-missing-subcommand",
                &[("command", context(ContextKind::InvalidSubcommand).as_str())],
            ),
            ErrorKind::ArgumentConflict => loader.message(
                "clap-error-conflict",
                &[
                    ("argument", context(ContextKind::InvalidArg).as_str()),
                    ("prior", context(ContextKind::PriorArg).as_str()),
                ],
            ),
            _ => return self.to_string(),
        };

        let styles = Styles::default();
        let error = styles.get_error();
        let usage = styles.get_usage();

        let mut output = format!("{error}{}:{error:#} {message}", loader.message("clap-error", &[]));

        if let Some(ContextValue::StyledStr(text)) = self.get(ContextKind::Usage) {
            let text = text.to_string();
            let text = text.trim_start();
            let text = text.strip_prefix("Usage:").unwrap_or(text).trim_start();

            let _ = write!(
                output,
                "\n\n{usage}{}:{usage:#} {text}",
                loader.message("clap-usage", &[])
            );
        }

        let _ = writeln!(
            output,
            "\n\n{}",
            loader.message("clap-error-try-help", &[("help", "--help")])
        );

        output
    }
}
