// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, format_ident, quote_spanned};
use syn::{Attribute, DeriveInput, Error, GenericArgument, Ident, LitInt, PathArguments, Result as SynResult, Type};

use crate::common::{Errors, Macro, StructInput};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub(crate) struct CLayout<'input> {
    name: &'input Ident,
    generations: Vec<Generation>,
    layout: Option<LitInt>,
    size: Option<LitInt>,
    sized_type: Option<TokenStream2>,
}

struct Generation {
    abi: Ident,
    value: LitInt,
}

impl<'input> Macro<'input> for CLayout<'input> {
    type Input = DeriveInput;

    const NAME: &'static str = "CLayout";

    fn parse(input: &'input DeriveInput) -> SynResult<Self> {
        let mut errors = Errors::default();

        let fingerprint = errors.push(Self::fingerprint(input));
        let Some(attr) = input.attrs.iter().find(|attr| attr.path().is_ident("abi")) else {
            return Err(Error::new_spanned(
                &input.ident,
                format!(
                    "{} requires #[abi(<abi> = <generation>, layout = {:#018x})]",
                    Self::NAME,
                    fingerprint.unwrap_or_default()
                ),
            ));
        };

        let mut parsed = CLayout {
            name: &input.ident,
            generations: Vec::new(),
            layout: None,
            size: None,
            sized_type: Self::sized_type(input),
        };
        errors.push(parsed.attribute(attr));

        if parsed.sized_type.is_none()
            && let Some(size) = &parsed.size
        {
            errors.add(Error::new_spanned(size, "`size` cannot be checked on a type with type parameters"));
        }

        if let Some(fingerprint) = fingerprint {
            errors.push(parsed.check_layout(attr, fingerprint));
        }

        errors.finish()?;

        Ok(parsed)
    }

    fn expand(&self) -> TokenStream2 {
        let name = &self.name;

        let generation_checks = self.generations.iter().map(|Generation { abi, value }| {
            let constant = format_ident!("{}_ABI_VERSION", abi.to_string().to_uppercase(), span = abi.span());
            let message = format!("`{name}`: {abi} generation {value} is newer than {constant}");
            quote_spanned! { abi.span() =>
                const _: () = ::core::assert!(#value <= ::up_abi_kit::#constant, #message);
            }
        });

        let size_check = self.sized_type.as_ref().map(|sized_type| {
            let (expected, span) = match &self.size {
                Some(size) => (size.to_token_stream(), size.span()),
                None => (quote::quote! { 0 }, name.span()),
            };
            quote_spanned! { span =>
                const _: () = {
                    struct StructSize<const BYTES: usize>;
                    let _: StructSize<#expected> = StructSize::<{ ::core::mem::size_of::<#sized_type>() }>;
                };
            }
        });

        quote::quote! {
            #(#generation_checks)*
            #size_check
        }
    }
}

impl CLayout<'_> {
    fn attribute(&mut self, attr: &Attribute) -> SynResult<()> {
        let mut errors = Errors::default();

        attr.parse_nested_meta(|meta| {
            let Some(key) = meta.path.get_ident().cloned() else {
                return Err(meta.error("expected an ABI name or `layout`"));
            };
            let value = meta.value()?.parse::<LitInt>()?;

            if key == "layout" {
                self.layout = Some(value);
            } else if key == "size" {
                errors.push(value.base10_parse::<usize>());
                self.size = Some(value);
            } else if self.generations.iter().any(|generation| generation.abi == key) {
                errors.add(Error::new(key.span(), format!("`{key}` is listed twice")));
            } else {
                errors.push(value.base10_parse::<u32>());
                self.generations.push(Generation { abi: key, value });
            }

            Ok(())
        })?;

        if self.generations.is_empty() {
            errors.add(Error::new_spanned(attr, "expected at least one ABI, e.g. `lib = 4`"));
        }

        errors.finish()
    }

    fn check_layout(&self, attr: &Attribute, fingerprint: u64) -> SynResult<()> {
        let Some(layout) = &self.layout else {
            return Err(Error::new_spanned(
                attr,
                format!("missing `layout = {fingerprint:#018x}`"),
            ));
        };

        if layout.base10_parse::<u64>()? == fingerprint {
            return Ok(());
        }

        Err(Error::new_spanned(
            layout,
            format!(
                "layout of `{}` changed: if this is intended, set `layout = {fingerprint:#018x}` and raise the \
                 generation of every listed ABI to its current version",
                self.name
            ),
        ))
    }

    fn sized_type(input: &DeriveInput) -> Option<TokenStream2> {
        if input.generics.type_params().next().is_some() || input.generics.const_params().next().is_some() {
            return None;
        }

        let name = &input.ident;
        let lifetimes = input.generics.lifetimes().map(|_| quote::quote! { 'static });

        Some(quote::quote! { #name<#(#lifetimes),*> })
    }

    fn c_type(ty: &Type) -> Type {
        let mut c_type = match ty {
            Type::Path(path) => match (
                &path.qself,
                path.path.segments.iter().rev().collect::<Vec<_>>().as_slice(),
            ) {
                (Some(qself), [c, into_c, ..]) if c.ident == "C" && into_c.ident == "IntoC" => (*qself.ty).clone(),
                _ => ty.clone(),
            },
            _ => ty.clone(),
        };

        Self::erase_lifetimes(&mut c_type);
        c_type
    }

    fn erase_lifetimes(ty: &mut Type) {
        match ty {
            Type::Reference(reference) => {
                reference.lifetime = None;
                Self::erase_lifetimes(&mut reference.elem);
            }
            Type::Ptr(pointer) => Self::erase_lifetimes(&mut pointer.elem),
            Type::Array(array) => Self::erase_lifetimes(&mut array.elem),
            Type::Slice(slice) => Self::erase_lifetimes(&mut slice.elem),
            Type::Tuple(tuple) => tuple.elems.iter_mut().for_each(Self::erase_lifetimes),
            Type::Path(path) => {
                for segment in &mut path.path.segments {
                    let PathArguments::AngleBracketed(arguments) = &mut segment.arguments else {
                        continue;
                    };

                    arguments.args = std::mem::take(&mut arguments.args)
                        .into_iter()
                        .filter(|argument| !matches!(argument, GenericArgument::Lifetime(_)))
                        .map(|mut argument| {
                            if let GenericArgument::Type(inner) = &mut argument {
                                Self::erase_lifetimes(inner);
                            }
                            argument
                        })
                        .collect();

                    if arguments.args.is_empty() {
                        segment.arguments = PathArguments::None;
                    }
                }
            }
            _ => {}
        }
    }

    fn fingerprint(input: &DeriveInput) -> SynResult<u64> {
        let repr = input
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("repr"))
            .map(|attr| format!("{};", attr.meta.to_token_stream()));
        let fields = StructInput::named_fields(input, Self::NAME)?
            .iter()
            .filter(|field| !StructInput::is_phantom(&field.ty))
            .map(|field| {
                format!(
                    "{}:{};",
                    field.ident.to_token_stream(),
                    Self::c_type(&field.ty).to_token_stream()
                )
            });
        let canonical = repr
            .chain(fields)
            .collect::<String>()
            .split_whitespace()
            .collect::<String>();

        Ok(canonical.bytes().fold(FNV_OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
        }))
    }
}
