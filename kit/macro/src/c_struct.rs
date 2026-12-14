// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Attribute, DeriveInput, Error, Field, Ident, Result as SynResult, Type, Visibility};

use crate::c_try_to_rust::CTryToRust;
use crate::common::{Errors, FieldAttrs, Macro, StructInput};
use crate::rust_to_c::RustToC;

pub(crate) struct CStruct<'input> {
    input: StructInput<'input>,
    visibility: &'input Visibility,
    abi: Option<&'input Attribute>,
    derives: Vec<TokenStream2>,
    fields: Vec<CField<'input>>,
    rust_to_c: RustToC<'input>,
    c_try_to_rust: CTryToRust<'input>,
}

struct CField<'input> {
    ident: &'input Ident,
    rust_type: &'input Type,
    c_type: Option<Type>,
    attrs: Vec<&'input Attribute>,
}

impl<'input> Macro<'input> for CStruct<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CStruct";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        let (parsed, fields) = Errors::join(StructInput::parse(input, Self::NAME), Self::fields(input))?;

        Ok(CStruct {
            rust_to_c: RustToC::for_generated(parsed.clone()),
            c_try_to_rust: CTryToRust::for_generated(parsed.clone()),
            input: parsed,
            visibility: &input.vis,
            abi: input.attrs.iter().find(|attr| attr.path().is_ident("abi")),
            derives: input
                .attrs
                .iter()
                .filter(|attr| attr.path().is_ident("c_derive"))
                .map(|attr| attr.parse_args::<TokenStream2>())
                .collect::<SynResult<_>>()?,
            fields,
        })
    }

    fn expand(&self) -> TokenStream2 {
        let visibility = self.visibility;
        let c_name = self.input.c_name();
        let abi = self.abi;
        let derives = &self.derives;
        let lifetime_params = self.input.lifetime_params();
        let rust_to_c = self.rust_to_c.expand();
        let c_try_to_rust = self.c_try_to_rust.expand();

        let struct_size = (!self.input.no_struct_size).then(|| quote! { pub struct_size: usize, });
        let marker = self
            .input
            .lifetime
            .map(|lifetime| quote! { pub lifetime: ::core::marker::PhantomData<&#lifetime ()>, });
        let fields = self.fields.iter().map(|field| {
            let CField {
                ident,
                rust_type,
                c_type,
                attrs,
            } = field;
            let c_type = match c_type {
                Some(c_type) => quote! { #c_type },
                None => quote! { <#rust_type as ::up_abi_kit::ffi::IntoC>::C },
            };
            quote! { #(#attrs)* pub #ident: #c_type, }
        });
        let type_checks = self.fields.iter().map(|field| {
            let CField { rust_type, c_type, .. } = field;
            let c_type = c_type.as_ref().unwrap_or(rust_type);
            quote! { same::<#rust_type, #c_type>(); }
        });

        quote! {
            #[repr(C)]
            #[derive(
                Clone,
                Copy,
                ::up_macro_kit::CFree,
                ::up_macro_kit::CLayout,
                ::up_macro_kit::CNew,
                ::up_macro_kit::CValidate,
                #(#derives,)*
            )]
            #abi
            #visibility struct #c_name #lifetime_params {
                #struct_size
                #(#fields)*
                #marker
            }

            const _: () = {
                #[allow(dead_code)]
                fn check #lifetime_params () {
                    fn same<Value: ::up_abi_kit::ffi::IntoC<C = CType>, CType>() {}
                    #(#type_checks)*
                }
            };

            #rust_to_c
            #c_try_to_rust
        }
    }
}

impl<'input> CStruct<'input> {
    fn fields(input: &'input DeriveInput) -> SynResult<Vec<CField<'input>>> {
        let mut errors = Errors::default();
        let fields = StructInput::named_fields(input, Self::NAME)?
            .iter()
            .filter_map(|field| errors.push(CField::parse(field)))
            .collect();

        errors.finish()?;

        Ok(fields)
    }
}

impl<'input> CField<'input> {
    fn parse(field: &'input Field) -> SynResult<Self> {
        let ident = field
            .ident
            .as_ref()
            .ok_or_else(|| Error::new_spanned(field, "CStruct only supports named fields"))?;
        let mut c_type = None;

        for attr in field.attrs.iter().filter(|attr| attr.path().is_ident("c")) {
            if c_type.is_some() {
                return Err(Error::new_spanned(attr, "#[c(...)] is given twice"));
            }
            c_type = Some(attr.parse_args::<Type>()?);
        }

        Ok(CField {
            ident,
            rust_type: &field.ty,
            c_type,
            attrs: field.attrs.iter().filter(|attr| FieldAttrs::is_known(attr)).collect(),
        })
    }
}
