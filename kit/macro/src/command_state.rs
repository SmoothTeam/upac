// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{DeriveInput, Error, Expr, ExprLit, Ident, Lit, Result as SynResult, Token};

use crate::common::{EnumInput, Errors, Macro};

pub(crate) struct CommandState<'input> {
    input: EnumInput<'input>,
    operation: Ident,
    request: &'input Ident,
}

impl<'input> Macro<'input> for CommandState<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CommandState";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        let (operation, parsed) = Errors::join(Self::operation(input), EnumInput::parse(input, Self::NAME))?;

        let Some(first) = parsed.variants.first() else {
            return Err(Error::new_spanned(
                parsed.name,
                "CommandState requires at least one variant",
            ));
        };

        if !Self::is_zero(first.discriminant) {
            return Err(Error::new_spanned(
                first.ident,
                "CommandState requires the first variant to be 0",
            ));
        }

        Ok(CommandState {
            request: first.ident,
            input: parsed,
            operation,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let name = &self.input.name;
        let operation = &self.operation;
        let request = self.request;

        quote! {
            impl ::up_abi_kit::state::CommandState for #name {
                const OPERATION: ::up_abi_kit::state::Operation = ::up_abi_kit::state::Operation::#operation;
                const REQUEST: Self = Self::#request;

                fn as_u32(self) -> u32 {
                    self as u32
                }
            }
        }
    }
}

impl CommandState<'_> {
    fn is_zero(discriminant: Option<&Expr>) -> bool {
        match discriminant {
            None => true,
            Some(Expr::Lit(ExprLit {
                lit: Lit::Int(value), ..
            })) => value.base10_parse::<u64>().is_ok_and(|value| value == 0),
            Some(_) => false,
        }
    }

    fn operation(input: &DeriveInput) -> SynResult<Ident> {
        let Some(attr) = input.attrs.iter().find(|attr| attr.path().is_ident("command")) else {
            return Err(Error::new_spanned(
                &input.ident,
                "CommandState requires #[command(operation = Variant)]",
            ));
        };

        let mut operation = None;
        let mut errors = Errors::default();

        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("operation") {
                operation = Some(meta.value()?.parse::<Ident>()?);
                return Ok(());
            }

            errors.add(meta.error("expected `operation = Variant`"));

            if meta.input.peek(Token![=]) {
                meta.value()?.parse::<Expr>()?;
            }

            Ok(())
        })?;

        errors.finish()?;

        operation.ok_or_else(|| Error::new_spanned(attr, "expected `operation = Variant`"))
    }
}
