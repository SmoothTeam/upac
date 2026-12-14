// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, quote_spanned};
use syn::{DeriveInput, Error, Ident, Result as SynResult};

use crate::common::{EnumInput, Errors, Macro};

const REPRS: &[&str] = &["u8", "u16", "u32", "i32"];

pub(crate) struct CEnum<'input> {
    input: EnumInput<'input>,
    repr: Ident,
}

impl<'input> Macro<'input> for CEnum<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CEnum";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        let (input, repr) = Errors::join(EnumInput::parse(input, Self::NAME), Self::repr(input))?;

        Ok(CEnum { input, repr })
    }

    fn expand(&self) -> TokenStream2 {
        let none_checks = self.none_checks();
        let impl_repr_conversions = self.impl_repr_conversions();
        let impl_c_traits = self.impl_c_traits();

        quote! {
            #none_checks
            #impl_repr_conversions
            #impl_c_traits
        }
    }
}

impl CEnum<'_> {
    fn none_checks(&self) -> TokenStream2 {
        let name = self.input.name;
        let repr = &self.repr;

        let checks = self.input.variants.iter().map(|variant| {
            let variant_ident = variant.ident;
            let message = format!("{name}::{variant_ident} uses !0, which is reserved for None in Option<{name}>");

            quote_spanned! { variant_ident.span() =>
                const _: () = assert!(#name::#variant_ident as #repr != !0, #message);
            }
        });

        quote! { #(#checks)* }
    }

    fn repr(input: &DeriveInput) -> SynResult<Ident> {
        EnumInput::repr(&input.attrs, REPRS)?.ok_or_else(|| {
            Error::new_spanned(
                &input.ident,
                "CEnum requires #[repr(u8)], #[repr(u16)], #[repr(u32)] or #[repr(i32)]",
            )
        })
    }

    fn impl_repr_conversions(&self) -> TokenStream2 {
        let name = &self.input.name;
        let repr = &self.repr;

        let arms = self.input.variants.iter().map(|variant| {
            let variant_ident = &variant.ident;
            quote! {
                value if value == Self::#variant_ident as #repr => Ok(Self::#variant_ident),
            }
        });

        quote! {
            impl TryFrom<#repr> for #name {
                type Error = ::up_abi_kit::error::ErrorKind;

                fn try_from(value: #repr) -> Result<Self, ::up_abi_kit::error::ErrorKind> {
                    match value {
                        #(#arms)*
                        _ => Err(::up_abi_kit::error::ErrorKind::InvalidEntry),
                    }
                }
            }

            impl From<#name> for #repr {
                fn from(value: #name) -> Self {
                    value as #repr
                }
            }
        }
    }

    fn impl_c_traits(&self) -> TokenStream2 {
        let name = &self.input.name;
        let repr = &self.repr;

        quote! {
            impl ::up_abi_kit::ffi::IntoC for #name {
                type C = #repr;

                fn into_c(self) -> #repr {
                    self.into()
                }
            }

            impl<'data> ::up_abi_kit::ffi::FromC<'data> for #name {
                type C = #repr;

                fn from_c(value: &'data #repr) -> Result<Self, ::up_abi_kit::error::ErrorKind> {
                    Self::try_from(*value)
                }
            }

            impl ::up_abi_kit::ffi::IntoC for Option<#name> {
                type C = #repr;

                fn into_c(self) -> #repr {
                    match self {
                        Some(value) => value.into(),
                        None => !0,
                    }
                }
            }

            impl<'data> ::up_abi_kit::ffi::FromC<'data> for Option<#name> {
                type C = #repr;

                fn from_c(value: &'data #repr) -> Result<Self, ::up_abi_kit::error::ErrorKind> {
                    match *value {
                        raw if raw == !0 => Ok(None),
                        raw => #name::try_from(raw).map(Some),
                    }
                }
            }
        }
    }
}
