// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use proc_macro::TokenStream;

use syn::{DeriveInput, parse_macro_input};

use crate::common::Macro;

mod c_enum;
mod c_free;
mod c_layout;
mod c_new;
mod c_struct;
mod c_try_to_rust;
mod c_validate;
mod command_state;
mod common;
mod context_value;
mod from_stage_index;
mod rust_to_c;
mod stage_key;

#[proc_macro_derive(CEnum)]
pub fn derive_c_enum(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_enum::CEnum::derive(&input)
}

#[proc_macro_derive(CFree)]
pub fn derive_c_free(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_free::CFree::derive(&input)
}

#[proc_macro_derive(CLayout, attributes(abi))]
pub fn derive_c_layout(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_layout::CLayout::derive(&input)
}

#[proc_macro_derive(CNew, attributes(out))]
pub fn derive_c_new(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_new::CNew::derive(&input)
}

#[proc_macro_derive(RustToC, attributes(out, no_struct_size))]
pub fn derive_rust_to_c(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    rust_to_c::RustToC::derive(&input)
}

#[proc_macro_derive(
    CStruct,
    attributes(abi, c, c_derive, out, optional, non_empty, bitflags, no_struct_size)
)]
pub fn derive_c_struct(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_struct::CStruct::derive(&input)
}

#[proc_macro_derive(CTryToRust, attributes(out))]
pub fn derive_c_try_to_rust(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_try_to_rust::CTryToRust::derive(&input)
}

#[proc_macro_derive(CValidate, attributes(optional, non_empty, bitflags, out))]
pub fn derive_c_validate(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    c_validate::CValidate::derive(&input)
}

#[proc_macro_derive(CommandState, attributes(command))]
pub fn derive_command_state(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    command_state::CommandState::derive(&input)
}

#[proc_macro_derive(ContextValue)]
pub fn derive_context_value(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    context_value::ContextValue::derive(&input)
}

#[proc_macro_derive(FromStageIndex)]
pub fn derive_from_stage_index(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    from_stage_index::FromStageIndex::derive(&input)
}

#[proc_macro_derive(StageKey)]
pub fn derive_stage_key(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    stage_key::StageKey::derive(&input)
}
