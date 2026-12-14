use crate::types::{FunctionParameter, FunctionType, TableField, Type};
use crate::{SourcePosition, SourceSpan};
use std::path::PathBuf;

pub(crate) const TYPE_NAME: &str = "SignalBus";

pub(crate) const CONSTRUCTOR_NAME: &str = "signal";

pub(crate) const RUNTIME_MODULE: &str = "tuasignal";

const BUILTIN_TYPE_NAMES: &[&str] = &[TYPE_NAME];

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}

pub(crate) fn signal_bus_type() -> Type {
    Type::table(method_names().into_iter().map(|name| {
        (
            name,
            TableField::required(Type::Function(method_function_type(name))),
        )
    }))
}

pub(crate) const fn detail() -> &'static str {
    "function signal(): SignalBus"
}

pub(crate) const fn documentation() -> &'static str {
    "Creates a lightweight event bus for LOVE game events and gameplay messages."
}

pub(crate) const fn signal_snippet() -> &'static str {
    "local ${1:signals} = signal()\n${1:signals}:on(\"${2:event}\", function(${3})\n  ${0}\nend)"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuasignal.lua")
}

pub(crate) fn method_names() -> Vec<&'static str> {
    vec![
        "on",
        "once",
        "declare",
        "emit",
        "off",
        "clear",
        "has",
        "listeners",
        "register",
        "remove",
        "onPattern",
        "registerPattern",
        "emitPattern",
        "offPattern",
        "removePattern",
        "clearPattern",
    ]
}

pub(crate) fn method_documentation(method: &str) -> &'static str {
    match method {
        "on" => "Register a handler for a named signal and return the handler for later removal.",
        "once" => "Register a handler that removes itself after the next matching emit.",
        "declare" => "Declare a typed event payload schema without registering runtime behavior.",
        "emit" => "Emit a named signal and pass any payload values to each handler.",
        "off" => {
            "Remove one handler from a signal, or clear the signal when no handler is provided."
        }
        "clear" => "Clear one named signal, or every signal when no name is provided.",
        "has" => "Return true when a named signal has at least one handler.",
        "listeners" => "Return a copy of handlers currently registered for a signal.",
        "register" => "Alias for on, kept for Hump-style signal familiarity.",
        "remove" => "Alias for off, kept for Hump-style signal familiarity.",
        "onPattern" => "Register a handler for existing signal names that match a Lua pattern.",
        "registerPattern" => "Alias for onPattern.",
        "emitPattern" => "Emit every existing signal whose name matches a Lua pattern.",
        "offPattern" => "Remove a handler from every signal whose name matches a Lua pattern.",
        "removePattern" => "Alias for offPattern.",
        "clearPattern" => "Clear every signal whose name matches a Lua pattern.",
        _ => "SignalBus method.",
    }
}

fn method_function_type(method: &str) -> FunctionType {
    let name = if method.ends_with("Pattern") {
        "pattern"
    } else {
        "name"
    };
    let mut parameters = vec![
        FunctionParameter::named("self", Type::alias(TYPE_NAME)),
        FunctionParameter::named(name, Type::string()),
    ];
    let (required, vararg, result) = match method {
        "on" | "once" | "register" | "onPattern" | "registerPattern" => {
            parameters.push(FunctionParameter::named("handler", Type::Any));
            (3, None, Type::Any)
        }
        "declare" => {
            parameters.push(FunctionParameter::named("handler", Type::Any));
            (2, None, Type::Any)
        }
        "off" | "remove" | "offPattern" | "removePattern" => {
            parameters.push(FunctionParameter::named("handler", Type::Any));
            (2, None, Type::nil())
        }
        "emit" | "emitPattern" => (2, Some(Type::Any), Type::nil()),
        "clear" => (1, None, Type::nil()),
        "clearPattern" => (2, None, Type::nil()),
        "has" => (2, None, Type::boolean()),
        "listeners" => (2, None, Type::empty_table()),
        _ => unreachable!("unlisted SignalBus method {method}"),
    };
    FunctionType::new_signature(parameters, required, vararg, [result])
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SignalGraphCallRole {
    Declaration,
    Listener,
    Emit,
    Cleanup,
    Query,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignalGraphParameter {
    pub name: String,
    pub type_label: String,
    /// Actual source-portable Luau annotation, when the checked type can
    /// be expressed inline in another call's scope. Legacy graph callers
    /// retain their historical type-label insertion contract.
    pub insert_type: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignalGraphCall {
    pub path: PathBuf,
    pub event: String,
    pub receiver: String,
    pub method: String,
    pub role: SignalGraphCallRole,
    pub span: SourceSpan,
    pub call_span: SourceSpan,
    pub insertion_position: SourcePosition,
    pub indentation: String,
    pub payload: Option<Vec<SignalGraphParameter>>,
    pub inferred_emit_payload: Option<Vec<SignalGraphParameter>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignalGraphEvent {
    pub id: String,
    pub name: String,
    pub bus: String,
    pub bus_path: PathBuf,
    pub resolved_payload: Option<Vec<SignalGraphParameter>>,
    pub schema_conflict: bool,
    /// Adopted listener snippets rely on the real contextual contract.
    pub adopted: bool,
    /// Lossless native Luau string literal for source insertion (including
    /// arbitrary event bytes), not a reconstructed display label.
    pub event_literal: Option<String>,
    pub calls: Vec<SignalGraphCall>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SignalGraph {
    pub events: Vec<SignalGraphEvent>,
}

pub(crate) fn is_valid_event_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| !character.is_control() && !matches!(character, '"' | '\'' | '\\'))
}
