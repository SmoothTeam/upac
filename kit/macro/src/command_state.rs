// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Data, DeriveInput, Error, Expr, ExprLit, Fields, Ident, Lit, Result as SynResult, parse_macro_input};

pub(crate) fn expand(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match command_state_impl(&input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn command_state_impl(input: &DeriveInput) -> SynResult<TokenStream2> {
    let name = &input.ident;

    let Data::Enum(data_enum) = &input.data else {
        return Err(Error::new_spanned(name, "CommandState only supports enums"));
    };

    if let Some(variant) = data_enum
        .variants
        .iter()
        .find(|variant| !matches!(variant.fields, Fields::Unit))
    {
        return Err(Error::new_spanned(
            variant,
            "CommandState only supports fieldless variants",
        ));
    }

    let Some(first) = data_enum.variants.first() else {
        return Err(Error::new_spanned(name, "CommandState requires at least one variant"));
    };

    if !is_zero(first.discriminant.as_ref().map(|(_, expr)| expr)) {
        return Err(Error::new_spanned(
            first,
            "CommandState requires the first variant to be 0",
        ));
    }

    let operation = operation(input)?;

    Ok(quote! {
        impl ::up_abi_kit::state::CommandState for #name {
            const OPERATION: ::up_abi_kit::state::Operation = ::up_abi_kit::state::Operation::#operation;

            fn as_u32(self) -> u32 {
                self as u32
            }
        }
    })
}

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

    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("operation") {
            operation = Some(meta.value()?.parse::<Ident>()?);
            Ok(())
        } else {
            Err(meta.error("expected `operation = Variant`"))
        }
    })?;

    operation.ok_or_else(|| Error::new_spanned(attr, "expected `operation = Variant`"))
}
