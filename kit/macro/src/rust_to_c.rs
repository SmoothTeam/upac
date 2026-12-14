// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::{DeriveInput, Ident, Lifetime, Result as SynResult, Type};

use crate::common::{FieldSpec, Macro, StructInput};

pub(crate) struct RustToC<'input> {
    input: StructInput<'input>,
}

impl<'input> Macro<'input> for RustToC<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "RustToC";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(RustToC {
            input: StructInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let impl_from = self.impl_from();
        let impl_into_c = self.impl_into_c();
        let impl_output = self.impl_output();

        quote! {
            #impl_from
            #impl_into_c
            #impl_output
        }
    }
}

impl<'input> RustToC<'input> {
    pub(crate) fn for_generated(mut input: StructInput<'input>) -> Self {
        input.c_lifetime = input.lifetime.is_some();
        RustToC { input }
    }

    fn field_value(field: &FieldSpec<'_>) -> TokenStream2 {
        let ident = &field.ident;

        if field.attrs.out {
            return quote! { #ident: ::core::default::Default::default(), };
        }

        quote! { #ident: ::up_abi_kit::ffi::IntoC::into_c(value.#ident), }
    }

    fn impl_from(&self) -> TokenStream2 {
        let name = &self.input.name;
        let c_type = self.input.c_type();
        let params = self.input.lifetime_params();
        let field_values = self.input.fields.iter().map(Self::field_value);
        let struct_size = (!self.input.no_struct_size).then(|| quote! { struct_size: ::core::mem::size_of::<Self>(), });
        let marker = self
            .input
            .c_lifetime
            .then(|| quote! { lifetime: ::core::marker::PhantomData, });

        quote! {
            impl #params From<#name #params> for #c_type {
                #[allow(unused_variables)]
                fn from(value: #name #params) -> Self {
                    Self {
                        #struct_size
                        #(#field_values)*
                        #marker
                    }
                }
            }
        }
    }

    fn impl_into_c(&self) -> TokenStream2 {
        let name = &self.input.name;
        let c_type = self.input.c_type();
        let params = self.input.lifetime_params();

        quote! {
            impl #params ::up_abi_kit::ffi::IntoC for #name #params {
                type C = #c_type;

                fn into_c(self) -> #c_type {
                    <#c_type>::from(self)
                }
            }
        }
    }

    fn impl_output(&self) -> TokenStream2 {
        let out_fields: Vec<&FieldSpec> = self.input.fields.iter().filter(|field| field.attrs.out).collect();

        if out_fields.is_empty() {
            return quote! {};
        }

        let c_type = self.input.c_type();
        let fallback = Lifetime::new("'output", Span::call_site());
        let lifetime = self.input.lifetime.unwrap_or(&fallback);

        let idents: Vec<&Ident> = out_fields.iter().map(|field| field.ident).collect();
        let types: Vec<&Type> = out_fields.iter().map(|field| field.ty).collect();

        let (value_type, value_pattern, read_value) = match (types.as_slice(), idents.as_slice()) {
            ([single_type], [single_ident]) => (
                quote! { #single_type },
                quote! { #single_ident },
                quote! { ::up_abi_kit::ffi::FromC::from_c(&self.#single_ident)? },
            ),
            _ => (
                quote! { (#(#types),*) },
                quote! { (#(#idents),*) },
                quote! { (#(::up_abi_kit::ffi::FromC::from_c(&self.#idents)?),*) },
            ),
        };

        quote! {
            impl<#lifetime> ::up_abi_kit::request::Output<#lifetime> for #c_type {
                type Value = #value_type;

                #[allow(clippy::needless_question_mark)]
                fn read_output(&#lifetime self) -> Result<Self::Value, ::up_abi_kit::error::ErrorKind> {
                    Ok(#read_value)
                }

                fn write_output(&mut self, value: Self::Value) {
                    let #value_pattern = value;

                    #(self.#idents = ::up_abi_kit::ffi::IntoC::into_c(#idents);)*
                }
            }
        }
    }
}
