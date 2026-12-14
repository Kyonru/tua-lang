use std::path::PathBuf;

use crate::SourceSpan;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EcsGraph {
    pub components: Vec<EcsComponent>,
    pub systems: Vec<EcsSystem>,
    pub queries: Vec<EcsQuery>,
    pub insights: Vec<EcsInsight>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcsComponent {
    pub id: String,
    pub path: PathBuf,
    pub local_name: String,
    pub runtime_name: String,
    pub fields: Vec<EcsComponentField>,
    pub span: SourceSpan,
    pub name_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcsComponentField {
    pub name: String,
    pub type_label: String,
    pub span: SourceSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EcsAccessKind {
    Filter,
    Read,
    Write,
    ReadWrite,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcsComponentUse {
    pub reference: String,
    pub component_id: Option<String>,
    pub access: EcsAccessKind,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcsSystem {
    pub id: String,
    pub path: PathBuf,
    pub name: Option<String>,
    pub components: Vec<EcsComponentUse>,
    pub span: SourceSpan,
    pub name_span: Option<SourceSpan>,
    pub callback_span: Option<SourceSpan>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EcsQueryKind {
    Standalone,
    System,
    Reader,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcsQuery {
    pub id: String,
    pub path: PathBuf,
    pub name: Option<String>,
    pub kind: EcsQueryKind,
    pub owner_system_id: Option<String>,
    pub components: Vec<EcsComponentUse>,
    pub span: SourceSpan,
    pub name_span: Option<SourceSpan>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EcsInsightKind {
    WideQueryAllocation,
    CallbackAllocation,
    ResourceConstruction,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcsInsight {
    pub id: String,
    pub kind: EcsInsightKind,
    pub title: String,
    pub message: String,
    pub path: PathBuf,
    pub span: SourceSpan,
    pub subject_id: String,
}
