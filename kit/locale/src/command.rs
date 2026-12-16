// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use clap::builder::styling::Styles;
use clap::{ArgAction, Command};

use crate::{Loader, Localize};

impl Localize for Command {
    type Output = Command;

    fn localize(mut self, loader: &Loader) -> Command {
        self.build();

        let usage = Styles::default().get_usage().to_owned();
        let template = format!(
            "{{before-help}}{{about-with-newline}}\n{usage}{}:{usage:#} {{usage}}\n\n{{all-args}}{{after-help}}",
            loader.message("clap-usage", &[])
        );

        self.help_template(template)
            .subcommand_help_heading(loader.message("clap-commands", &[]))
            .mut_args(|arg| {
                let arg = match arg.get_action() {
                    ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong => {
                        arg.help(loader.message("clap-help", &[]))
                    }
                    ArgAction::Version => arg.help(loader.message("clap-version", &[])),
                    _ => arg,
                };

                match (arg.get_help_heading(), arg.is_positional()) {
                    (Some(_), _) => arg,
                    (None, true) => arg.help_heading(loader.message("clap-arguments", &[])),
                    (None, false) => arg.help_heading(loader.message("clap-options", &[])),
                }
            })
            .mut_subcommands(|subcommand| match subcommand.get_name() {
                "help" => subcommand.about(loader.message("clap-help-subcommand", &[])),
                _ => subcommand.localize(loader),
            })
    }
}
