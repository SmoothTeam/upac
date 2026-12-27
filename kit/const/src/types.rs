// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::str::FromStr;

use proc_macro2::TokenStream as TokenStream2;

use quote::{ToTokens, quote};

pub(crate) enum Key {
    Type,
    Value,
}

impl AsRef<str> for Key {
    fn as_ref(&self) -> &str {
        match self {
            Key::Type => "type",
            Key::Value => "value",
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) enum Type {
    Str,
    Bool,
    U8,
    U16,
    U32,
    U64,
    Usize,
    I32,
    I64,
    Slice(Box<Type>),
    Tuple(Vec<Type>),
}

impl FromStr for Type {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "u8" => Ok(Self::U8),
            "u16" => Ok(Self::U16),
            "u32" => Ok(Self::U32),
            "u64" => Ok(Self::U64),
            "usize" => Ok(Self::Usize),
            "i32" => Ok(Self::I32),
            "i64" => Ok(Self::I64),
            "bytes" => Ok(Self::Slice(Box::new(Self::U8))),
            _ => Err(format!("unknown type `{name}`")),
        }
    }
}

impl ToTokens for Type {
    fn to_tokens(&self, tokens: &mut TokenStream2) {
        tokens.extend(match self {
            Self::Str => quote! { &str },
            Self::Bool => quote! { bool },
            Self::U8 => quote! { u8 },
            Self::U16 => quote! { u16 },
            Self::U32 => quote! { u32 },
            Self::U64 => quote! { u64 },
            Self::Usize => quote! { usize },
            Self::I32 => quote! { i32 },
            Self::I64 => quote! { i64 },
            Self::Slice(item) => quote! { &[#item] },
            Self::Tuple(fields) => quote! { (#(#fields,)*) },
        });
    }
}
