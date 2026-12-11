//! Exact links for already-resolved upstream literal require facts.
//! Source delimiters only shrink the known AST span; no module resolution
//! or string/require extraction is repeated in the editor adapter.

use super::{LuauProjectAnalysis, LuauRequireOrigin};
use crate::source_text::SourcePositionIndex;
use crate::{ModuleLink, SourceSpan};
use std::ops::Range;
use std::path::Path;

pub(super) fn literal_interior(source: &str) -> Option<Range<usize>> {
    let bytes = source.as_bytes();
    let first = *bytes.first()?;
    if matches!(first, b'\'' | b'"') && bytes.len() >= 2 && bytes.last() == Some(&first) {
        return Some(1..bytes.len() - 1);
    }
    if first == b'[' {
        let equals = bytes[1..].iter().take_while(|byte| **byte == b'=').count();
        let delimiter = equals + 2;
        if bytes.len() >= delimiter * 2
            && bytes[equals + 1] == b'['
            && bytes[bytes.len() - delimiter] == b']'
            && bytes.last() == Some(&b']')
            && bytes[bytes.len() - delimiter + 1..bytes.len() - 1]
                .iter()
                .all(|byte| *byte == b'=')
        {
            return Some(delimiter..bytes.len() - delimiter);
        }
    }
    None
}

pub(super) fn links_for_module(
    analysis: &LuauProjectAnalysis,
    path: &Path,
    source: &str,
) -> Vec<ModuleLink> {
    // A replaced global loader is not the statically resolved stock require
    // contract. The same owned project write facts qualify runtime lowering.
    if analysis.analysis.entry != path
        || analysis.analysis.stamp.source_version(path).is_none()
        || analysis.analysis.project_global_writes.contains("require")
        || analysis.analysis.project_global_writes.contains("_G")
    {
        return Vec::new();
    }
    let index = SourcePositionIndex::new(source);
    analysis
        .requires
        .iter()
        .filter(|require| require.importer == path && require.origin == LuauRequireOrigin::Authored)
        .filter_map(|require| {
            let span = require.span.to_source_span(source)?;
            let start = index.byte(source, span.start)?;
            let end = index.byte(source, span.end)?;
            let interior = literal_interior(source.get(start..end)?)?;
            if interior.is_empty() {
                return None;
            }
            let target = if require.type_only {
                &require.module.analysis_path
            } else {
                require.module.runtime_path.as_ref()?
            };
            Some(ModuleLink {
                span: SourceSpan {
                    start: index.position(start + interior.start),
                    end: index.position(start + interior.end),
                },
                target: target.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luau_document_link_interiors_preserve_exact_authored_escapes_and_long_delimiters() {
        for (source, expected) in [
            ("\"./player\"", "./player"),
            ("'player\\x2elua'", "player\\x2elua"),
            ("[=[./player]=]", "./player"),
            ("[==[line\nnext]==]", "line\nnext"),
            ("\"🧪\"", "🧪"),
        ] {
            assert_eq!(&source[literal_interior(source).unwrap()], expected);
        }
        for source in ["x", "\"unterminated", "[=[bad]]"] {
            assert!(literal_interior(source).is_none());
        }
    }
}
