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
    let start = parsed.raw.parser_position_origin(span.start)?;
    let end = parsed.raw.parser_position_origin(span.end)?;
    (!start.class_generated && !end.class_generated).then_some(SourceSpan {
        start: start.source_position,
        end: end.source_position,
    })
}
