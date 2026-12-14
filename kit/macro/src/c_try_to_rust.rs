// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::{DeriveInput, Lifetime, Result as SynResult};

use crate::common::{FieldSpec, Macro, StructInput};

pub(crate) struct CTryToRust<'input> {
    input: StructInput<'input>,
}

impl<'input> Macro<'input> for CTryToRust<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CTryToRust";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(CTryToRust {
            input: StructInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let impl_try_from = self.impl_try_from();
        let impl_from_c = self.impl_from_c();

        quote! {
            #impl_try_from
            #impl_from_c
        }
    }
}

impl<'input> CTryToRust<'input> {
    pub(crate) fn for_generated(mut input: StructInput<'input>) -> Self {
        input.c_lifetime = input.lifetime.is_some();
        CTryToRust { input }
    }

    fn field_value(field: &FieldSpec<'_>) -> TokenStream2 {
        let ident = &field.ident;

        if field.attrs.out {
            return quote! { #ident: ::core::default::Default::default(), };
        }

        quote! { #ident: unsafe { ::up_abi_kit::ffi::FromC::from_c_unchecked(&value.#ident)? }, }
    }

    fn impl_try_from(&self) -> TokenStream2 {
        let name = &self.input.name;
        let c_type = self.input.c_type();
        let lifetime = &self.input.lifetime;
        let params = self.input.lifetime_params();

        quote! {
            impl #params TryFrom<&#lifetime #c_type> for #name #params {
                type Error = ::up_abi_kit::error::ErrorKind;

                fn try_from(value: &#lifetime #c_type) -> Result<Self, ::up_abi_kit::error::ErrorKind> {
                    unsafe { value.validate()? };
                    unsafe { <Self as ::up_abi_kit::ffi::FromC<'_>>::from_c_unchecked(value) }
                }
            }
        }
    }

    fn impl_from_c(&self) -> TokenStream2 {
        let name = &self.input.name;
        let c_type = self.input.c_type();
        let params = self.input.lifetime_params();
        let fallback = Lifetime::new("'data", Span::call_site());
        let lifetime = self.input.lifetime.unwrap_or(&fallback);
        let field_values = self.input.fields.iter().map(Self::field_value);

        quote! {
            impl<#lifetime> ::up_abi_kit::ffi::FromC<#lifetime> for #name #params {
                type C = #c_type;

                fn from_c(value: &#lifetime #c_type) -> Result<Self, ::up_abi_kit::error::ErrorKind> {
                    Self::try_from(value)
                }

                #[allow(unused_variables)]
                unsafe fn from_c_unchecked(value: &#lifetime #c_type) -> Result<Self, ::up_abi_kit::error::ErrorKind> {
                    Ok(#name {
                        #(#field_values)*
                    })
                }
            }
        }
    }
}
