// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::env::var;
use std::fs::read_to_string;
use std::path::Path;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;

use quote::quote;

use syn::{Error, Ident, LitStr, Result as SynResult, parse_macro_input, parse_str};

use toml::{Table, Value};

use self::constant::Constant;
use self::types::Key;

mod constant;
mod types;

/// Expands to the constants described by a TOML file, whose path is relative to the crate's `Cargo.toml`.
#[proc_macro]
pub fn constants(input: TokenStream) -> TokenStream {
    fn expand(file: &LitStr) -> SynResult<TokenStream2> {
        let fail = |message: String| Error::new(file.span(), format!("{}: {message}", file.value()));

        let manifest_dir = var("CARGO_MANIFEST_DIR").map_err(|error| fail(error.to_string()))?;
        let path = Path::new(&manifest_dir).join(file.value());
        let tracked_path = path.to_str().ok_or_else(|| fail("path is not UTF-8".to_owned()))?;

        let content = read_to_string(&path).map_err(|error| fail(error.to_string()))?;
        let table: Table = content.parse().map_err(|error| fail(format!("{error}")))?;
        let constants = Module::parse(&Value::Table(table), Vec::new())
            .and_then(|module| module.expand())
            .map_err(fail)?;

        Ok(quote! {
            const _: &[u8] = ::core::include_bytes!(#tracked_path);

            #constants
        })
    }

    let file = parse_macro_input!(input as LitStr);

    expand(&file).unwrap_or_else(Error::into_compile_error).into()
}

struct Module<'toml> {
    table: &'toml Table,
    path: Vec<&'toml str>,
}

impl<'toml> Module<'toml> {
    fn parse(value: &'toml Value, path: Vec<&'toml str>) -> Result<Self, String> {
        match value {
            Value::Table(table) => Ok(Self { table, path }),
            _ => Err(format!("{} is not a module", value.type_str())),
        }
    }

    fn expand(&self) -> Result<TokenStream2, String> {
        let mut generated = TokenStream2::new();

        for (key, value) in self.table {
            let mut path = self.path.clone();
            path.push(key);

            let fail = |message: String| format!("`{}`: {message}", path.join("."));
            let ident =
                |name: &str| parse_str::<Ident>(name).map_err(|_| fail(format!("`{name}` is not a valid Rust name")));

            match value {
                Value::Table(table)
                    if table.len() != 2
                        || !table.contains_key(Key::Type.as_ref())
                        || !table.contains_key(Key::Value.as_ref()) =>
                {
                    let name = ident(key)?;
                    let body = Module::parse(value, path.clone()).map_err(fail)?.expand()?;

                    generated.extend(quote! { pub mod #name { #body } });
                }
                _ => {
                    let name = ident(&key.to_uppercase())?;

                    generated.extend(Constant::parse(value).map_err(fail)?.expand(&name));
                }
            }
        }

        Ok(generated)
    }
}
