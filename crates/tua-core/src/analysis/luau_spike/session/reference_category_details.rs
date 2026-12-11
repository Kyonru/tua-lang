//! Exact native reference target classification, separate from read/write
//! document highlights. Missing provenance has no guessed category.
use crate::ReferenceKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauReferenceCategory {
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

impl LuauReferenceCategory {
    pub fn to_core_kind(self) -> ReferenceKind {
        use LuauReferenceCategory::*;
        match self {
            Module => ReferenceKind::Module,
            Asset => ReferenceKind::Asset,
            SignalEvent => ReferenceKind::SignalEvent,
            TypeAlias => ReferenceKind::TypeAlias,
            TypeParameter => ReferenceKind::TypeParameter,
            Local => ReferenceKind::Local,
            Function => ReferenceKind::Function,
            Parameter => ReferenceKind::Parameter,
            TableField => ReferenceKind::TableField,
        }
    }
}
