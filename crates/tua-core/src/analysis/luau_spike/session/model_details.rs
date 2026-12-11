//! Owned upstream scope and exported interface facts for explicit API queries.
use super::{transport, LuauDocumentSymbol, LuauError, LuauSpan, MAX_LABEL_BYTES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauModelExportCoverage {
    Record,
    RecordWithDynamicIndex,
    Value,
    Cancelled,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauModelBinding {
    pub name: String,
    pub span: LuauSpan,
    #[serde(rename = "type")]
    pub ty: String,
    pub truncated: bool,
    pub invalid: bool,
    pub recursive: bool,
}

pub(super) fn validate_model_facts(
    bindings: &[LuauModelBinding],
    exports: &[String],
    type_exports: &[String],
    coverage: LuauModelExportCoverage,
    authored_bindings: bool,
    symbols: &[LuauDocumentSymbol],
    source: &str,
    expected_authored: bool,
) -> Result<(), LuauError> {
    use super::super::AuthoredLines;
    use super::validate_document_symbols;
    if bindings.len() > 4096
        || exports.len().saturating_add(type_exports.len()) > 4096
        || authored_bindings != expected_authored
        || (!authored_bindings && (!bindings.is_empty() || !symbols.is_empty()))
        || coverage == LuauModelExportCoverage::Cancelled
    {
        return Err(transport("Invalid native model facts bound or source role"));
    }
    let lines = AuthoredLines::new(source);
    let mut spans = BTreeSet::new();
    for binding in bindings {
        if binding.name.is_empty()
            || binding.name.len() > MAX_LABEL_BYTES
            || binding.ty.is_empty()
            || binding.ty.len() > MAX_LABEL_BYTES
            || binding.span.start.0 != binding.span.end.0
            || !lines.contains(binding.span)
            || !spans.insert(binding.span)
            || lines.0.get(binding.span.start.0 as usize).and_then(|line| {
                line.get(binding.span.start.1 as usize..binding.span.end.1 as usize)
            }) != Some(binding.name.as_str())
        {
            return Err(transport("Invalid authored upstream binding fact"));
        }
    }
    for names in [exports, type_exports] {
        if names.iter().any(|name| name.len() > MAX_LABEL_BYTES)
            || names.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(transport("Invalid upstream export names"));
        }
    }
    validate_document_symbols(symbols, source)
}
