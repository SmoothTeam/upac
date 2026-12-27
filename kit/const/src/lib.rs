// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::env::var;
use std::error::Error;
use std::fs::read_to_string;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;

use quote::{ToTokens, quote};

use syn::parse::{Parse, ParseStream};
use syn::{Error as SynError, LitStr, Result as SynResult, parse_macro_input};

use toml::Table;

use self::constant::Constant;

mod constant;
mod types;

#[proc_macro]
pub fn constants(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as Constants).into_token_stream().into()
}

struct Constants {
    path: String,
    constants: TokenStream2,
}

impl Parse for Constants {
    fn parse(input: ParseStream) -> SynResult<Self> {
        let file: LitStr = input.parse()?;

        let read = || -> Result<Self, Box<dyn Error>> {
            let path = format!("{}/{}", var("CARGO_MANIFEST_DIR")?, file.value());
            let table: Table = read_to_string(&path)?.parse()?;

            let mut constants = TokenStream2::new();

            for (key, value) in &table {
                let constant = Constant::parse(value)
                    .and_then(|constant| constant.expand(key))
                    .map_err(|error| format!("`{key}`: {error}"))?;

                constants.extend(constant);
            }

            Ok(Self { path, constants })
        };

        read().map_err(|error| SynError::new(file.span(), format!("{}: {error}", file.value())))
    }
}

impl ToTokens for Constants {
    fn to_tokens(&self, tokens: &mut TokenStream2) {
        let Self { path, constants } = self;

        tokens.extend(quote! {
            const _: &[u8] = ::core::include_bytes!(#path);

            #constants
        });
    }
}
