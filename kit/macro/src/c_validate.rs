// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{DeriveInput, Result as SynResult};

use crate::common::{FieldSpec, Macro, StructInput};

pub(crate) struct CValidate<'input> {
    input: StructInput<'input>,
}

impl<'input> Macro<'input> for CValidate<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CValidate";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        Ok(CValidate {
            input: StructInput::parse(input, Self::NAME)?,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let (impl_generics, self_type) = self.input.impl_header();
        let size_check = self.size_check();
        let is_none_marker = self.is_none_marker();
        let field_checks = self
            .input
            .fields
            .iter()
            .filter(|field| !field.attrs.out)
            .map(Self::field_check);

        quote! {
            impl #impl_generics #self_type {
                pub unsafe fn validate(&self) -> Result<(), ::up_abi_kit::error::ErrorKind> {
                    #size_check
                    #(#field_checks)*
                    Ok(())
                }
            }

            impl #impl_generics ::up_abi_kit::ffi::CValidatable for #self_type {
                unsafe fn validate(&self) -> Result<(), ::up_abi_kit::error::ErrorKind> {
                    unsafe { Self::validate(self) }
                }

                #is_none_marker
            }
        }
    }
}

impl CValidate<'_> {
    fn size_check(&self) -> Option<TokenStream2> {
        self.input
            .struct_size
            .then(|| quote! { ::up_abi_kit::ffi::check_size::<Self>(self.struct_size)?; })
    }

    fn is_none_marker(&self) -> Option<TokenStream2> {
        self.input.struct_size.then(|| {
            quote! {
                fn is_none_marker(&self) -> bool {
                    self.struct_size == 0
                }
            }
        })
    }

    fn field_check(field: &FieldSpec<'_>) -> TokenStream2 {
        let ident = &field.ident;

        let type_check = quote! {
            unsafe { ::up_abi_kit::ffi::CValidatable::validate(&self.#ident)? };
        };

        let non_empty_check = field.attrs.non_empty.then(|| {
            quote! {
                if self.#ident.len == 0 {
                    return Err(::up_abi_kit::error::ErrorKind::InvalidEntry);
                }
            }
        });

        let value_check = if field.attrs.optional {
            quote! {
                if !::up_abi_kit::ffi::CValidatable::is_none_marker(&self.#ident) {
                    #type_check
                    #non_empty_check
                }
            }
        } else {
            quote! {
                #type_check
                #non_empty_check
            }
        };

        let bitflags_check = field.attrs.bitflags.as_ref().map(|mask| {
            quote! {
                if self.#ident == 0 || self.#ident & !(#mask) != 0 {
                    return Err(::up_abi_kit::error::ErrorKind::InvalidEntry);
                }
            }
        });

        quote! {
            #value_check
            #bitflags_check
        }
    }
}
