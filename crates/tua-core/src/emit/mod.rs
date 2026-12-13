//! Source-backed Luau emission and independent Dialogue runtime artifacts.

#[cfg(any(test, feature = "luau-migration-spike"))]
use std::path::Path;

#[cfg(feature = "luau-migration-spike")]
pub mod adopted;
mod dialogue;
#[cfg(test)]
mod legacy;
pub(crate) mod lowering;
pub mod luau;

pub use dialogue::emit_dialogue_source;
#[cfg(feature = "luau-migration-spike")]
pub(crate) use dialogue::{emit_dialogue_document, emit_dialogue_document_with_reader};
#[cfg(test)]
pub use legacy::*;
pub use lowering::{LoweringKind, LuaEmission, LuaLineProvenance};

#[cfg(any(test, feature = "luau-migration-spike"))]
fn luacats_export_class_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("module");

    let mut output = String::new();
    let mut capitalize_next = true;

    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            if capitalize_next {
                output.extend(ch.to_uppercase());
            } else {
                output.push(ch);
            }
            capitalize_next = false;
        } else {
            capitalize_next = true;
        }
    }

    if output.is_empty() || output.starts_with(|ch: char| ch.is_ascii_digit()) {
        output.insert_str(0, "Module");
    }

    output.push_str("Exports");
    output
}

fn lua_string_literal(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);

    output.push('"');

    for character in value.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            _ => output.push(character),
        }
    }

    output.push('"');
    output
}
