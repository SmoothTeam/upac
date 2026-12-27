// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro2::{Literal, TokenStream as TokenStream2};

use quote::{ToTokens, quote};

use syn::{Ident, parse_str};

use toml::{Table, Value};

use crate::types::{Key, Type};

pub(crate) struct Constant {
    ty: Type,
    value: TokenStream2,
}

impl Constant {
    pub(crate) fn parse(value: &Value) -> Result<Self, String> {
        match value {
            Value::String(text) => Ok(Self::new(Type::Str, text)),
            Value::Boolean(flag) => Ok(Self::new(Type::Bool, flag)),
            Value::Integer(number) => Self::integer(Type::U32, *number),
            Value::Array(items) => Self::array(items),
            Value::Table(table) => Self::typed(table),
            _ => Err(format!("{} is not a constant", value.type_str())),
        }
    }

    pub(crate) fn expand(&self, key: &str) -> Result<TokenStream2, String> {
        let Self { ty, value } = self;
        let name = parse_str::<Ident>(&key.to_uppercase()).map_err(|_| "not a valid Rust name")?;

        Ok(quote! { pub const #name: #ty = #value; })
    }

    fn new(ty: Type, value: impl ToTokens) -> Self {
        Self {
            ty,
            value: value.into_token_stream(),
        }
    }

    fn integer(ty: Type, number: i64) -> Result<Self, String> {
        let literal = match ty {
            Type::U8 => u8::try_from(number).map(Literal::u8_unsuffixed),
            Type::U16 => u16::try_from(number).map(Literal::u16_unsuffixed),
            Type::U32 => u32::try_from(number).map(Literal::u32_unsuffixed),
            Type::U64 => u64::try_from(number).map(Literal::u64_unsuffixed),
            Type::Usize => usize::try_from(number).map(Literal::usize_unsuffixed),
            Type::I32 => i32::try_from(number).map(Literal::i32_unsuffixed),
            Type::I64 => Ok(Literal::i64_unsuffixed(number)),
            _ => return Err("`type` does not match `value`".to_owned()),
        };
        let literal = literal.map_err(|_| format!("{number} does not fit into {}", ty.to_token_stream()))?;

        Ok(Self::new(ty, literal))
    }

    fn array(items: &[Value]) -> Result<Self, String> {
        let items = items
            .iter()
            .map(|item| match item {
                Value::Array(fields) => Self::tuple(fields),
                _ => Self::parse(item),
            })
            .collect::<Result<Vec<_>, _>>()?;

        let Some(Self { ty, .. }) = items.first() else {
            return Err("the type of an empty array is unknown".to_owned());
        };

        if items.iter().any(|item| item.ty != *ty) {
            return Err("array items must have the same type".to_owned());
        }

        Ok(Self::slice(ty.clone(), &items))
    }

    fn tuple(fields: &[Value]) -> Result<Self, String> {
        let fields = fields.iter().map(Self::parse).collect::<Result<Vec<_>, _>>()?;
        let values = fields.iter().map(|field| &field.value);
        let value = quote! { (#(#values,)*) };

        Ok(Self::new(
            Type::Tuple(fields.into_iter().map(|field| field.ty).collect()),
            value,
        ))
    }

    fn typed(table: &Table) -> Result<Self, String> {
        let (Some(ty), Some(value), 2) = (
            table.get(Key::Type.as_ref()),
            table.get(Key::Value.as_ref()),
            table.len(),
        ) else {
            return Err("a table must hold exactly `type` and `value`".to_owned());
        };

        match (ty.as_str().ok_or("`type` must be a string")?.parse()?, value) {
            (Type::Slice(item), Value::Array(numbers)) => Self::bytes(*item, numbers),
            (ty, Value::Integer(number)) => Self::integer(ty, *number),
            _ => Err("`type` does not match `value`".to_owned()),
        }
    }

    fn bytes(item: Type, numbers: &[Value]) -> Result<Self, String> {
        let items = numbers
            .iter()
            .map(|number| {
                let number = number.as_integer().ok_or("bytes must be integers")?;

                Self::integer(item.clone(), number)
            })
            .collect::<Result<Vec<_>, String>>()?;

        Ok(Self::slice(item, &items))
    }

    fn slice(item: Type, items: &[Self]) -> Self {
        let values = items.iter().map(|item| &item.value);

        Self::new(Type::Slice(Box::new(item)), quote! { &[#(#values),*] })
    }
}
