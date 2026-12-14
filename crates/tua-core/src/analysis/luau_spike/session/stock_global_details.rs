//! Stock global write guidance from upstream lexical assignment targets.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use crate::lua::{
    is_protected_tua_global, protected_global_write_message, unscoped_global_write_message,
};

use super::{
    AuthoredLines, LuauBytePosition, LuauDiagnostic, LuauDiagnosticOrigin, LuauDiagnosticPolicy,
    LuauDiagnosticSeverity, LuauSpan,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Write {
    name: String,
    span: LuauSpan,
    module_scope: bool,
}

pub(super) fn validate(writes: &[Write], lines: &AuthoredLines<'_>) -> bool {
    writes.len() <= super::MAX_EDGES
        && writes.iter().all(|write| {
            write.span.start.0 == write.span.end.0
                && !write.name.is_empty()
                && lines.0.get(write.span.start.0 as usize).and_then(|line| {
                    line.get(write.span.start.1 as usize..write.span.end.1 as usize)
                }) == Some(write.name.as_str())
        })
}

pub(super) fn protected_write_positions(writes: &[Write]) -> BTreeSet<LuauBytePosition> {
    writes
        .iter()
        .filter(|write| is_protected_tua_global(&write.name))
        .map(|write| write.span.start)
        .collect()
}

pub(super) fn diagnostics(
    path: &Path,
    writes: &[Write],
    builtin_severity: Option<LuauDiagnosticSeverity>,
    policy: &LuauDiagnosticPolicy,
    typed: bool,
) -> Vec<LuauDiagnostic> {
    let mut seen = BTreeSet::new();
    let unscoped = policy.unscoped_global_writes && typed;
    let mut result = Vec::new();
    for write in writes {
        let name = write.name.as_str();
        let (code, severity, message) = if is_protected_tua_global(name) {
            let Some(severity) = builtin_severity else {
                continue;
            };
            (
                "BuiltinGlobalWrite",
                severity,
                protected_global_write_message(name),
            )
        } else if unscoped
            && !policy.globals.contains(name)
            && seen.insert(name)
            && write.module_scope
        {
            (
                "TuaUnscopedGlobalWrite",
                LuauDiagnosticSeverity::Warning,
                unscoped_global_write_message(name),
            )
        } else {
            continue;
        };
        result.push(LuauDiagnostic {
            module: path.to_path_buf(),
            origin: LuauDiagnosticOrigin::Lint,
            span: write.span,
            message,
            code: Some(code.to_owned()),
            severity,
            related: Vec::new(),
        });
    }
    result
}
