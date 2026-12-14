// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, Ident, Result as SynResult, Type};

use crate::common::Macro;

pub(crate) struct ContextValue<'input> {
    name: &'input Ident,
    ty: &'input Type,
}

impl<'input> Macro<'input> for ContextValue<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "ContextValue";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        let name = &input.ident;

        let Data::Struct(data) = &input.data else {
            return Err(Error::new_spanned(name, "ContextValue only supports tuple structs"));
        };

        let field = match &data.fields {
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => &fields.unnamed[0],
            _ => {
                return Err(Error::new_spanned(
                    name,
                    "ContextValue only supports single-field tuple structs",
                ));
            }
        };

        Ok(ContextValue { name, ty: &field.ty })
    }

    fn expand(&self) -> TokenStream2 {
        let ContextValue { name, ty } = self;

        quote! {
            impl std::ops::Deref for #name {
                type Target = #ty;

                fn deref(&self) -> &#ty {
                    &self.0
                }
            }

            impl std::ops::DerefMut for #name {
                fn deref_mut(&mut self) -> &mut #ty {
                    &mut self.0
                }
            }

            impl From<#ty> for #name {
                fn from(value: #ty) -> Self {
                    #name(value)
                }
            }
        }
    }
}
