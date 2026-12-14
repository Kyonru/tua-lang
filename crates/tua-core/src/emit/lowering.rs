use crate::SourceSpan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoweringKind {
    Source,
    DefaultParameter,
    BuiltinCall,
    Import,
    RuntimeTypeCheck,
    Class,
    ClassCall,
    CompoundAssignment,
    Sprite,
    Annotation,
    Dialogue,
    TypeErasure,
    TypeCast,
    IfExpression,
    Continue,
    ContinueLocal,
    ContinueHoist,
    Interpolation,
    NumberLiteral,
    StringEscape,
    FloorDivision,
    RuntimePrelude,
    VectorFusion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LuaLineProvenance {
    pub generated_line: usize,
    pub source_span: SourceSpan,
    pub lowering: LoweringKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaEmission {
    pub code: String,
    pub provenance: Vec<LuaLineProvenance>,
}
