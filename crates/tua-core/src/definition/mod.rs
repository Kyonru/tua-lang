use crate::{ParsedSource, SourceSpan};
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Definition {
    pub path: PathBuf,
    pub span: SourceSpan,
    pub kind: DefinitionKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DefinitionKind {
    Module,
    Builtin,
    Asset,
    SignalEvent,
    TypeAlias,
    Local,
    Function,
    Parameter,
    TypeParameter,
    TableField,
}

pub(crate) fn source_backed_span(parsed: &ParsedSource, span: SourceSpan) -> Option<SourceSpan> {
    parsed.raw.parser_position_for_source(span.start)?;
    parsed.raw.parser_position_for_source(span.end)?;
    Some(span)
}
