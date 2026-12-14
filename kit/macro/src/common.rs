// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::token::{Comma, Paren};
use syn::{
    Attribute, Data, DeriveInput, Error, Expr, Field, Fields, Generics, Ident, Lifetime, Result as SynResult, Type,
    Variant, parenthesized,
};

pub(crate) fn named_fields<'input>(
    input: &'input DeriveInput, derive: &str,
) -> SynResult<&'input Punctuated<Field, Comma>> {
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            format!("{derive} only supports structs"),
        ));
    };

    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new_spanned(
            &input.ident,
            format!("{derive} only supports structs with named fields"),
        ));
    };

    Ok(&fields.named)
}

fn field_ident<'field>(field: &'field Field, derive: &str) -> SynResult<&'field Ident> {
    field
        .ident
        .as_ref()
        .ok_or_else(|| Error::new_spanned(field, format!("{derive} only supports named fields")))
}

fn unit_variants<'input>(input: &'input DeriveInput, derive: &str) -> SynResult<&'input Punctuated<Variant, Comma>> {
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            format!("{derive} only supports enums"),
        ));
    };

    let mut errors = Errors::default();

    for variant in data
        .variants
        .iter()
        .filter(|variant| !matches!(variant.fields, Fields::Unit))
    {
        errors.add(Error::new_spanned(
            variant,
            format!("{derive} only supports fieldless variants"),
        ));
    }

    errors.finish()?;

    Ok(&data.variants)
}

fn first_lifetime(input: &DeriveInput) -> Option<&Lifetime> {
    input.generics.lifetimes().next().map(|param| &param.lifetime)
}

pub(crate) fn is_phantom(ty: &Type) -> bool {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "PhantomData"),
        _ => false,
    }
}

pub(crate) fn lifetime_params(lifetime: Option<&Lifetime>) -> TokenStream2 {
    lifetime.map(|lifetime| quote! { <#lifetime> }).unwrap_or_default()
}

pub(crate) trait Macro<'input>: Sized {
    type Input: 'input;

    const NAME: &'static str;

    fn parse(input: &'input Self::Input) -> SynResult<Self>;

    fn expand(&self) -> TokenStream2;
}

pub(crate) fn expand<'input, Item: Macro<'input>>(input: &'input Item::Input) -> TokenStream {
    Item::parse(input)
        .map(|derive| derive.expand())
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

#[derive(Default)]
pub(crate) struct Errors(Option<Error>);

pub(crate) fn join<First, Second>(first: SynResult<First>, second: SynResult<Second>) -> SynResult<(First, Second)> {
    match (first, second) {
        (Ok(first), Ok(second)) => Ok((first, second)),
        (Err(mut first), Err(second)) => {
            first.combine(second);
            Err(first)
        }
        (Err(error), Ok(_)) | (Ok(_), Err(error)) => Err(error),
    }
}

impl Errors {
    pub(crate) fn add(&mut self, error: Error) {
        match &mut self.0 {
            Some(combined) => combined.combine(error),
            None => self.0 = Some(error),
        }
    }

    pub(crate) fn push<Value>(&mut self, result: SynResult<Value>) -> Option<Value> {
        result.map_err(|error| self.add(error)).ok()
    }

    pub(crate) fn finish(self) -> SynResult<()> {
        self.0.map_or(Ok(()), Err)
    }
}

#[derive(Clone)]
pub(crate) struct StructInput<'input> {
    pub name: &'input Ident,
    pub generics: &'input Generics,
    pub lifetime: Option<&'input Lifetime>,
    pub no_struct_size: bool,
    pub struct_size: bool,
    pub marker: Option<&'input Ident>,
    pub c_lifetime: bool,
    pub fields: Vec<FieldSpec<'input>>,
}

impl<'input> StructInput<'input> {
    pub(crate) fn parse(input: &'input DeriveInput, derive: &str) -> SynResult<Self> {
        let mut errors = Errors::default();
        let mut fields = Vec::new();

        let mut struct_size = false;
        let mut marker = None;

        let no_struct_size = errors.push(Self::no_struct_size(&input.attrs)).unwrap_or_default();

        for (index, field) in named_fields(input, derive)?.iter().enumerate() {
            if field.ident.as_ref().is_some_and(|ident| ident == "struct_size") {
                struct_size = true;
                errors.push(Self::struct_size_field(field, index, no_struct_size));
            } else if is_phantom(&field.ty) {
                marker = field.ident.as_ref();
            } else if let Some(spec) = errors.push(FieldSpec::parse(field, derive)) {
                fields.push(spec);
            }
        }

        errors.finish()?;

        Ok(StructInput {
            name: &input.ident,
            generics: &input.generics,
            lifetime: first_lifetime(input),
            no_struct_size,
            struct_size,
            marker,
            c_lifetime: false,
            fields,
        })
    }

    fn struct_size_field(field: &Field, index: usize, no_struct_size: bool) -> SynResult<()> {
        let mut errors = Errors::default();

        if no_struct_size {
            errors.add(Error::new_spanned(
                field,
                "`struct_size` conflicts with #[no_struct_size]",
            ));
        }

        if index != 0 {
            errors.add(Error::new_spanned(field, "`struct_size` must be the first field"));
        }

        let is_usize = match &field.ty {
            Type::Path(path) => path.qself.is_none() && path.path.is_ident("usize"),
            _ => false,
        };
        if !is_usize {
            errors.add(Error::new_spanned(&field.ty, "`struct_size` must be `usize`"));
        }

        for attr in field.attrs.iter().filter(|attr| FieldAttrs::is_known(attr)) {
            errors.add(Error::new_spanned(attr, "`struct_size` takes no field attributes"));
        }

        errors.finish()
    }

    fn no_struct_size(attrs: &[Attribute]) -> SynResult<bool> {
        match attrs.iter().find(|attr| attr.path().is_ident("no_struct_size")) {
            Some(attr) => attr.meta.require_path_only().map(|_| true),
            None => Ok(false),
        }
    }

    pub(crate) fn impl_header(&self) -> (TokenStream2, TokenStream2) {
        let (impl_generics, type_generics, where_clause) = self.generics.split_for_impl();
        let name = self.name;

        (quote! { #impl_generics }, quote! { #name #type_generics #where_clause })
    }

    pub(crate) fn c_name(&self) -> Ident {
        format_ident!("C{}", self.name)
    }

    pub(crate) fn c_type(&self) -> TokenStream2 {
        let c_name = self.c_name();
        let params = self.c_lifetime.then(|| self.lifetime_params());

        quote! { #c_name #params }
    }

    pub(crate) fn lifetime_params(&self) -> TokenStream2 {
        lifetime_params(self.lifetime)
    }
}

#[derive(Clone)]
pub(crate) struct FieldSpec<'input> {
    pub ident: &'input Ident,
    pub ty: &'input Type,
    pub attrs: FieldAttrs,
}

impl<'input> FieldSpec<'input> {
    pub(crate) fn parse(field: &'input Field, derive: &str) -> SynResult<Self> {
        Ok(FieldSpec {
            ident: field_ident(field, derive)?,
            ty: &field.ty,
            attrs: FieldAttrs::parse(&field.attrs)?,
        })
    }
}

#[derive(Clone, Default)]
pub(crate) struct FieldAttrs {
    pub out: bool,
    pub optional: bool,
    pub non_empty: bool,
    pub bitflags: Option<Expr>,
}

impl FieldAttrs {
    const KNOWN: [&str; 4] = ["out", "optional", "non_empty", "bitflags"];

    pub(crate) fn is_known(attr: &Attribute) -> bool {
        Self::KNOWN.iter().any(|name| attr.path().is_ident(name))
    }

    pub(crate) fn parse(attrs: &[Attribute]) -> SynResult<Self> {
        let mut parsed = FieldAttrs::default();
        let mut errors = Errors::default();

        for attr in attrs {
            let path = attr.path();

            if path.is_ident("out") {
                parsed.out = errors.push(attr.meta.require_path_only()).is_some();
            } else if path.is_ident("optional") {
                parsed.optional = errors.push(attr.meta.require_path_only()).is_some();
            } else if path.is_ident("non_empty") {
                parsed.non_empty = errors.push(attr.meta.require_path_only()).is_some();
            } else if path.is_ident("bitflags") {
                parsed.bitflags = errors.push(attr.parse_args::<Expr>());
            }
        }

        errors.push(parsed.check_combinations(attrs));
        errors.finish()?;

        Ok(parsed)
    }

    fn check_combinations(&self, attrs: &[Attribute]) -> SynResult<()> {
        let mut errors = Errors::default();
        let find = |name: &str| attrs.iter().find(|attr| attr.path().is_ident(name));

        if self.out {
            for attr in ["optional", "non_empty", "bitflags"].into_iter().filter_map(find) {
                errors.add(Error::new_spanned(
                    attr,
                    "#[out] fields are not validated, this attribute has no effect",
                ));
            }
        }

        if self.bitflags.is_some() && !self.out {
            for attr in ["optional", "non_empty"].into_iter().filter_map(find) {
                errors.add(Error::new_spanned(
                    attr,
                    "#[bitflags] cannot be combined with this attribute",
                ));
            }
        }

        errors.finish()
    }
}

pub(crate) struct EnumInput<'input> {
    pub name: &'input Ident,
    pub variants: Vec<VariantSpec<'input>>,
}

impl<'input> EnumInput<'input> {
    pub(crate) fn parse(input: &'input DeriveInput, derive: &str) -> SynResult<Self> {
        let variants = unit_variants(input, derive)?
            .iter()
            .map(|variant| VariantSpec {
                ident: &variant.ident,
                discriminant: variant.discriminant.as_ref().map(|(_, expr)| expr),
            })
            .collect();

        Ok(EnumInput {
            name: &input.ident,
            variants,
        })
    }
}

pub(crate) struct VariantSpec<'input> {
    pub ident: &'input Ident,
    pub discriminant: Option<&'input Expr>,
}

pub(crate) fn repr_ident(attrs: &[Attribute], allowed: &[&str]) -> SynResult<Option<Ident>> {
    let mut repr = None;
    let mut errors = Errors::default();

    for attr in attrs.iter().filter(|attr| attr.path().is_ident("repr")) {
        let parsed = attr.parse_nested_meta(|meta| {
            if meta.input.peek(Paren) {
                let content;
                parenthesized!(content in meta.input);
                content.parse::<TokenStream2>()?;
            }

            if let Some(ident) = meta.path.get_ident()
                && allowed.contains(&ident.to_string().as_str())
            {
                repr = Some(ident.clone());
            }

            Ok(())
        });

        errors.push(parsed);
    }

    errors.finish()?;

    Ok(repr)
}
