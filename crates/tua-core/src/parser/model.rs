use std::path::PathBuf;

use full_moon::tokenizer::Position;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SourcePosition {
    pub line: usize,
    pub column: usize,
}

impl SourcePosition {
    pub(crate) fn from_full_moon(position: Position) -> Self {
        Self {
            line: position.line().max(1),
            column: position.character().max(1),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SourceSpan {
    pub start: SourcePosition,
    pub end: SourcePosition,
}

impl SourceSpan {
    pub(crate) fn from_range(start: Position, end: Position) -> Self {
        Self {
            start: SourcePosition::from_full_moon(start),
            end: SourcePosition::from_full_moon(end),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ParsedSource {
    pub raw: RawParsedSource,
    pub path: PathBuf,
    pub source: String,
    pub ast: full_moon::ast::Ast,
    pub span: Option<SourceSpan>,
    pub lua_doc_annotations: Vec<LuaDocAnnotation>,
    pub lua_doc_diagnostics: Vec<crate::Diagnostic>,
}

impl ParsedSource {
    pub(crate) fn with_docs(raw: RawParsedSource, docs: LuaDocParseResult) -> Self {
        Self {
            path: raw.path.clone(),
            source: raw.source.clone(),
            ast: raw.ast.clone(),
            span: raw.span,
            lua_doc_annotations: docs.annotations,
            lua_doc_diagnostics: docs.diagnostics,
            raw,
        }
    }

    pub fn statement_count(&self) -> usize {
        self.raw.statement_count()
    }

    pub fn has_return(&self) -> bool {
        self.raw.has_return()
    }

    /// The byte offset in `source` where the chunk's closing `return` or
    /// `break` begins. Lua accepts no statement after it.
    pub fn last_statement_offset(&self) -> Option<usize> {
        use full_moon::node::Node;
        let last = self.ast.nodes().last_stmt()?;
        Some(last.start_position()?.bytes())
    }
}

#[derive(Clone, Debug)]
pub struct RawParsedSource {
    pub path: PathBuf,
    pub source: String,
    pub ast: full_moon::ast::Ast,
    pub span: Option<SourceSpan>,
}

impl RawParsedSource {
    pub fn statement_count(&self) -> usize {
        self.ast.nodes().stmts().count()
    }

    pub fn has_return(&self) -> bool {
        self.ast.nodes().last_stmt().is_some()
    }

    pub(crate) fn parser_position_for_source(
        &self,
        position: SourcePosition,
    ) -> Option<SourcePosition> {
        let line = self
            .source
            .split_inclusive('\n')
            .nth(position.line.checked_sub(1)?)?;
        let columns = line.trim_end_matches(['\r', '\n']).chars().count() + 1;
        (position.column > 0 && position.column <= columns).then_some(position)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsedLanguage {
    Lua,
    Tua,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TypeAliasId {
    pub module: PathBuf,
    pub name: String,
    pub declaration: SourceSpan,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum GenericDeclarationKind {
    Alias,
    Function,
    Class,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct GenericDeclarationId {
    pub module: PathBuf,
    pub kind: GenericDeclarationKind,
    pub name: String,
    pub declaration: SourceSpan,
}

impl From<&TypeAliasId> for GenericDeclarationId {
    fn from(alias: &TypeAliasId) -> Self {
        Self {
            module: alias.module.clone(),
            kind: GenericDeclarationKind::Alias,
            name: alias.name.clone(),
            declaration: alias.declaration,
        }
    }
}

/// A binder declared by a generic alias, function, or class.
/// The ordinal distinguishes binders even when their source spelling is equal.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct GenericParameter {
    pub id: TypeParameterId,
    pub name: String,
    pub name_span: SourceSpan,
    pub protocol_bound: Option<GenericProtocolBound>,
    pub protocol_bound_error: Option<SourceSpan>,
}

/// A single explicit nominal protocol constraint on a generic binder.
/// `name` is resolved against the module containing the binder so imports and
/// namespace aliases retain their original meaning across re-exports.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct GenericProtocolBound {
    pub name: String,
    pub span: SourceSpan,
    /// Canonical declaration identity after project resolution. The parser
    /// leaves this unset; the project type database fills it while resolving
    /// imported and re-exported generic schemes.
    pub identity: Option<(PathBuf, String)>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TypeParameterId {
    pub declaration: GenericDeclarationId,
    pub ordinal: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TuaType {
    Named(String),
    Parameter {
        id: TypeParameterId,
        name: String,
    },
    Applied {
        name: String,
        arguments: Vec<TuaType>,
        name_span: Option<SourceSpan>,
        span: Option<SourceSpan>,
    },
    StringLiteral(String),
    Union(Vec<TuaType>),
    Table(Vec<TableFieldType>),
    Array(Box<TuaType>),
    Tuple(Vec<TuaType>),
    Dictionary {
        key: Box<TuaType>,
        value: Box<TuaType>,
    },
    Function {
        parameters: Vec<FunctionTypeParameter>,
        returns: Vec<TuaType>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FunctionTypeParameter {
    pub name: Option<String>,
    pub ty: TuaType,
    pub optional: bool,
    pub variadic: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableFieldType {
    pub name: String,
    pub optional: bool,
    pub ty: TuaType,
    pub name_span: Option<SourceSpan>,
    pub span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuaDocParseOptions {
    pub diagnostics_enabled: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuaDocParseResult {
    pub annotations: Vec<LuaDocAnnotation>,
    pub diagnostics: Vec<crate::Diagnostic>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocAnnotation {
    pub kind: LuaDocAnnotationKind,
    pub raw: String,
    pub documentation: Option<String>,
    pub span: SourceSpan,
    pub tag_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuaDocAnnotationKind {
    Class(LuaDocClass),
    Field(LuaDocField),
    Alias(LuaDocAlias),
    Type(LuaDocTypeAnnotation),
    Param(LuaDocParam),
    Return(LuaDocReturn),
    Generic(LuaDocGeneric),
    Version(LuaDocVersion),
    Enum(LuaDocEnum),
    Meta(LuaDocMeta),
    Module(LuaDocModule),
    Diagnostic(LuaDocDiagnostic),
    Cast(LuaDocCast),
    As(LuaDocAs),
    Overload(LuaDocOverload),
    Vararg(LuaDocVararg),
    Deprecated(LuaDocDeprecated),
    NoDiscard(LuaDocNoDiscard),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocClass {
    pub name: String,
    pub name_span: SourceSpan,
    pub extends: Option<String>,
    pub extends_span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocField {
    pub name: String,
    pub name_span: SourceSpan,
    pub optional: bool,
    pub visibility: Option<String>,
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocAlias {
    pub name: String,
    pub name_span: SourceSpan,
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocTypeAnnotation {
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocParam {
    pub name: String,
    pub name_span: SourceSpan,
    pub optional: bool,
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocReturn {
    pub returns: Vec<LuaDocReturnType>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocReturnType {
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocGeneric {
    pub parameters: Vec<LuaDocGenericParameter>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocGenericParameter {
    pub name: String,
    pub name_span: SourceSpan,
    pub bound: Option<TuaType>,
    pub bound_span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocVersion {
    pub expression: String,
    pub expression_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocEnum {
    pub name: Option<String>,
    pub name_span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocMeta {
    pub expression: Option<String>,
    pub expression_span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocModule {
    pub module: String,
    pub module_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocDiagnostic {
    pub expression: String,
    pub expression_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocCast {
    pub expression: String,
    pub expression_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocAs {
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocOverload {
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocVararg {
    pub ty: TuaType,
    pub type_span: SourceSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocDeprecated;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaDocNoDiscard;
