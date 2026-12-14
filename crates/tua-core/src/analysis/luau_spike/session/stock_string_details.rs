//! Validate original stock string literals whose spans come from Luau.

use std::path::Path;

use serde::Deserialize;

use crate::stock_string_lints::{
    validate_lua_pattern, validate_lua_replacement, validate_printf_format,
};

use super::{
    AuthoredLines, LuauDiagnostic, LuauDiagnosticOrigin, LuauDiagnosticSeverity, LuauSpan,
};

#[derive(Debug, Deserialize)]
struct Literal {
    span: LuauSpan,
    bytes: Vec<u8>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Call {
    format: bool,
    argument: Option<Literal>,
    replacement: Option<Literal>,
}

pub(super) fn validate(calls: &[Call], lines: &AuthoredLines<'_>, source_len: usize) -> bool {
    let mut bytes = 0usize;
    calls.len() <= super::MAX_EDGES
        && calls.iter().all(|call| {
            call.argument
                .iter()
                .chain(&call.replacement)
                .all(|literal| {
                    bytes = bytes.saturating_add(literal.bytes.len());
                    bytes <= source_len && lines.contains(literal.span)
                })
        })
}

pub(super) fn diagnostics(
    path: &Path,
    calls: &[Call],
    severity: LuauDiagnosticSeverity,
) -> Vec<LuauDiagnostic> {
    let mut findings = Vec::new();
    let mut report = |literal: &Literal, label: &str, message: String| {
        findings.push(LuauDiagnostic {
            module: path.to_path_buf(),
            origin: LuauDiagnosticOrigin::Lint,
            span: literal.span,
            message: format!("invalid {label}: {message}"),
            code: Some("FormatString".to_owned()),
            severity,
            related: Vec::new(),
        });
    };
    for call in calls {
        let mut captures = None;
        if let Some(argument) = &call.argument {
            if call.format {
                if let Some(error) = validate_printf_format(&argument.bytes) {
                    report(argument, "format string", error);
                }
            } else {
                match validate_lua_pattern(&argument.bytes) {
                    Ok(count) => captures = Some(count),
                    Err(error) => report(argument, "match pattern", error),
                }
            }
        }
        if let Some(replacement) = &call.replacement {
            if let Some(error) = validate_lua_replacement(&replacement.bytes, captures) {
                report(replacement, "match replacement", error);
            }
        }
    }
    findings
}
