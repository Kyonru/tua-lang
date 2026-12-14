use crate::SourceSpan;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reference {
    pub path: PathBuf,
    pub span: SourceSpan,
    pub kind: ReferenceKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReferenceKind {
    Module,
    Asset,
    SignalEvent,
    TypeAlias,
    TypeParameter,
    Local,
    Function,
    Parameter,
    TableField,
}
