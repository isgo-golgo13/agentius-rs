//! Proc-macro micro-DSL for the agent.
//!
//! - [`skill_id!`], [`agent_id!`], [`tool_name!`]: identifier literals checked
//!   while the crate compiles, so a typo is a build error, not a runtime one.
//! - [`macro@tool_meta`]: attaches a tool's name and description to its type
//!   by implementing `agent_core::ToolMeta`.
//!
//! The generated code names `::agent_core`, so a crate that uses these macros
//! depends on `agent-core` as well.

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Ident, LitStr, Token, parse_macro_input};

fn is_kebab(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let mut previous_hyphen = true;
    for byte in bytes {
        match byte {
            b'a'..=b'z' | b'0'..=b'9' => previous_hyphen = false,
            b'-' if !previous_hyphen => previous_hyphen = true,
            _ => return false,
        }
    }
    !previous_hyphen
}

fn is_tool_name(value: &str) -> bool {
    let bytes = value.as_bytes();
    let Some(first) = bytes.first() else {
        return false;
    };
    bytes.len() <= 64
        && first.is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

fn checked_literal(
    input: TokenStream,
    type_name: &str,
    check: fn(&str) -> bool,
    rule: &str,
) -> TokenStream {
    let literal = parse_macro_input!(input as LitStr);
    let value = literal.value();
    if !check(&value) {
        let message = format!("`{value}` is not a valid {type_name}: {rule}");
        return syn::Error::new(literal.span(), message)
            .to_compile_error()
            .into();
    }
    let type_ident = Ident::new(type_name, Span::call_site());
    quote! { ::agent_core::ids::#type_ident::from_validated(#literal) }.into()
}

const KEBAB_RULE: &str = "use lower-case letters, digits and single hyphens";
const TOOL_RULE: &str = "use lower-case letters, digits and underscores, starting with a letter";

/// A `SkillId` literal, validated at compile time: `skill_id!("triage")`.
#[proc_macro]
pub fn skill_id(input: TokenStream) -> TokenStream {
    checked_literal(input, "SkillId", is_kebab, KEBAB_RULE)
}

/// An `AgentId` literal, validated at compile time: `agent_id!("agentius")`.
#[proc_macro]
pub fn agent_id(input: TokenStream) -> TokenStream {
    checked_literal(input, "AgentId", is_kebab, KEBAB_RULE)
}

/// A `ToolName` literal, validated at compile time: `tool_name!("clock_now")`.
#[proc_macro]
pub fn tool_name(input: TokenStream) -> TokenStream {
    checked_literal(input, "ToolName", is_tool_name, TOOL_RULE)
}

struct ToolMetaArgs {
    name: LitStr,
    description: LitStr,
}

impl Parse for ToolMetaArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut name: Option<LitStr> = None;
        let mut description: Option<LitStr> = None;
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let value: LitStr = input.parse()?;
            if key == "name" {
                name = Some(value);
            } else if key == "description" {
                description = Some(value);
            } else {
                return Err(syn::Error::new(
                    key.span(),
                    "unknown key: expected `name` or `description`",
                ));
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        let name = name.ok_or_else(|| input.error("missing `name = \"...\"`"))?;
        let description =
            description.ok_or_else(|| input.error("missing `description = \"...\"`"))?;
        Ok(Self { name, description })
    }
}

/// Attach tool metadata to a type.
///
/// ```ignore
/// #[tool_meta(name = "clock_now", description = "Read the current UTC time.")]
/// pub struct ClockNow;
/// ```
///
/// The name is validated at compile time and the description must not be
/// empty. The attribute implements `agent_core::ToolMeta` for the type.
#[proc_macro_attribute]
pub fn tool_meta(args: TokenStream, item: TokenStream) -> TokenStream {
    let args = parse_macro_input!(args as ToolMetaArgs);
    let item = parse_macro_input!(item as DeriveInput);

    let name_value = args.name.value();
    if !is_tool_name(&name_value) {
        let message = format!("`{name_value}` is not a valid tool name: {TOOL_RULE}");
        return syn::Error::new(args.name.span(), message)
            .to_compile_error()
            .into();
    }
    if args.description.value().trim().is_empty() {
        return syn::Error::new(args.description.span(), "the description must not be empty")
            .to_compile_error()
            .into();
    }

    let ident = &item.ident;
    let (impl_generics, type_generics, where_clause) = item.generics.split_for_impl();
    let name = &args.name;
    let description = &args.description;

    quote! {
        #item

        impl #impl_generics ::agent_core::ToolMeta for #ident #type_generics #where_clause {
            const NAME: &'static str = #name;
            const DESCRIPTION: &'static str = #description;
        }
    }
    .into()
}
