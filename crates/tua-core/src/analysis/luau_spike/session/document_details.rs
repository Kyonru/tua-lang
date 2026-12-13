//! Owned upstream document structure and actual inferred inlay hints.
//! Shared by retained editor queries and the incremental AST scan cache.

use super::{transport, AuthoredLines, LuauBytePosition, LuauError, LuauSpan};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const MAX_DOCUMENT_ELEMENTS: usize = 4096;
const MAX_SYMBOL_DEPTH: usize = 48;
const MAX_LABEL_BYTES: usize = 8192;
const MAX_OUTLINE_DETAIL_BYTES: usize = 1032;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauDocumentSymbolKind {
    Variable,
    Function,
    Method,
    TypeAlias,
    Field,
    Parameter,
    ExportTable,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauDocumentSymbol {
    pub name: String,
    pub kind: LuauDocumentSymbolKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub range: LuauSpan,
    pub selection_range: LuauSpan,
    pub children: Vec<LuauDocumentSymbol>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauSymbolsStatus {
    Checked,
    Unqualified,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauFoldingKind {
    Comment,
    Region,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauFoldingRange {
    pub span: LuauSpan,
    pub kind: Option<LuauFoldingKind>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauInlayKind {
    Type,
    Parameter,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauInlayHint {
    pub position: LuauBytePosition,
    pub label: String,
    pub kind: LuauInlayKind,
}

pub(super) mod serde_symbols_arc {
    use super::LuauDocumentSymbol;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(
        value: &Arc<Vec<LuauDocumentSymbol>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.as_ref().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Arc<Vec<LuauDocumentSymbol>>, D::Error> {
        Vec::<LuauDocumentSymbol>::deserialize(deserializer).map(Arc::new)
    }
}

fn nonempty_span(lines: &AuthoredLines<'_>, span: LuauSpan) -> bool {
    span.start < span.end && lines.contains(span)
}

fn encloses(outer: LuauSpan, inner: LuauSpan) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn valid_label(label: &str) -> bool {
    !label.is_empty() && label.len() <= MAX_LABEL_BYTES
}

pub(super) fn validate_document_symbols(
    symbols: &[LuauDocumentSymbol],
    source: &str,
) -> Result<(), LuauError> {
    fn visit(
        symbols: &[LuauDocumentSymbol],
        lines: &AuthoredLines<'_>,
        parent: Option<LuauSpan>,
        depth: usize,
        count: &mut usize,
    ) -> Result<(), LuauError> {
        if depth > MAX_SYMBOL_DEPTH {
            return Err(transport("native document symbol nesting exceeds bound"));
        }
        for symbol in symbols {
            *count = count.saturating_add(1);
            if *count > MAX_DOCUMENT_ELEMENTS
                || !valid_label(&symbol.name)
                || symbol.detail.as_ref().is_some_and(|detail| {
                    detail.is_empty() || detail.len() > MAX_OUTLINE_DETAIL_BYTES
                })
                || !nonempty_span(lines, symbol.range)
                || !nonempty_span(lines, symbol.selection_range)
                || !encloses(symbol.range, symbol.selection_range)
                || parent.is_some_and(|parent| !encloses(parent, symbol.range))
            {
                return Err(transport("invalid native document symbol range/name"));
            }
            if !symbol.children.is_empty() {
                visit(
                    &symbol.children,
                    lines,
                    Some(symbol.range),
                    depth + 1,
                    count,
                )?;
            }
        }
        Ok(())
    }
    visit(symbols, &AuthoredLines::new(source), None, 0, &mut 0)
}

pub(super) fn validate_scan_symbols(
    symbols: &[LuauDocumentSymbol],
    status: Option<LuauSymbolsStatus>,
    message: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    match status {
        Some(LuauSymbolsStatus::Checked) if message.is_none() => {
            validate_document_symbols(symbols, source)
        }
        Some(LuauSymbolsStatus::Unqualified)
            if symbols.is_empty() && message.is_some_and(valid_label) =>
        {
            Ok(())
        }
        None if symbols.is_empty() && message.is_none() => Ok(()),
        _ => Err(transport(
            "inconsistent native structural-symbol scan status",
        )),
    }
}

pub(super) fn validate_folding_ranges(
    ranges: &[LuauFoldingRange],
    source: &str,
) -> Result<(), LuauError> {
    let lines = AuthoredLines::new(source);
    if ranges.len() > MAX_DOCUMENT_ELEMENTS
        || ranges.iter().any(|range| {
            range.span.start.0 >= range.span.end.0 || !nonempty_span(&lines, range.span)
        })
    {
        return Err(transport("invalid native folding range"));
    }
    Ok(())
}

pub(super) fn validate_selection_ranges(
    ranges: &[LuauSpan],
    cursor: LuauBytePosition,
    source: &str,
) -> Result<(), LuauError> {
    let lines = AuthoredLines::new(source);
    if ranges.len() > 256
        || ranges.iter().any(|range| {
            !nonempty_span(&lines, *range) || !(range.start <= cursor && cursor <= range.end)
        })
        || ranges
            .windows(2)
            .any(|pair| pair[0] == pair[1] || !encloses(pair[1], pair[0]))
    {
        return Err(transport("invalid native selection ancestry"));
    }
    Ok(())
}

pub(super) fn validate_inlay_hints(
    hints: &[LuauInlayHint],
    requested: Option<LuauSpan>,
    source: &str,
) -> Result<(), LuauError> {
    let lines = AuthoredLines::new(source);
    if hints.len() > MAX_DOCUMENT_ELEMENTS
        || hints.iter().any(|hint| {
            !valid_label(&hint.label)
                || lines.position(hint.position).is_none()
                || requested
                    .is_some_and(|range| hint.position < range.start || range.end < hint.position)
        })
    {
        return Err(transport("invalid native inlay hint"));
    }
    Ok(())
}

/// Conservative retained-memory estimate for one checked outline. Count
/// actual owned name bytes and nested records; cached Arc clones share it.
pub(super) fn symbol_cache_weight(symbols: &[LuauDocumentSymbol]) -> usize {
    symbols.iter().fold(0usize, |weight, symbol| {
        weight
            .saturating_add(std::mem::size_of::<LuauDocumentSymbol>())
            .saturating_add(symbol.name.capacity())
            .saturating_add(symbol_cache_weight(&symbol.children))
    })
}

/// Cached symbol facts may be shared across immutable worker snapshots
/// without copying every child symbol after an unrelated edit.
pub type LuauDocumentSymbols = Arc<Vec<LuauDocumentSymbol>>;

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: (u32, u32), end: (u32, u32)) -> LuauSpan {
        LuauSpan {
            start: LuauBytePosition(start.0, start.1),
            end: LuauBytePosition(end.0, end.1),
        }
    }

    #[test]
    fn luau_editor_document_validation_rejects_invalid_utf8_and_hierarchy() {
        let source = "-- 🧪\r\nlocal x = 1\r\n";
        let mut symbols = vec![LuauDocumentSymbol {
            name: "x".into(),
            kind: LuauDocumentSymbolKind::Variable,
            detail: None,
            range: span((1, 0), (1, 11)),
            selection_range: span((1, 6), (1, 7)),
            children: vec![],
        }];
        assert!(validate_document_symbols(&symbols, source).is_ok());
        symbols[0].selection_range = span((0, 4), (0, 5));
        assert!(validate_document_symbols(&symbols, source).is_err());
        assert!(validate_inlay_hints(
            &[LuauInlayHint {
                position: LuauBytePosition(0, 4),
                label: ": number".into(),
                kind: LuauInlayKind::Type,
            }],
            None,
            source,
        )
        .is_err());
        assert!(validate_selection_ranges(
            &[span((1, 6), (1, 7)), span((1, 0), (1, 11))],
            LuauBytePosition(1, 6),
            source,
        )
        .is_ok());
        assert!(validate_selection_ranges(
            &[span((1, 0), (1, 11)), span((1, 6), (1, 7))],
            LuauBytePosition(1, 6),
            source,
        )
        .is_err());
    }
}
