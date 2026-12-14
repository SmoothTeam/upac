// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{DeriveInput, Result as SynResult};

use crate::common::{Macro, StructInput};

pub(crate) struct CFree<'input> {
    input: StructInput<'input>,
}

impl<'input> Macro<'input> for CFree<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CFree";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(CFree {
            input: StructInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let (impl_generics, self_type) = self.input.impl_header();
        let idents = self.input.fields.iter().map(|field| &field.ident);

        quote! {
            impl #impl_generics #self_type {
                pub unsafe fn free(&self) {
                    #(unsafe { ::up_abi_kit::ffi::CFreeable::free(&self.#idents) };)*
                }
            }

            impl #impl_generics ::up_abi_kit::ffi::CFreeable for #self_type {
                unsafe fn free(&self) {
                    unsafe { Self::free(self) }
                }
            }
        }
    }
}
