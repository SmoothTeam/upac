// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{DeriveInput, Result as SynResult};

use crate::common::{EnumInput, Macro};

pub(crate) struct StageKey<'input> {
    input: EnumInput<'input>,
}

impl<'input> Macro<'input> for StageKey<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "StageKey";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(StageKey {
            input: EnumInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let name = &self.input.name;

        let arms = self.input.variants.iter().map(|variant| {
            let variant_ident = &variant.ident;
            let key = format!("stage-{}", Self::to_kebab_case(&variant_ident.to_string()));
            quote! {
                Self::#variant_ident => #key,
            }
        });

        quote! {
            impl #name {
                pub fn stage_key(&self) -> &'static str {
                    match self {
                        #(#arms)*
                    }
                }
            }
        }
    }
}

impl StageKey<'_> {
    fn to_kebab_case(name: &str) -> String {
        let mut result = String::with_capacity(name.len() + 4);

        for character in name.chars() {
            let separated = result.is_empty() || result.ends_with('-');

            match character {
                '_' => result.push('-'),
                upper if upper.is_uppercase() => {
                    result.extend((!separated).then_some('-'));
                    result.extend(upper.to_lowercase());
                }
                other => result.push(other),
            }
        }

        result
    }
}
