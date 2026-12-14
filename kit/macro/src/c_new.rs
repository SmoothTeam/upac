// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{DeriveInput, Result as SynResult};

use crate::common::{Macro, StructInput};

pub(crate) struct CNew<'input> {
    input: StructInput<'input>,
}

impl<'input> Macro<'input> for CNew<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CNew";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(CNew {
            input: StructInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let (impl_generics, self_type) = self.input.impl_header();

        let mut params = Vec::new();
        let mut field_values = Vec::new();

        for field in &self.input.fields {
            let ident = &field.ident;

            if field.attrs.out {
                field_values.push(quote! { #ident: ::core::default::Default::default() });
                continue;
            }

            let ty = &field.ty;
            params.push(quote! { #ident: #ty });
            field_values.push(quote! { #ident });
        }

        let struct_size = self
            .input
            .struct_size
            .then(|| quote! { struct_size: ::core::mem::size_of::<Self>(), });
        let marker = self
            .input
            .marker
            .map(|marker| quote! { #marker: ::core::marker::PhantomData, });

        quote! {
            impl #impl_generics #self_type {
                #[allow(clippy::too_many_arguments)]
                pub fn new(#(#params),*) -> Self {
                    Self {
                        #struct_size
                        #marker
                        #(#field_values),*
                    }
                }
            }
        }
    }
}
