// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{DeriveInput, Result as SynResult};

use crate::common::{EnumInput, Macro};

pub(crate) struct FromStageIndex<'input> {
    input: EnumInput<'input>,
}

impl<'input> Macro<'input> for FromStageIndex<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "FromStageIndex";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(FromStageIndex {
            input: EnumInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let name = &self.input.name;

        let arms = self.input.variants.iter().enumerate().map(|(index, variant)| {
            let variant_ident = &variant.ident;
            quote! {
                #index => Self::#variant_ident,
            }
        });

        quote! {
            impl #name {
                pub fn from_stage_index(index: usize) -> Self {
                    match index {
                        #(#arms)*
                        _ => unreachable!(),
                    }
                }
            }
        }
    }
}
