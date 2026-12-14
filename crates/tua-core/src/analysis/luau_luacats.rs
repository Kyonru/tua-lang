//! Source-backed LuaCATS interfaces for the Luau analyzer.
//!
//! This boundary deliberately consumes the existing LuaJIT AST and LuaDoc
//! annotation model, not the legacy type environment. It describes the
//! statically visible return contract of a module; ordinary Lua body
//! inference belongs to upstream Luau. Generated interface text is never
//! passed to runtime emission or loaded/executed.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use full_moon::ast::{self, Block, Expression, Field, LastStmt, Parameter, Stmt};
use full_moon::node::Node;
use full_moon::tokenizer::TokenType;
use full_moon::visitors::Visitor;

use crate::ast_utils::{plain_field_chain_from_expression, plain_field_chain_from_var, token_text};
use crate::project_model::LuaVersion;
use crate::{
    Diagnostic, LuaDocAnnotation, LuaDocAnnotationKind, LuaDocParseOptions, ParsedSource,
    ProjectTypeLibrary, ResolvedLuauModule, SourceSpan, TuaType,
};

const GENERATED_PREFIX: &str = "__TuaLuaCats";
const MAX_FACTS: usize = 16_384;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReturnInference {
    StaticInterface,
    AuthoredBody,
}

/// Byte ranges in the original, immutable UTF-8 source (including any BOM)
/// and the generated analysis text. Neither range is an LSP position.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaCatsOrigin {
    pub kind: LuaCatsOriginKind,
    pub name: String,
    pub source: Range<usize>,
    pub projected: Range<usize>,
    pub documentation: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LuaCatsOriginKind {
    Require,
    Alias,
    Class,
    Parent,
    Field,
    Function,
    Receiver,
    Parameter,
    Return,
    Overload,
    Type,
    Generic,
    DynamicBoundary,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaCatsDeclarationMapping {
    pub declaration_path: PathBuf,
    pub library_root: PathBuf,
    pub declaration_prefix: String,
    pub runtime_prefix: String,
    pub meta_name: String,
    pub meta_source: Range<usize>,
    pub runtime_key: String,
}

pub struct LuaCatsInput<'a> {
    /// The canonical module resolution from the shared project model.
    pub module: &'a ResolvedLuauModule,
    /// Actual source supplying the interface (runtime Lua or mapped
    /// declaration). This need not be the paired runtime path.
    pub declaration_path: &'a Path,
    pub source: &'a str,
    pub library: Option<&'a ProjectTypeLibrary>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuaCatsProjection {
    pub module: ResolvedLuauModule,
    pub declaration_path: PathBuf,
    pub mapping: Option<LuaCatsDeclarationMapping>,
    pub analysis_source: String,
    pub origins: Vec<LuaCatsOrigin>,
    pub annotations: Vec<LuaDocAnnotation>,
    pub annotation_diagnostics: Vec<Diagnostic>,
    #[cfg(feature = "luau-migration-spike")]
    pub(crate) requires: Vec<super::luau_spike::LuauProjectedRequire>,
    pub(crate) body_insertions: Arc<Vec<LuauGeneratedDataInsertion>>,
}

impl LuaCatsProjection {
    /// Return the smallest source-backed origin containing this projected
    /// span. A synthetic glue token has no independently authored origin.
    pub fn origin_for(&self, span: Range<usize>) -> Option<&LuaCatsOrigin> {
        self.origins
            .iter()
            .filter(|origin| {
                origin.projected.start <= span.start
                    && span.end <= origin.projected.end
                    && span.start <= span.end
            })
            .min_by_key(|origin| origin.projected.len())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuaCatsIssue {
    /// No annotation contract. Let upstream analyze compatible ordinary Lua.
    NoContract,
    Parse(Vec<Diagnostic>),
    InvalidMapping {
        path: PathBuf,
        source: Option<Range<usize>>,
        reason: String,
    },
    /// A known LuaCATS contract or returned shape which this interface
    /// mechanism cannot faithfully represent. Never replace it with any.
    Unsupported {
        path: PathBuf,
        source: Option<Range<usize>>,
        reason: String,
    },
}

struct SourceCoordinates<'a> {
    text: &'a str,
    line_starts: Vec<usize>,
    bom: usize,
}

impl<'a> SourceCoordinates<'a> {
    fn new(source: &'a str) -> Self {
        let (text, bom) = source
            .strip_prefix('\u{feff}')
            .map_or((source, 0), |text| (text, 3));
        let line_starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(index, _)| index + 1))
            .collect();
        Self {
            text,
            line_starts,
            bom,
        }
    }

    // LuaDoc's existing parser records 1-based UTF-8 byte columns. full_moon
    // nodes instead provide actual absolute byte offsets via Position.bytes.
    fn annotation(&self, span: SourceSpan) -> Option<Range<usize>> {
        let offset = |position: crate::SourcePosition| {
            let start = *self.line_starts.get(position.line.checked_sub(1)?)?;
            let index = start.checked_add(position.column.checked_sub(1)?)?;
            let next = self
                .line_starts
                .get(position.line)
                .copied()
                .unwrap_or(self.text.len());
            (index <= next && self.text.is_char_boundary(index)).then_some(index)
        };
        self.checked(offset(span.start)?..offset(span.end)?)
    }

    fn node(&self, node: &impl Node) -> Option<Range<usize>> {
        let (start, end) = node.range()?;
        self.checked(start.bytes()..end.bytes())
    }

    fn checked(&self, range: Range<usize>) -> Option<Range<usize>> {
        self.text.get(range.clone())?;
        Some(range.start + self.bom..range.end + self.bom)
    }
}

fn mapping_from_annotations(
    path: &Path,
    source: &str,
    annotations: &[LuaDocAnnotation],
    library: &ProjectTypeLibrary,
) -> Result<LuaCatsDeclarationMapping, LuaCatsIssue> {
    let path = crate::vfs::normalize_path(path);
    let invalid = |source, reason: &str| LuaCatsIssue::InvalidMapping {
        path: path.clone(),
        source,
        reason: reason.into(),
    };
    if !path.starts_with(library.root()) {
        return Err(invalid(
            None,
            "declaration is outside its configured library root",
        ));
    }
    let coordinates = SourceCoordinates::new(source);
    let mut declarations = annotations.iter().filter_map(|annotation| {
        let LuaDocAnnotationKind::Meta(meta) = &annotation.kind else {
            return None;
        };
        Some((meta.expression.as_deref()?, meta.expression_span?))
    });
    let Some((meta, span)) = declarations.next() else {
        return Err(LuaCatsIssue::NoContract);
    };
    let anchor = coordinates.annotation(span);
    if declarations.next().is_some() {
        return Err(invalid(anchor, "duplicate LuaCATS module identity"));
    }
    let meta = meta.trim();
    let meta = meta
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| {
            meta.strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
        })
        .unwrap_or(meta);
    let prefix = library.declaration_prefix();
    let suffix = meta
        .strip_prefix(prefix)
        .filter(|suffix| suffix.is_empty() || suffix.starts_with('.'))
        .ok_or_else(|| {
            invalid(
                anchor.clone(),
                "LuaCATS @meta does not match the declaration prefix",
            )
        })?;
    if meta.is_empty()
        || prefix.is_empty()
        || meta.split('.').any(str::is_empty)
        || meta.contains(['/', '\\', '\0'])
        || meta.chars().any(|ch| ch.is_whitespace() || ch.is_control())
        || library.runtime_prefix().is_empty()
        || library
            .runtime_prefix()
            .split(['.', '/'])
            .any(str::is_empty)
    {
        return Err(invalid(anchor, "invalid static LuaCATS module identity"));
    }
    Ok(LuaCatsDeclarationMapping {
        declaration_path: path.clone(),
        library_root: library.root().to_path_buf(),
        declaration_prefix: prefix.into(),
        runtime_prefix: library.runtime_prefix().into(),
        meta_name: meta.into(),
        meta_source: anchor.ok_or_else(|| invalid(None, "invalid @meta source range"))?,
        runtime_key: format!("{}{suffix}", library.runtime_prefix()),
    })
}

/// Discover the declaration identity before resolving a require. This uses
/// the existing annotation parser alone, no filesystem access, evaluation,
/// or legacy inference. The caller can detect duplicate returned keys.
pub fn luacats_declared_module_key(
    declaration_path: &Path,
    source: &str,
    library: &ProjectTypeLibrary,
) -> Result<LuaCatsDeclarationMapping, LuaCatsIssue> {
    let coordinates = SourceCoordinates::new(source);
    let parsed = crate::parse_lua_doc_annotations_with_options(
        declaration_path,
        coordinates.text,
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );
    mapping_from_annotations(declaration_path, source, &parsed.annotations, library)
}

#[derive(Clone)]
struct TypeContract {
    ty: TuaType,
    source: Range<usize>,
    documentation: Option<String>,
    guidance: FunctionGuidance,
}

#[derive(Clone)]
struct ParameterContract {
    name: String,
    source: Range<usize>,
    ty: TypeContract,
    optional: bool,
    variadic: bool,
    receiver: bool,
    dynamic: bool,
}

#[derive(Clone)]
struct FunctionContract {
    source: Range<usize>,
    documentation: Option<String>,
    generics: Vec<(String, Range<usize>)>,
    params: Vec<ParameterContract>,
    returns: Vec<TypeContract>,
    receiver: Option<String>,
    overload: bool,
    guidance: FunctionGuidance,
}

#[derive(Clone, Default)]
struct FunctionGuidance {
    must_use: bool,
    deprecated: Option<String>,
}

impl FunctionGuidance {
    fn from_annotations(docs: &[&LuaDocAnnotation]) -> Self {
        let mut guidance = Self::default();
        for annotation in docs {
            match &annotation.kind {
                LuaDocAnnotationKind::NoDiscard(_) => guidance.must_use = true,
                LuaDocAnnotationKind::Deprecated(_) => {
                    guidance.deprecated =
                        Some(annotation.documentation.clone().unwrap_or_default());
                }
                _ => {}
            }
        }
        guidance
    }
}

#[derive(Clone)]
enum Value {
    Types(Vec<TypeContract>),
    Record(usize),
    Function(Vec<FunctionContract>),
    Unknown {
        source: Option<Range<usize>>,
        reason: String,
    },
}

#[derive(Clone)]
struct Property {
    origin: Range<usize>,
    value: Value,
    optional: bool,
    explicit: bool,
    documentation: Option<String>,
}

struct Record {
    name: String,
    exported: bool,
    origin: Range<usize>,
    documentation: Option<String>,
    parent: Option<TypeContract>,
    fields: BTreeMap<String, Property>,
    dynamic: Option<Range<usize>>,
}

struct Alias {
    name: String,
    name_source: Range<usize>,
    ty: TypeContract,
}

struct ImportedNamespace {
    literal: String,
    #[cfg(feature = "luau-migration-spike")]
    literal_source: Range<usize>,
    call_source: Range<usize>,
    visible: usize,
    generated_name: String,
}

fn imported_namespaces(extractor: &Extractor<'_>) -> BTreeMap<String, ImportedNamespace> {
    let block = extractor.parsed.ast.nodes();
    let candidates = block
        .stmts()
        .filter_map(|statement| {
            let Stmt::LocalAssignment(assignment) = statement else {
                return None;
            };
            let Expression::FunctionCall(call) = assignment.expressions().iter().next()? else {
                return None;
            };
            let ast::Prefix::Name(callee) = call.prefix() else {
                return None;
            };
            if token_text(callee) != "require"
                || assignment.names().iter().count() != 1
                || assignment.expressions().iter().count() != 1
                || call.suffixes().count() != 1
            {
                return None;
            }
            let arguments = crate::ast_utils::anonymous_suffix_arguments(call.suffixes().next()?)?;
            let token = match arguments {
                ast::FunctionArgs::String(token) => token,
                ast::FunctionArgs::Parentheses { arguments, .. } if arguments.len() == 1 => {
                    let Expression::String(token) = arguments.iter().next()? else {
                        return None;
                    };
                    token
                }
                _ => return None,
            };
            Some((assignment, call, token))
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return BTreeMap::new();
    }
    let scope = crate::scope::stock_lua_scope_map(extractor.parsed);
    if scope.has_global_write("require") || scope.has_global_write("_G") {
        return BTreeMap::new();
    }
    let assigned = block
        .stmts()
        .flat_map(assigned_roots)
        .collect::<BTreeSet<_>>();
    let mut declarations = BTreeMap::<&str, usize>::new();
    for declaration in scope.declarations() {
        if declaration.kind != crate::scope::ScopeDeclarationKind::TableField {
            *declarations.entry(&declaration.name).or_default() += 1;
        }
    }
    candidates
        .into_iter()
        .enumerate()
        .filter_map(|(index, (assignment, call, token))| {
            let name = token_text(assignment.names().iter().next()?);
            if declarations.get(name.as_str()) != Some(&1)
                || assigned.contains(&name)
                || !crate::asset::loader_binding_is_builtin(&scope, call)
            {
                return None;
            }
            let literal = crate::asset::string_literal_value(token)?;
            if !super::valid_luau_analysis_id(&literal) {
                return None;
            }
            Some((
                name,
                ImportedNamespace {
                    literal,
                    #[cfg(feature = "luau-migration-spike")]
                    literal_source: extractor.coordinates.node(token)?,
                    call_source: extractor.coordinates.node(call)?,
                    visible: extractor.coordinates.node(assignment)?.end,
                    generated_name: format!("{GENERATED_PREFIX}Import{index}"),
                },
            ))
        })
        .collect()
}

struct Extractor<'a> {
    parsed: &'a ParsedSource,
    coordinates: SourceCoordinates<'a>,
    aliases: Vec<Alias>,
    classes: BTreeMap<String, usize>,
    records: Vec<Record>,
    locals: BTreeMap<String, Value>,
    explicit_types: BTreeSet<String>,
    lua_version: LuaVersion,
    facts: usize,
}

fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !matches!(
            name,
            "and"
                | "break"
                | "do"
                | "else"
                | "elseif"
                | "end"
                | "false"
                | "for"
                | "function"
                | "if"
                | "in"
                | "local"
                | "nil"
                | "not"
                | "or"
                | "repeat"
                | "return"
                | "then"
                | "true"
                | "until"
                | "while"
        )
}

fn string_literal(value: &str) -> String {
    let mut output = String::from("\"");
    for byte in value.bytes() {
        match byte {
            b'"' => output.push_str("\\\""),
            b'\\' => output.push_str("\\\\"),
            b' '..=b'~' => output.push(char::from(byte)),
            _ => {
                use std::fmt::Write;
                write!(output, "\\{byte:03}").expect("write to string");
            }
        }
    }
    output.push('"');
    output
}

impl<'a> Extractor<'a> {
    fn new(parsed: &'a ParsedSource, original: &'a str) -> Self {
        Self {
            parsed,
            coordinates: SourceCoordinates::new(original),
            aliases: Vec::new(),
            classes: BTreeMap::new(),
            records: Vec::new(),
            locals: BTreeMap::new(),
            explicit_types: BTreeSet::new(),
            lua_version: LuaVersion::Lua51,
            facts: 0,
        }
    }

    fn unsupported(&self, source: Option<Range<usize>>, reason: impl Into<String>) -> LuaCatsIssue {
        LuaCatsIssue::Unsupported {
            path: self.parsed.path.clone(),
            source,
            reason: reason.into(),
        }
    }

    fn tag_range(&self, span: SourceSpan) -> Result<Range<usize>, LuaCatsIssue> {
        self.coordinates
            .annotation(span)
            .ok_or_else(|| self.unsupported(None, "invalid LuaCATS annotation source range"))
    }

    fn range(&self, node: &impl Node) -> Result<Range<usize>, LuaCatsIssue> {
        self.coordinates
            .node(node)
            .ok_or_else(|| self.unsupported(None, "invalid Lua AST source range"))
    }

    fn count(&mut self) -> Result<(), LuaCatsIssue> {
        self.facts += 1;
        if self.facts > MAX_FACTS {
            return Err(self.unsupported(None, "LuaCATS interface exceeds fact bound"));
        }
        Ok(())
    }

    fn unknown(&self, node: &impl Node, reason: impl Into<String>) -> Value {
        Value::Unknown {
            source: self.coordinates.node(node),
            reason: reason.into(),
        }
    }

    fn type_contract(
        &self,
        ty: &TuaType,
        span: SourceSpan,
        documentation: Option<String>,
    ) -> Result<TypeContract, LuaCatsIssue> {
        Ok(TypeContract {
            ty: ty.clone(),
            source: self.tag_range(span)?,
            documentation,
            guidance: FunctionGuidance::default(),
        })
    }

    // Same source-backed attachment rule as Tua's existing LuaDoc boundary:
    // adjacent doc-comment lines (including prose/blank lines) preceding the
    // statement; stop at the first unrelated code or ordinary comment.
    fn leading(&self, node: &impl Node) -> Vec<&'a LuaDocAnnotation> {
        let Some(position) = node.start_position() else {
            return Vec::new();
        };
        let line = position.line();
        let mut first = line;
        for index in (1..line).rev() {
            let Some(start) = self.coordinates.line_starts.get(index - 1).copied() else {
                break;
            };
            let end = self
                .coordinates
                .line_starts
                .get(index)
                .copied()
                .unwrap_or(self.coordinates.text.len());
            let text = self.coordinates.text[start..end].trim();
            if text.is_empty() {
                continue;
            }
            if text.starts_with("---") {
                first = index;
            } else {
                break;
            }
        }
        self.parsed
            .lua_doc_annotations
            .iter()
            .filter(|annotation| {
                annotation.span.start.line >= first && annotation.span.end.line < line
            })
            .collect()
    }

    fn prose_documentation(&self, node: &impl Node) -> Option<String> {
        let line = node.start_position()?.line();
        let mut prose = Vec::new();
        for index in (1..line).rev() {
            let start = *self.coordinates.line_starts.get(index - 1)?;
            let end = self
                .coordinates
                .line_starts
                .get(index)
                .copied()
                .unwrap_or(self.coordinates.text.len());
            let text = self.coordinates.text[start..end].trim();
            if text.is_empty() {
                continue;
            }
            let Some(comment) = text.strip_prefix("---") else {
                break;
            };
            let comment = comment.trim();
            if !comment.is_empty() && !comment.starts_with(['@', '|']) {
                prose.push(comment);
            }
        }
        prose.reverse();
        (!prose.is_empty()).then(|| prose.join("\n"))
    }

    fn record(&mut self, origin: Range<usize>) -> Result<usize, LuaCatsIssue> {
        self.count()?;
        let id = self.records.len();
        self.records.push(Record {
            name: format!("{GENERATED_PREFIX}Record{id}"),
            exported: false,
            origin,
            documentation: None,
            parent: None,
            fields: BTreeMap::new(),
            dynamic: None,
        });
        Ok(id)
    }

    fn collect_declarations(&mut self) -> Result<(), LuaCatsIssue> {
        let mut current = None;
        for annotation in &self.parsed.lua_doc_annotations {
            self.count()?;
            match &annotation.kind {
                LuaDocAnnotationKind::Alias(alias) => {
                    let source = self.tag_range(alias.name_span)?;
                    self.register_type(&alias.name, source.clone())?;
                    self.aliases.push(Alias {
                        name: alias.name.clone(),
                        name_source: source,
                        ty: self.type_contract(
                            &alias.ty,
                            alias.type_span,
                            annotation.documentation.clone(),
                        )?,
                    });
                    current = None;
                }
                LuaDocAnnotationKind::Class(class) => {
                    let source = self.tag_range(class.name_span)?;
                    self.register_type(&class.name, source.clone())?;
                    let id = self.record(source)?;
                    let parent = class
                        .extends
                        .as_ref()
                        .zip(class.extends_span)
                        .map(|(parent, span)| {
                            self.type_contract(&TuaType::Named(parent.clone()), span, None)
                        })
                        .transpose()?;
                    self.records[id].name = class.name.clone();
                    self.records[id].exported = true;
                    self.records[id].documentation = annotation.documentation.clone();
                    self.records[id].parent = parent;
                    self.classes.insert(class.name.clone(), id);
                    current = Some(id);
                }
                LuaDocAnnotationKind::Field(field) => {
                    let Some(id) = current else {
                        return Err(self.unsupported(
                            Some(self.tag_range(field.name_span)?),
                            "LuaCATS @field has no enclosing class declaration",
                        ));
                    };
                    let source = self.tag_range(field.name_span)?;
                    let ty = self.type_contract(
                        &field.ty,
                        field.type_span,
                        annotation.documentation.clone(),
                    )?;
                    if let Some(previous) = self.records[id].fields.get_mut(&field.name) {
                        if let Value::Types(types) = &mut previous.value {
                            if matches!(ty.ty, TuaType::Function { .. })
                                && types
                                    .iter()
                                    .all(|ty| matches!(ty.ty, TuaType::Function { .. }))
                                && previous.optional == field.optional
                            {
                                types.push(ty);
                                continue;
                            }
                        }
                        return Err(
                            self.unsupported(Some(source), "conflicting LuaCATS class fields")
                        );
                    }
                    self.records[id].fields.insert(
                        field.name.clone(),
                        Property {
                            origin: source,
                            value: Value::Types(vec![ty]),
                            optional: field.optional,
                            explicit: true,
                            documentation: annotation.documentation.clone(),
                        },
                    );
                }
                _ => current = None,
            }
        }
        Ok(())
    }

    fn register_type(&mut self, name: &str, source: Range<usize>) -> Result<(), LuaCatsIssue> {
        if !identifier(name) || name.starts_with(GENERATED_PREFIX) {
            return Err(self.unsupported(
                Some(source),
                format!("unrepresentable LuaCATS type name {name}"),
            ));
        }
        if !self.explicit_types.insert(name.into()) {
            return Err(self.unsupported(Some(source), format!("duplicate LuaCATS type {name}")));
        }
        Ok(())
    }

    fn attached_value(
        &mut self,
        expression: Option<&Expression>,
        docs: &[&LuaDocAnnotation],
        anchor: &impl Node,
        depth: usize,
    ) -> Result<Value, LuaCatsIssue> {
        if let Some(class) = docs
            .iter()
            .rev()
            .find_map(|annotation| match &annotation.kind {
                LuaDocAnnotationKind::Class(class)
                    if self.class_attaches_to(anchor, annotation.span.end.line) =>
                {
                    Some(class)
                }
                _ => None,
            })
        {
            let id = self.classes[&class.name];
            if let Some(Expression::TableConstructor(table)) = expression {
                self.table_fields(id, table, depth + 1)?;
            }
            return Ok(Value::Record(id));
        }
        if let Some((annotation, ty)) =
            docs.iter()
                .rev()
                .find_map(|annotation| match &annotation.kind {
                    LuaDocAnnotationKind::Type(ty) => Some((*annotation, ty)),
                    _ => None,
                })
        {
            let mut contract =
                self.type_contract(&ty.ty, ty.type_span, annotation.documentation.clone())?;
            contract.guidance = FunctionGuidance::from_annotations(docs);
            return Ok(Value::Types(vec![contract]));
        }
        if let Some(expression) = expression {
            self.expression(expression, docs, depth + 1)
        } else {
            Ok(self.unknown(anchor, "uninitialized returned Lua value"))
        }
    }

    // A separately declared class schema may precede a different module
    // constructor table after a blank line (e.g. HUMP's HumpTimer instance
    // vs returned Timer.new). Class value identity cannot cross that blank.
    fn class_attaches_to(&self, node: &impl Node, class_line: usize) -> bool {
        let Some(position) = node.start_position() else {
            return false;
        };
        (class_line + 1..position.line()).all(|line| {
            let Some(&start) = self.coordinates.line_starts.get(line - 1) else {
                return false;
            };
            let end = self
                .coordinates
                .line_starts
                .get(line)
                .copied()
                .unwrap_or(self.coordinates.text.len());
            self.coordinates.text[start..end]
                .trim_start()
                .starts_with("---")
        })
    }

    fn expression(
        &mut self,
        expression: &Expression,
        docs: &[&LuaDocAnnotation],
        depth: usize,
    ) -> Result<Value, LuaCatsIssue> {
        if depth > MAX_DEPTH {
            return Err(self.unsupported(
                self.coordinates.node(expression),
                "LuaCATS interface nesting exceeds bound",
            ));
        }
        self.count()?;
        if let Some(parts) = plain_field_chain_from_expression(expression) {
            if let Some(value) = self.value_at(&parts) {
                return Ok(value);
            }
        }
        match expression {
            Expression::Parentheses { expression, .. } => {
                self.expression(expression, docs, depth + 1)
            }
            Expression::TableConstructor(table) => {
                let id = self.record(self.range(table)?)?;
                self.table_fields(id, table, depth + 1)?;
                Ok(Value::Record(id))
            }
            Expression::Function(function) => self.function(
                function.body(),
                docs,
                None,
                false,
                ReturnInference::StaticInterface,
            ),
            _ => {
                if let Some(ty) = self.literal_type(expression)? {
                    Ok(Value::Types(vec![ty]))
                } else {
                    Ok(self.unknown(
                        expression,
                        "returned Lua value has no explicit or static interface",
                    ))
                }
            }
        }
    }

    fn literal_type(&self, expression: &Expression) -> Result<Option<TypeContract>, LuaCatsIssue> {
        let Some(name) = crate::lua::scalar_literal_type(expression) else {
            return Ok(None);
        };
        if name == crate::lua::LUAJIT_CDATA_TYPE {
            if self.lua_version != LuaVersion::LuaJit {
                return Ok(None);
            }
            if self.explicit_types.contains(name) {
                return Err(self.unsupported(
                    Some(self.range(expression)?),
                    "authored LuaCATS declaration shadows the LuaJIT cdata type",
                ));
            }
        }
        Ok(Some(TypeContract {
            ty: TuaType::Named(name.into()),
            source: self.range(expression)?,
            documentation: None,
            guidance: FunctionGuidance::default(),
        }))
    }

    fn value_at(&self, parts: &[String]) -> Option<Value> {
        let (first, rest) = parts.split_first()?;
        let mut value = self.locals.get(first)?.clone();
        for name in rest {
            let Value::Record(id) = value else {
                return None;
            };
            value = self.records[id].fields.get(name)?.value.clone();
        }
        Some(value)
    }

    fn store(&mut self, parts: &[String], property: Property) {
        let Some((name, owner)) = parts.split_last() else {
            return;
        };
        if owner.is_empty() {
            self.locals.insert(name.clone(), property.value);
        } else if let Some(Value::Record(id)) = self.value_at(owner) {
            self.store_field(id, name.clone(), property);
        } else if let Some(Value::Record(id)) = owner.first().and_then(|root| self.locals.get(root))
        {
            // The nested owner is not statically resolved. Do not silently
            // discard a known authored member from a returned module.
            self.records[*id].dynamic = Some(property.origin);
        }
    }

    fn store_field(&mut self, id: usize, name: String, property: Property) {
        if self.records[id]
            .fields
            .get(&name)
            .is_some_and(|field| field.explicit)
        {
            // An explicit @field is authoritative for the interface. Its
            // implementation assignment does not invent an extra overload.
            return;
        }
        self.records[id].fields.insert(name, property);
    }

    fn table_fields(
        &mut self,
        id: usize,
        table: &ast::TableConstructor,
        depth: usize,
    ) -> Result<(), LuaCatsIssue> {
        self.count()?;
        if depth > MAX_DEPTH {
            return Err(self.unsupported(
                self.coordinates.node(table),
                "LuaCATS table nesting exceeds bound",
            ));
        }
        for field in table.fields().iter() {
            let (name, source, expression) = match field {
                Field::NameKey { key, value, .. } => {
                    (token_text(key), self.range(key)?, value.as_ref())
                }
                Field::ExpressionKey { key, value, .. } => {
                    let Expression::String(token) = key.as_ref() else {
                        self.records[id].dynamic = self.coordinates.node(field);
                        continue;
                    };
                    let TokenType::StringLiteral { literal, .. } = token.token().token_type()
                    else {
                        self.records[id].dynamic = self.coordinates.node(field);
                        continue;
                    };
                    let name = literal.to_string();
                    // Escaped literal keys require exact Lua byte decoding;
                    // don't mistake their raw token text for the runtime key.
                    if !identifier(&name) {
                        self.records[id].dynamic = self.coordinates.node(field);
                        continue;
                    }
                    (name, self.range(key.as_ref())?, value.as_ref())
                }
                _ => {
                    self.records[id].dynamic = self.coordinates.node(field);
                    continue;
                }
            };
            let docs = self.leading(field);
            let value = self.attached_value(Some(expression), &docs, field, depth + 1)?;
            self.store_field(
                id,
                name,
                Property {
                    origin: source,
                    value,
                    optional: false,
                    explicit: false,
                    documentation: None,
                },
            );
        }
        Ok(())
    }

    fn function(
        &self,
        body: &ast::FunctionBody,
        docs: &[&LuaDocAnnotation],
        owner: Option<usize>,
        colon: bool,
        return_inference: ReturnInference,
    ) -> Result<Value, LuaCatsIssue> {
        let source = self.range(body)?;
        let guidance = FunctionGuidance::from_annotations(docs);
        if let Some((annotation, typed)) =
            docs.iter()
                .rev()
                .find_map(|annotation| match &annotation.kind {
                    LuaDocAnnotationKind::Type(typed) => Some((*annotation, typed)),
                    _ => None,
                })
        {
            let mut contract =
                self.type_contract(&typed.ty, typed.type_span, annotation.documentation.clone())?;
            contract.guidance = guidance;
            return Ok(Value::Types(vec![contract]));
        }
        let owner_name = owner.map(|id| self.records[id].name.clone());
        if colon && owner_name.is_none() {
            return Ok(self.unknown(body, "colon method lacks a resolved receiver contract"));
        }
        let mut generics = Vec::new();
        let mut generic_names = BTreeSet::new();
        let mut params = BTreeMap::new();
        let mut returns = Vec::new();
        let mut vararg = None;
        let mut overloads = Vec::new();
        // Function body position begins at its parameter list, on the same
        // line as the declaration in ordinary documented source.
        let mut prose = self.prose_documentation(body).unwrap_or_default();
        for text in docs.iter().filter_map(|tag| {
            matches!(
                tag.kind,
                LuaDocAnnotationKind::Param(_) | LuaDocAnnotationKind::Return(_)
            )
            .then_some(tag.documentation.as_deref())
            .flatten()
        }) {
            if !prose.is_empty() {
                prose.push('\n');
            }
            prose.push_str(text);
        }
        let documentation = (!prose.is_empty()).then_some(prose);
        for annotation in docs {
            match &annotation.kind {
                LuaDocAnnotationKind::Generic(generic) => {
                    for parameter in &generic.parameters {
                        if parameter.bound.is_some()
                            || !identifier(&parameter.name)
                            || !generic_names.insert(parameter.name.clone())
                        {
                            return Ok(self.unknown(
                                body,
                                "unqualified LuaCATS bounded/duplicate generic parameter",
                            ));
                        }
                        generics
                            .push((parameter.name.clone(), self.tag_range(parameter.name_span)?));
                    }
                }
                LuaDocAnnotationKind::Param(parameter) => {
                    if params
                        .insert(parameter.name.as_str(), (*annotation, parameter))
                        .is_some()
                    {
                        return Ok(self.unknown(body, "duplicate LuaCATS parameter contract"));
                    }
                }
                LuaDocAnnotationKind::Return(returned) => {
                    for value in &returned.returns {
                        returns.push(self.type_contract(
                            &value.ty,
                            value.type_span,
                            annotation.documentation.clone(),
                        )?);
                    }
                }
                LuaDocAnnotationKind::Vararg(value) => {
                    vararg = Some(self.type_contract(
                        &value.ty,
                        value.type_span,
                        annotation.documentation.clone(),
                    )?);
                }
                LuaDocAnnotationKind::Overload(overload) => {
                    let TuaType::Function {
                        parameters,
                        returns,
                    } = &overload.ty
                    else {
                        return Ok(self.unknown(body, "LuaCATS overload is not a callable type"));
                    };
                    let anchor = self.tag_range(overload.type_span)?;
                    let mut arguments = Vec::new();
                    if colon
                        && !parameters
                            .first()
                            .is_some_and(|parameter| parameter.name.as_deref() == Some("self"))
                    {
                        arguments.push(receiver_parameter(
                            owner_name.as_deref().unwrap(),
                            anchor.clone(),
                        ));
                    }
                    arguments.extend(parameters.iter().map(|parameter| {
                        ParameterContract {
                            name: parameter
                                .name
                                .clone()
                                .filter(|name| name != "...")
                                .unwrap_or_default(),
                            source: anchor.clone(),
                            ty: TypeContract {
                                ty: parameter.ty.clone(),
                                source: anchor.clone(),
                                documentation: annotation.documentation.clone(),
                                guidance: FunctionGuidance::default(),
                            },
                            optional: parameter.optional,
                            variadic: parameter.variadic,
                            receiver: owner.is_some() && parameter.name.as_deref() == Some("self"),
                            dynamic: false,
                        }
                    }));
                    overloads.push(FunctionContract {
                        source: anchor.clone(),
                        documentation: annotation
                            .documentation
                            .clone()
                            .or_else(|| documentation.clone()),
                        generics: Vec::new(),
                        params: arguments,
                        returns: returns
                            .iter()
                            .map(|ty| TypeContract {
                                ty: ty.clone(),
                                source: anchor.clone(),
                                documentation: annotation.documentation.clone(),
                                guidance: FunctionGuidance::default(),
                            })
                            .collect(),
                        receiver: owner_name.clone(),
                        overload: true,
                        guidance: FunctionGuidance::default(),
                    });
                }
                _ => {}
            }
        }
        for overload in &mut overloads {
            overload.generics = generics.clone();
            overload.guidance = guidance.clone();
        }
        // An overload-only declaration has no additional untyped base
        // signature: that would accept every wrong call and mask the
        // explicitly enumerated alternatives.
        if !overloads.is_empty() && params.is_empty() && returns.is_empty() && vararg.is_none() {
            return Ok(Value::Function(overloads));
        }
        let mut arguments = Vec::new();
        if colon {
            let parameter = if let Some((annotation, explicit)) = params.remove("self") {
                ParameterContract {
                    name: "self".into(),
                    source: self.tag_range(explicit.name_span)?,
                    ty: self.type_contract(
                        &explicit.ty,
                        explicit.type_span,
                        annotation.documentation.clone(),
                    )?,
                    optional: explicit.optional,
                    variadic: false,
                    receiver: true,
                    dynamic: false,
                }
            } else {
                receiver_parameter(owner_name.as_deref().unwrap(), source.clone())
            };
            arguments.push(parameter);
        }
        for parameter in body.parameters().iter() {
            match parameter {
                Parameter::Name(name) => {
                    let spelling = token_text(name);
                    let name_source = self.range(name)?;
                    let doc = params.remove(spelling.as_str());
                    let (ty, optional, dynamic, source) = if let Some((annotation, explicit)) = doc
                    {
                        (
                            self.type_contract(
                                &explicit.ty,
                                explicit.type_span,
                                annotation.documentation.clone(),
                            )?,
                            explicit.optional,
                            false,
                            self.tag_range(explicit.name_span)?,
                        )
                    } else {
                        // The documented Lua boundary deliberately leaves
                        // genuinely unannotated parameters dynamic. This is
                        // not a replacement for a known annotation.
                        (
                            TypeContract {
                                ty: TuaType::Named("any".into()),
                                source: name_source.clone(),
                                documentation: None,
                                guidance: FunctionGuidance::default(),
                            },
                            false,
                            true,
                            name_source,
                        )
                    };
                    arguments.push(ParameterContract {
                        receiver: owner.is_some() && spelling == "self",
                        name: spelling,
                        source,
                        ty,
                        optional,
                        variadic: false,
                        dynamic,
                    });
                }
                Parameter::Ellipsis(token) => {
                    let source = self.range(token)?;
                    let dynamic = vararg.is_none();
                    let ty = vararg.take().unwrap_or_else(|| TypeContract {
                        ty: TuaType::Named("any".into()),
                        source: source.clone(),
                        documentation: None,
                        guidance: FunctionGuidance::default(),
                    });
                    arguments.push(ParameterContract {
                        name: String::new(),
                        source,
                        ty,
                        optional: false,
                        variadic: true,
                        receiver: false,
                        dynamic,
                    });
                }
                _ => return Ok(self.unknown(body, "unsupported Lua parameter syntax")),
            }
        }
        if !params.is_empty() || vararg.is_some() {
            return Ok(self.unknown(
                body,
                "LuaCATS parameter annotation does not bind to authored declaration",
            ));
        }
        if return_inference == ReturnInference::StaticInterface
            && returns.is_empty()
            && has_value_return(body.block())
        {
            // A direct returned literal/parameter pack is a source-visible
            // contract, not general body inference. Anything involving
            // local computations/control flow belongs to the upstream
            // analyzer, and must not lose known return information.
            if body
                .block()
                .stmts()
                .any(|statement| !matches!(statement, Stmt::Goto(_) | Stmt::Label(_)))
            {
                return Ok(self.unknown(
                    body,
                    "unannotated nontrivial function return requires upstream body analysis",
                ));
            }
            let Some(LastStmt::Return(returned)) = body.block().last_stmt() else {
                return Ok(self.unknown(
                    body,
                    "unannotated control-flow return requires upstream body analysis",
                ));
            };
            for expression in returned.returns().iter() {
                if let Some(ty) = self.literal_type(expression)? {
                    returns.push(ty);
                    continue;
                }
                if let Some(parts) = plain_field_chain_from_expression(expression) {
                    if parts.len() == 1 {
                        if let Some(parameter) = arguments
                            .iter()
                            .find(|parameter| parameter.name == parts[0])
                        {
                            let mut ty = parameter.ty.clone();
                            ty.source = self.range(expression)?;
                            returns.push(ty);
                            continue;
                        }
                    }
                }
                return Ok(self.unknown(
                    expression,
                    "unannotated returned expression requires upstream body analysis",
                ));
            }
        }
        let mut signatures = vec![FunctionContract {
            source,
            documentation,
            generics,
            params: arguments,
            returns,
            receiver: owner_name,
            overload: false,
            guidance,
        }];
        signatures.extend(overloads);
        Ok(Value::Function(signatures))
    }

    fn statement(&mut self, stmt: &Stmt) -> Result<(), LuaCatsIssue> {
        self.count()?;
        let docs = self.leading(stmt);
        match stmt {
            Stmt::LocalAssignment(assignment) => {
                let names = assignment.names().iter().collect::<Vec<_>>();
                let expressions = assignment.expressions().iter().collect::<Vec<_>>();
                let mut values = Vec::new();
                for (index, name) in names.iter().enumerate() {
                    let tags = if names.len() == 1 {
                        docs.as_slice()
                    } else {
                        &[]
                    };
                    values.push(self.attached_value(
                        expressions.get(index).copied(),
                        tags,
                        *name,
                        0,
                    )?);
                }
                for (name, value) in names.into_iter().zip(values) {
                    self.locals.insert(token_text(name), value);
                }
            }
            Stmt::Assignment(assignment) => {
                let variables = assignment.variables().iter().collect::<Vec<_>>();
                let expressions = assignment.expressions().iter().collect::<Vec<_>>();
                let mut values = Vec::new();
                for (index, variable) in variables.iter().enumerate() {
                    let tags = if variables.len() == 1 {
                        docs.as_slice()
                    } else {
                        &[]
                    };
                    values.push(self.attached_value(
                        expressions.get(index).copied(),
                        tags,
                        *variable,
                        0,
                    )?);
                }
                for (variable, value) in variables.into_iter().zip(values) {
                    if let Some(parts) = plain_field_chain_from_var(variable) {
                        let origin = final_var_name_range(&self.coordinates, variable)
                            .unwrap_or(self.range(variable)?);
                        self.store(
                            &parts,
                            Property {
                                origin,
                                value,
                                optional: false,
                                explicit: false,
                                documentation: None,
                            },
                        );
                    } else if let Some(root) = var_root(variable) {
                        if let Some(Value::Record(id)) = self.locals.get(&root) {
                            self.records[*id].dynamic = self.coordinates.node(variable);
                        }
                    }
                }
            }
            Stmt::LocalFunction(function) => {
                let value = self.function(
                    function.body(),
                    &docs,
                    None,
                    false,
                    ReturnInference::StaticInterface,
                )?;
                self.locals.insert(token_text(function.name()), value);
            }
            Stmt::FunctionDeclaration(function) => {
                let mut name_tokens = function.name().names().iter().collect::<Vec<_>>();
                let colon = function.name().method_name().is_some();
                if let Some(method) = function.name().method_name() {
                    name_tokens.push(method);
                }
                let names = name_tokens
                    .iter()
                    .map(|token| token_text(token))
                    .collect::<Vec<_>>();
                let owner = names
                    .split_last()
                    .and_then(|(_, owner)| match self.value_at(owner) {
                        Some(Value::Record(id)) => Some(id),
                        _ => None,
                    });
                let value = self.function(
                    function.body(),
                    &docs,
                    owner,
                    colon,
                    ReturnInference::StaticInterface,
                )?;
                let origin = self.range(*name_tokens.last().expect("function name"))?;
                self.store(
                    &names,
                    Property {
                        origin,
                        value,
                        optional: false,
                        explicit: false,
                        documentation: None,
                    },
                );
            }
            Stmt::FunctionCall(call) => {
                let range = self.range(call)?;
                for name in call_record_roots(call) {
                    if let Some(Value::Record(id)) = self.locals.get(&name) {
                        self.records[*id].dynamic = Some(range.clone());
                    }
                }
            }
            // Dynamic top-level assembly/control flow is not solved by this
            // boundary. Retain explicit class/type contracts, but do not
            // fabricate a closed record where a branch mutates its fields.
            Stmt::If(_)
            | Stmt::Do(_)
            | Stmt::While(_)
            | Stmt::Repeat(_)
            | Stmt::NumericFor(_)
            | Stmt::GenericFor(_) => {
                let names = assigned_roots(stmt);
                let range = self.range(stmt)?;
                for name in names {
                    if let Some(Value::Record(id)) = self.locals.get(&name) {
                        self.records[*id].dynamic = Some(range.clone());
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn extract(&mut self) -> Result<Value, LuaCatsIssue> {
        self.collect_declarations()?;
        let parsed = self.parsed;
        let mut top_level_jump = None;
        for statement in parsed.ast.nodes().stmts() {
            if statement_contains_jump(statement) {
                top_level_jump = self.coordinates.node(statement);
            }
            self.statement(statement)?;
        }
        let Some(LastStmt::Return(returned)) = parsed.ast.nodes().last_stmt() else {
            return Err(self.unsupported(
                None,
                "LuaCATS interface has no statically returned module value",
            ));
        };
        let Some(expression) = returned.returns().iter().next() else {
            return Err(self.unsupported(
                Some(self.range(returned)?),
                "LuaCATS module returns no value",
            ));
        };
        let docs = self.leading(returned);
        let value = self.attached_value(Some(expression), &docs, returned, 0)?;
        if matches!(&value, Value::Record(_)) && top_level_jump.is_some() {
            return Err(self.unsupported(
                top_level_jump,
                "top-level LuaJIT goto can change the returned record assembly",
            ));
        }
        Ok(value)
    }
}

fn receiver_parameter(name: &str, source: Range<usize>) -> ParameterContract {
    ParameterContract {
        name: "self".into(),
        source: source.clone(),
        ty: TypeContract {
            ty: TuaType::Named(name.into()),
            source,
            documentation: None,
            guidance: FunctionGuidance::default(),
        },
        optional: false,
        variadic: false,
        receiver: true,
        dynamic: false,
    }
}

fn has_value_return(block: &Block) -> bool {
    if matches!(block.last_stmt(), Some(LastStmt::Return(returned)) if !returned.returns().is_empty())
    {
        return true;
    }
    block.stmts().any(|statement| match statement {
        Stmt::Do(statement) => has_value_return(statement.block()),
        Stmt::While(statement) => has_value_return(statement.block()),
        Stmt::Repeat(statement) => has_value_return(statement.block()),
        Stmt::NumericFor(statement) => has_value_return(statement.block()),
        Stmt::GenericFor(statement) => has_value_return(statement.block()),
        Stmt::If(statement) => {
            has_value_return(statement.block())
                || statement.else_block().is_some_and(has_value_return)
                || statement.else_if().is_some_and(|branches| {
                    branches
                        .iter()
                        .any(|branch| has_value_return(branch.block()))
                })
        }
        _ => false,
    })
}

fn statement_contains_jump(statement: &Stmt) -> bool {
    let block = |block: &Block| block.stmts().any(statement_contains_jump);
    match statement {
        Stmt::Goto(_) => true,
        Stmt::Do(statement) => block(statement.block()),
        Stmt::While(statement) => block(statement.block()),
        Stmt::Repeat(statement) => block(statement.block()),
        Stmt::NumericFor(statement) => block(statement.block()),
        Stmt::GenericFor(statement) => block(statement.block()),
        Stmt::If(statement) => {
            block(statement.block())
                || statement.else_block().is_some_and(block)
                || statement
                    .else_if()
                    .is_some_and(|branches| branches.iter().any(|branch| block(branch.block())))
        }
        // Do not inspect a nested callable's execution flow here.
        _ => false,
    }
}

fn var_root(variable: &ast::Var) -> Option<String> {
    match variable {
        ast::Var::Name(name) => Some(token_text(name)),
        ast::Var::Expression(expression) => match expression.prefix() {
            ast::Prefix::Name(name) => Some(token_text(name)),
            _ => None,
        },
        _ => None,
    }
}

fn final_var_name_range(
    coordinates: &SourceCoordinates<'_>,
    variable: &ast::Var,
) -> Option<Range<usize>> {
    match variable {
        ast::Var::Name(name) => coordinates.node(name),
        ast::Var::Expression(expression) => match expression.suffixes().last()? {
            ast::Suffix::Index(ast::Index::Dot { name, .. }) => coordinates.node(name),
            _ => None,
        },
        _ => None,
    }
}

fn assigned_roots(statement: &Stmt) -> BTreeSet<String> {
    use full_moon::visitors::{Visit, Visitor};
    #[derive(Default)]
    struct Assignments(BTreeSet<String>);
    impl Visitor for Assignments {
        fn visit_assignment(&mut self, assignment: &ast::Assignment) {
            self.0
                .extend(assignment.variables().iter().filter_map(var_root));
        }

        fn visit_function_declaration(&mut self, function: &ast::FunctionDeclaration) {
            if let Some(name) = function.name().names().iter().next() {
                self.0.insert(token_text(name));
            }
        }
    }
    let mut visitor = Assignments::default();
    statement.visit(&mut visitor);
    visitor.0
}

fn call_record_roots(call: &ast::FunctionCall) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for suffix in call.suffixes() {
        let ast::Suffix::Call(call_suffix) = suffix else {
            continue;
        };
        let arguments = match call_suffix {
            ast::Call::AnonymousCall(arguments) => arguments.as_ref(),
            ast::Call::MethodCall(method) => {
                if let ast::Prefix::Name(receiver) = call.prefix() {
                    names.insert(token_text(receiver));
                }
                method.args()
            }
            _ => continue,
        };
        if let ast::FunctionArgs::Parentheses { arguments, .. } = arguments {
            for argument in arguments.iter() {
                if let Some(parts) = plain_field_chain_from_expression(argument) {
                    if let Some(root) = parts.first() {
                        names.insert(root.clone());
                    }
                }
            }
        }
    }
    names
}

fn named_type(name: &str, receiver: Option<&str>) -> Result<String, String> {
    Ok(match name {
        "Self" => receiver
            .ok_or("LuaCATS Self has no resolved receiver")?
            .into(),
        "integer" => "number".into(),
        "identifier" => "string".into(),
        // These are explicitly dynamic annotation types, not erasure of
        // known class, callback, overload or return contracts.
        "table" => "{ [any]: any }".into(),
        "function" => "(...any) -> ...any".into(),
        "nil" | "number" | "string" | "boolean" | "true" | "false" | "any" | "unknown"
        | "never" | "thread" | "userdata" => name.into(),
        _ if name.split('.').all(identifier) => name.into(),
        _ => return Err(format!("unsupported LuaCATS type spelling {name}")),
    })
}

fn optional_type(ty: String, optional: bool) -> String {
    if optional {
        format!("({ty})?")
    } else {
        ty
    }
}

fn type_key(name: &str, depth: usize) -> Result<String, String> {
    if identifier(name) {
        return Ok(name.into());
    }
    if let Some(index) = name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
    {
        // The existing LuaDoc field parser preserves dictionary key text.
        // Only its documented primitive/alias index signatures are accepted
        // here; unknown computed keys do not become fabricated members.
        return Ok(format!("[{}]", named_type(index.trim(), None)?));
    }
    if depth > MAX_DEPTH {
        return Err("LuaCATS type nesting exceeds bound".into());
    }
    Err(format!("unsupported LuaCATS field name {name}"))
}

fn returns_type(returns: Vec<String>) -> String {
    match returns.as_slice() {
        [single] => single.clone(),
        _ => format!("({})", returns.join(", ")),
    }
}

#[cfg(test)]
pub(crate) fn render_type(
    ty: &TuaType,
    receiver: Option<&str>,
    depth: usize,
) -> Result<String, String> {
    render_type_with_views(ty, receiver, depth, &BTreeSet::new(), false, &mut |_| None)
}

// A qualified host input record is read by the runtime, not written
// through the caller's reference. Use its readonly view in parameter
// positions, while the original public alias and all returned records
// remain mutable. Ordinary authored LuaCATS projections have no views.
fn render_type_with_views(
    ty: &TuaType,
    receiver: Option<&str>,
    depth: usize,
    views: &BTreeSet<String>,
    input: bool,
    qualified: &mut dyn FnMut(&str) -> Option<String>,
) -> Result<String, String> {
    if depth > MAX_DEPTH {
        return Err("LuaCATS type nesting exceeds bound".into());
    }
    let named = |name: &str, qualified: &mut dyn FnMut(&str) -> Option<String>| {
        if input && views.contains(name) {
            Ok(format!("{name}Input"))
        } else if let Some(mapped) = qualified(name) {
            Ok(mapped)
        } else {
            named_type(name, receiver)
        }
    };
    Ok(match ty {
        TuaType::Named(name) | TuaType::Parameter { name, .. } => named(name, qualified)?,
        TuaType::Applied {
            name, arguments, ..
        } => {
            let args = arguments
                .iter()
                .map(|ty| render_type_with_views(ty, receiver, depth + 1, views, input, qualified))
                .collect::<Result<Vec<_>, _>>()?;
            format!("{}<{}>", named(name, qualified)?, args.join(", "))
        }
        TuaType::StringLiteral(value) => {
            if value.contains('\\') {
                return Err("escaped LuaCATS literal requires decoded token provenance".into());
            }
            string_literal(value)
        }
        TuaType::Union(types) => format!(
            "({})",
            types
                .iter()
                .map(|ty| render_type_with_views(ty, receiver, depth + 1, views, input, qualified))
                .collect::<Result<Vec<_>, _>>()?
                .join(" | ")
        ),
        // Luau indexers are invariant. Do not silently change mutable
        // collection contracts into views of their element types.
        TuaType::Array(item) => format!(
            "{{ {} }}",
            render_type_with_views(item, receiver, depth + 1, views, false, qualified)?
        ),
        TuaType::Tuple(_) => return Err(
            "heterogeneous positional LuaCATS tuple has no qualified Luau record representation"
                .into(),
        ),
        TuaType::Dictionary { key, value } => {
            format!(
                "{{ [{}]: {} }}",
                render_type_with_views(key, receiver, depth + 1, views, false, qualified)?,
                render_type_with_views(value, receiver, depth + 1, views, false, qualified)?
            )
        }
        TuaType::Table(fields) => {
            let fields = fields
                .iter()
                .map(|field| {
                    Ok(format!(
                        "{}: {}",
                        type_key(&field.name, depth + 1)?,
                        optional_type(
                            render_type_with_views(
                                &field.ty,
                                receiver,
                                depth + 1,
                                views,
                                input,
                                qualified
                            )?,
                            field.optional,
                        ),
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            format!("{{ {} }}", fields.join(", "))
        }
        TuaType::Function {
            parameters,
            returns,
        } => {
            let parameters = parameters
                .iter()
                .map(|parameter| {
                    let ty = optional_type(
                        render_type_with_views(
                            &parameter.ty,
                            receiver,
                            depth + 1,
                            views,
                            !input,
                            qualified,
                        )?,
                        parameter.optional,
                    );
                    if parameter.variadic {
                        Ok(format!("...{ty}"))
                    } else if let Some(name) = &parameter.name {
                        if !identifier(name) {
                            return Err(format!("unsupported LuaCATS parameter name {name}"));
                        }
                        Ok(format!("{name}: {ty}"))
                    } else {
                        Ok(ty)
                    }
                })
                .collect::<Result<Vec<_>, String>>()?;
            let returns = returns_type(
                returns
                    .iter()
                    .map(|ty| {
                        render_type_with_views(ty, receiver, depth + 1, views, input, qualified)
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            );
            format!("({}) -> {returns}", parameters.join(", "))
        }
    })
}

#[derive(Default)]
struct Writer {
    source: String,
    origins: Vec<LuaCatsOrigin>,
    input_views: BTreeSet<String>,
    imported_namespaces: BTreeMap<String, ImportedNamespace>,
    used_imports: BTreeSet<String>,
}

impl Writer {
    fn alias(&mut self, extractor: &Extractor<'_>, alias: &Alias) -> Result<(), LuaCatsIssue> {
        self.text("export type ");
        self.anchored(
            &alias.name,
            alias.name_source.clone(),
            LuaCatsOriginKind::Alias,
            &alias.name,
            alias.ty.documentation.clone(),
        );
        self.text(" = ");
        self.type_contract(&alias.ty, None, LuaCatsOriginKind::Type, &alias.name, false)
            .map_err(|reason| extractor.unsupported(Some(alias.ty.source.clone()), reason))?;
        self.text("\n\n");
        Ok(())
    }

    fn text(&mut self, text: &str) {
        self.source.push_str(text);
    }

    fn anchored(
        &mut self,
        text: &str,
        source: Range<usize>,
        kind: LuaCatsOriginKind,
        name: &str,
        docs: Option<String>,
    ) {
        let start = self.source.len();
        self.text(text);
        self.origins.push(LuaCatsOrigin {
            kind,
            name: name.into(),
            source,
            projected: start..self.source.len(),
            documentation: docs,
        });
    }

    fn type_contract(
        &mut self,
        contract: &TypeContract,
        receiver: Option<&str>,
        kind: LuaCatsOriginKind,
        name: &str,
        optional: bool,
    ) -> Result<(), String> {
        let mut qualified = |name: &str| {
            let (prefix, member) = name.split_once('.')?;
            if !identifier(member) {
                return None;
            }
            let import = self.imported_namespaces.get(prefix)?;
            if import.visible > contract.source.start {
                return None;
            }
            self.used_imports.insert(prefix.into());
            Some(format!("{}.{member}", import.generated_name))
        };
        let ty = optional_type(
            render_type_with_views(
                &contract.ty,
                receiver,
                0,
                &self.input_views,
                kind == LuaCatsOriginKind::Parameter,
                &mut qualified,
            )?,
            optional,
        );
        self.anchored(
            &ty,
            contract.source.clone(),
            kind,
            name,
            contract.documentation.clone(),
        );
        Ok(())
    }

    fn function(
        &mut self,
        function: &FunctionContract,
        name: &str,
        field_receiver: Option<&str>,
    ) -> Result<(), String> {
        let start = self.source.len();
        let receiver = function.receiver.as_deref().or(field_receiver);
        self.text("(");
        if !function.generics.is_empty() {
            self.text("<");
            for (index, (generic, source)) in function.generics.iter().enumerate() {
                if index != 0 {
                    self.text(", ");
                }
                self.anchored(
                    generic,
                    source.clone(),
                    LuaCatsOriginKind::Generic,
                    generic,
                    None,
                );
            }
            self.text(">");
        }
        self.text("(");
        for (index, parameter) in function.params.iter().enumerate() {
            if index != 0 {
                self.text(", ");
            }
            let kind = if parameter.receiver || receiver.is_some() && parameter.name == "self" {
                LuaCatsOriginKind::Receiver
            } else if parameter.dynamic {
                LuaCatsOriginKind::DynamicBoundary
            } else {
                LuaCatsOriginKind::Parameter
            };
            if parameter.variadic {
                self.text("...");
            } else if !parameter.name.is_empty() {
                if !identifier(&parameter.name) {
                    return Err(format!(
                        "unsupported LuaCATS parameter name {}",
                        parameter.name
                    ));
                }
                self.anchored(
                    &parameter.name,
                    parameter.source.clone(),
                    kind,
                    &parameter.name,
                    parameter.ty.documentation.clone(),
                );
                self.text(": ");
            }
            self.type_contract(
                &parameter.ty,
                receiver,
                kind,
                &parameter.name,
                parameter.optional,
            )?;
        }
        self.text(") -> ");
        if function.returns.len() != 1 {
            self.text("(");
        }
        for (index, returned) in function.returns.iter().enumerate() {
            if index != 0 {
                self.text(", ");
            }
            self.type_contract(returned, receiver, LuaCatsOriginKind::Return, name, false)?;
        }
        if function.returns.len() != 1 {
            self.text(")");
        }
        self.text(")");
        self.origins.push(LuaCatsOrigin {
            kind: if function.overload {
                LuaCatsOriginKind::Overload
            } else {
                LuaCatsOriginKind::Function
            },
            name: name.into(),
            source: function.source.clone(),
            projected: start..self.source.len(),
            documentation: function.documentation.clone(),
        });
        Ok(())
    }

    fn value(
        &mut self,
        extractor: &Extractor<'_>,
        value: &Value,
        receiver: Option<&str>,
        name: &str,
    ) -> Result<(), LuaCatsIssue> {
        let type_error = |source, reason: String| extractor.unsupported(source, reason);
        match value {
            Value::Record(id) => self.text(&extractor.records[*id].name),
            Value::Types(types) => {
                for (index, contract) in types.iter().enumerate() {
                    if index != 0 {
                        self.text(" & ");
                    }
                    if types.len() > 1 {
                        self.text("(");
                    }
                    let kind = if types.len() > 1 && matches!(contract.ty, TuaType::Function { .. })
                    {
                        LuaCatsOriginKind::Overload
                    } else {
                        LuaCatsOriginKind::Type
                    };
                    self.type_contract(contract, receiver, kind, name, false)
                        .map_err(|reason| type_error(Some(contract.source.clone()), reason))?;
                    if types.len() > 1 {
                        self.text(")");
                    }
                }
            }
            Value::Function(functions) => {
                for (index, function) in functions.iter().enumerate() {
                    if index != 0 {
                        self.text(" & ");
                    }
                    self.function(function, name, receiver)
                        .map_err(|reason| type_error(Some(function.source.clone()), reason))?;
                }
            }
            Value::Unknown { source, reason } => {
                return Err(extractor.unsupported(source.clone(), reason.clone()))
            }
        }
        Ok(())
    }

    fn record(&mut self, extractor: &Extractor<'_>, record: &Record) -> Result<(), LuaCatsIssue> {
        if let Some(dynamic) = &record.dynamic {
            return Err(extractor.unsupported(Some(dynamic.clone()), "dynamic returned record assembly requires upstream Lua analysis or an explicit complete contract"));
        }
        self.text(if record.exported {
            "export type "
        } else {
            "type "
        });
        if record.exported {
            self.anchored(
                &record.name,
                record.origin.clone(),
                LuaCatsOriginKind::Class,
                &record.name,
                record.documentation.clone(),
            );
        } else {
            self.text(&record.name);
        }
        self.text(" = ");
        if let Some(parent) = &record.parent {
            self.type_contract(
                parent,
                Some(&record.name),
                LuaCatsOriginKind::Parent,
                &record.name,
                false,
            )
            .map_err(|reason| extractor.unsupported(Some(parent.source.clone()), reason))?;
            self.text(" & ");
        }
        self.text("{\n");
        for (name, property) in &record.fields {
            let guidance = match &property.value {
                Value::Function(functions) => functions.first().map(|function| &function.guidance),
                Value::Types(types) => types.first().map(|ty| &ty.guidance),
                _ => None,
            };
            if let Some(guidance) = guidance {
                if guidance.must_use {
                    self.text("  ---@nodiscard\n");
                }
                if let Some(message) = &guidance.deprecated {
                    self.text("  ---@deprecated");
                    if let Some(line) = message.lines().next().filter(|line| !line.is_empty()) {
                        self.text(" ");
                        self.text(line);
                    }
                    self.text("\n");
                }
            }
            self.text("  ");
            let key = type_key(name, 0)
                .map_err(|reason| extractor.unsupported(Some(property.origin.clone()), reason))?;
            let documentation = property.documentation.as_ref().or_else(|| {
                if let Value::Function(functions) = &property.value {
                    functions.first()?.documentation.as_ref()
                } else {
                    None
                }
            });
            self.anchored(
                &key,
                property.origin.clone(),
                LuaCatsOriginKind::Field,
                name,
                documentation.cloned(),
            );
            self.text(": ");
            if property.optional {
                self.text("(");
            }
            self.value(extractor, &property.value, Some(&record.name), name)?;
            if property.optional {
                self.text(")?");
            }
            self.text(",\n");
        }
        self.text("}\n\n");
        Ok(())
    }

    fn input_view(
        &mut self,
        extractor: &Extractor<'_>,
        record: &Record,
    ) -> Result<(), LuaCatsIssue> {
        if record.parent.is_some() || record.dynamic.is_some() {
            return Err(extractor.unsupported(
                Some(record.origin.clone()),
                "unqualified host input record inheritance or dynamic fields",
            ));
        }
        self.text(&format!("export type {}Input = {{\n", record.name));
        for (name, property) in &record.fields {
            let Value::Types(contracts) = &property.value else {
                return Err(extractor.unsupported(
                    Some(property.origin.clone()),
                    "unqualified host input record property",
                ));
            };
            let [contract] = contracts.as_slice() else {
                return Err(extractor.unsupported(
                    Some(property.origin.clone()),
                    "unqualified overloaded host input record property",
                ));
            };
            let key = type_key(name, 0)
                .map_err(|reason| extractor.unsupported(Some(property.origin.clone()), reason))?;
            let ty = render_type_with_views(
                &contract.ty,
                Some(&record.name),
                0,
                &self.input_views,
                true,
                &mut |_| None,
            )
            .map_err(|reason| extractor.unsupported(Some(contract.source.clone()), reason))?;
            self.text(&format!(
                "  read {key}: {},\n",
                optional_type(ty, property.optional)
            ));
        }
        self.text("}\n\n");
        Ok(())
    }
}

fn reachable_records(extractor: &Extractor<'_>, returned: &Value) -> BTreeSet<usize> {
    let mut pending = extractor
        .records
        .iter()
        .enumerate()
        .filter_map(|(id, record)| record.exported.then_some(id))
        .collect::<Vec<_>>();
    if let Value::Record(id) = returned {
        pending.push(*id);
    }
    let mut seen = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        for property in extractor.records[id].fields.values() {
            if let Value::Record(child) = property.value {
                pending.push(child);
            }
        }
    }
    seen
}

/// Generate a module interface from source-backed LuaCATS contracts and
/// its statically visible returned shape. The returned module identity is
/// the caller's already-resolved canonical runtime/declaration pairing.
pub fn project_luacats_interface(
    input: LuaCatsInput<'_>,
) -> Result<LuaCatsProjection, LuaCatsIssue> {
    project_interface(input, true, LuaVersion::Lua51)
}

/// Source-visible interface for LuaJIT syntax which the upstream parser
/// cannot accept. The caller must first try ordinary compatible Lua in
/// upstream Luau; this is not a replacement for ordinary body inference.
pub fn project_static_lua_interface(
    input: LuaCatsInput<'_>,
) -> Result<LuaCatsProjection, LuaCatsIssue> {
    project_interface(input, false, LuaVersion::Lua51)
}

pub(super) fn project_static_lua_interface_for_target(
    input: LuaCatsInput<'_>,
    lua_version: LuaVersion,
) -> Result<LuaCatsProjection, LuaCatsIssue> {
    project_interface(input, false, lua_version)
}

pub(super) enum PreparedLuaCatsSource {
    Interface(Arc<LuaCatsProjection>),
    AuthoredBody(Vec<LuauGeneratedDataInsertion>),
}

pub(super) fn prepare_luacats_source(
    input: LuaCatsInput<'_>,
    lua_version: LuaVersion,
) -> Result<PreparedLuaCatsSource, LuaCatsIssue> {
    let parsed = parse_luacats_source(&input, true)?;
    let authored_body = || {
        let mut extractor = Extractor::new(&parsed, input.source);
        extractor.collect_declarations()?;
        Ok(authored_function_insertions(
            &extractor,
            ReturnInference::AuthoredBody,
        ))
    };
    if input.library.is_none() && !parsed.raw.has_return() {
        if let Some(insertions) = authored_body()? {
            return Ok(PreparedLuaCatsSource::AuthoredBody(insertions));
        }
    }
    match project_parsed_interface(&input, &parsed, lua_version) {
        Ok(projection) => Ok(PreparedLuaCatsSource::Interface(Arc::new(projection))),
        Err(issue @ LuaCatsIssue::Unsupported { .. }) if input.library.is_none() => {
            authored_body()?
                .map(PreparedLuaCatsSource::AuthoredBody)
                .ok_or(issue)
        }
        Err(issue) => Err(issue),
    }
}

fn project_interface(
    input: LuaCatsInput<'_>,
    require_annotations: bool,
    lua_version: LuaVersion,
) -> Result<LuaCatsProjection, LuaCatsIssue> {
    let parsed = parse_luacats_source(&input, require_annotations)?;
    project_parsed_interface(&input, &parsed, lua_version)
}

fn parse_luacats_source(
    input: &LuaCatsInput<'_>,
    require_annotations: bool,
) -> Result<ParsedSource, LuaCatsIssue> {
    // Cheap source-only annotation discovery first. Ordinary unannotated
    // Lua retains the single upstream parser/type authority. Reuse these
    // parsed tags when a source-backed LuaJIT AST is actually needed.
    let coordinates = SourceCoordinates::new(input.source);
    let mut docs = crate::parse_lua_doc_annotations_with_options(
        input.declaration_path,
        coordinates.text,
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );
    let has_type_contract = |docs: &crate::LuaDocParseResult| {
        docs.annotations.iter().any(|annotation| {
            matches!(
                annotation.kind,
                LuaDocAnnotationKind::Class(_)
                    | LuaDocAnnotationKind::Alias(_)
                    | LuaDocAnnotationKind::Field(_)
                    | LuaDocAnnotationKind::Type(_)
                    | LuaDocAnnotationKind::Param(_)
                    | LuaDocAnnotationKind::Return(_)
                    | LuaDocAnnotationKind::Overload(_)
                    | LuaDocAnnotationKind::Vararg(_)
            )
        })
    };
    if require_annotations && !has_type_contract(&docs) {
        return Err(LuaCatsIssue::NoContract);
    }
    let raw = crate::parse_raw_lua_source(input.declaration_path, input.source)
        .map_err(LuaCatsIssue::Parse)?;
    crate::parser::retain_stock_lua_doc_comments(&raw, &mut docs);
    if require_annotations && !has_type_contract(&docs) {
        return Err(LuaCatsIssue::NoContract);
    }
    Ok(ParsedSource::from_raw_and_typed(
        raw,
        crate::TypedSourceModel {
            lua_doc_annotations: docs.annotations,
            lua_doc_diagnostics: docs.diagnostics,
            ..crate::TypedSourceModel::default()
        },
    ))
}

fn project_parsed_interface(
    input: &LuaCatsInput<'_>,
    parsed: &ParsedSource,
    lua_version: LuaVersion,
) -> Result<LuaCatsProjection, LuaCatsIssue> {
    let mapping = input
        .library
        .map(|library| {
            mapping_from_annotations(
                input.declaration_path,
                input.source,
                &parsed.lua_doc_annotations,
                library,
            )
        })
        .transpose()?;
    if let Some(mapping) = &mapping {
        if mapping.runtime_key.replace('/', ".")
            != input.module.canonical_runtime_key.replace('/', ".")
        {
            return Err(LuaCatsIssue::InvalidMapping {
                path: input.declaration_path.into(),
                source: Some(mapping.meta_source.clone()),
                reason: "LuaCATS declaration and resolved runtime module identities disagree"
                    .into(),
            });
        }
    } else if input.module.analysis_path != input.declaration_path
        && input.module.runtime_path.as_deref() != Some(input.declaration_path)
    {
        return Err(LuaCatsIssue::InvalidMapping {
            path: input.declaration_path.into(),
            source: None,
            reason: "source is not the resolved analysis or runtime module".into(),
        });
    }
    let mut extractor = Extractor::new(parsed, input.source);
    extractor.lua_version = lua_version;
    let returned = extractor.extract()?;
    let body_insertions = if input.library.is_none() {
        authored_function_insertions(&extractor, ReturnInference::StaticInterface)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut writer = Writer {
        imported_namespaces: imported_namespaces(&extractor),
        ..Writer::default()
    };
    for alias in &extractor.aliases {
        writer.alias(&extractor, alias)?;
    }
    for id in reachable_records(&extractor, &returned) {
        writer.record(&extractor, &extractor.records[id])?;
    }
    writer.text("local function ");
    writer.text(GENERATED_PREFIX);
    writer.text("Module(): ");
    writer.value(&extractor, &returned, None, "return")?;
    writer.text("\n  error(\"analysis-only LuaCATS interface\")\nend\n\nreturn ");
    writer.text(GENERATED_PREFIX);
    writer.text("Module()\n");
    let mut source = String::from("--!strict\n-- Generated LuaCATS interface, analysis only.\n\n");
    let mut require_origins = Vec::new();
    #[cfg(feature = "luau-migration-spike")]
    let mut requires = Vec::new();
    for prefix in &writer.used_imports {
        let import = &writer.imported_namespaces[prefix];
        use std::fmt::Write as _;
        write!(source, "local {} = ", import.generated_name).expect("write to string");
        let call_start = source.len();
        source.push_str("require(");
        #[cfg(feature = "luau-migration-spike")]
        let literal_start = source.len();
        source.push_str(&string_literal(&import.literal));
        #[cfg(feature = "luau-migration-spike")]
        requires.push(super::luau_spike::LuauProjectedRequire {
            literal: import.literal.clone(),
            authored: import.literal_source.clone(),
            generated: literal_start..source.len(),
            runtime_in_authored_source: input.library.is_none(),
            authored_namespace: prefix.clone(),
            generated_namespace: import.generated_name.clone(),
        });
        source.push(')');
        require_origins.push(LuaCatsOrigin {
            kind: LuaCatsOriginKind::Require,
            name: prefix.clone(),
            source: import.call_source.clone(),
            projected: call_start..source.len(),
            documentation: None,
        });
        source.push('\n');
    }
    if !writer.used_imports.is_empty() {
        source.push('\n');
    }
    for origin in &mut writer.origins {
        origin.projected.start += source.len();
        origin.projected.end += source.len();
    }
    require_origins.extend(writer.origins);
    source.push_str(&writer.source);
    Ok(LuaCatsProjection {
        module: input.module.clone(),
        declaration_path: input.declaration_path.into(),
        mapping,
        analysis_source: source,
        origins: require_origins,
        annotations: parsed.lua_doc_annotations.clone(),
        annotation_diagnostics: parsed.lua_doc_diagnostics.clone(),
        #[cfg(feature = "luau-migration-spike")]
        requires,
        body_insertions: Arc::new(body_insertions),
    })
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct LuauGeneratedDataInsertion {
    pub(crate) at: usize,
    pub(crate) text: String,
    #[serde(rename = "copiedTypeNames", skip_serializing_if = "Vec::is_empty")]
    copied_type_names: Vec<[usize; 3]>,
}

impl LuauGeneratedDataInsertion {
    fn new(at: usize, text: String) -> Self {
        Self {
            at,
            text,
            copied_type_names: Vec::new(),
        }
    }

    fn authored_contract(at: usize, writer: Writer, source: &SourceCoordinates<'_>) -> Self {
        let copied_type_names = writer
            .origins
            .into_iter()
            .filter_map(|origin| {
                let start = origin.source.start.checked_sub(source.bom)?;
                let end = origin.source.end.checked_sub(source.bom)?;
                let authored = source.text.get(start..end)?;
                let (namespace, name) = authored.split_once('.')?;
                (identifier(namespace)
                    && identifier(name)
                    && writer.source.get(origin.projected.clone()) == Some(authored))
                .then_some([origin.source.start, origin.projected.start, authored.len()])
            })
            .collect();
        Self {
            at,
            text: writer.source,
            copied_type_names,
        }
    }
}

pub type GeneratedDataAnnotations = BTreeMap<PathBuf, Arc<Vec<LuauGeneratedDataInsertion>>>;

/// Place authored LuaCATS annotations on the original function declarations.
/// Upstream can infer missing parts when the original body is the authority.
fn authored_function_insertions(
    extractor: &Extractor<'_>,
    return_inference: ReturnInference,
) -> Option<Vec<LuauGeneratedDataInsertion>> {
    let parsed = extractor.parsed;
    let annotations = &parsed.lua_doc_annotations;
    if annotations.is_empty()
        || !parsed.lua_doc_diagnostics.is_empty()
        || annotations.iter().any(|tag| {
            !matches!(
                tag.kind,
                LuaDocAnnotationKind::Alias(_)
                    | LuaDocAnnotationKind::Generic(_)
                    | LuaDocAnnotationKind::Param(_)
                    | LuaDocAnnotationKind::Return(_)
            )
        })
    {
        return None;
    }
    let alias_count = extractor.aliases.len();
    let mut represented = alias_count;
    let mut insertions = authored_alias_insertions(extractor)?;
    for statement in parsed.ast.nodes().stmts() {
        let (body, name, tags) = match statement {
            Stmt::LocalFunction(function) => (
                function.body(),
                function.name(),
                extractor.leading(function),
            ),
            Stmt::FunctionDeclaration(function)
                if return_inference == ReturnInference::AuthoredBody
                    && function.name().method_name().is_none() =>
            {
                (
                    function.body(),
                    function.name().names().iter().last()?,
                    extractor.leading(function),
                )
            }
            _ => continue,
        };
        let tags = tags
            .into_iter()
            .filter(|tag| !matches!(tag.kind, LuaDocAnnotationKind::Alias(_)))
            .collect::<Vec<_>>();
        if tags.is_empty() {
            continue;
        }
        if return_inference == ReturnInference::StaticInterface
            && !tags
                .iter()
                .any(|tag| matches!(tag.kind, LuaDocAnnotationKind::Return(_)))
        {
            return None;
        }
        let Value::Function(contracts) = extractor
            .function(body, &tags, None, false, return_inference)
            .ok()?
        else {
            return None;
        };
        let [contract] = contracts.as_slice() else {
            return None;
        };
        if contract.params.len() != body.parameters().len() {
            return None;
        }
        if !contract.generics.is_empty() {
            let names = contract
                .generics
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>();
            insertions.push(LuauGeneratedDataInsertion::new(
                extractor.coordinates.node(name)?.end,
                format!("<{}>", names.join(", ")),
            ));
        }
        for (node, parameter) in body.parameters().iter().zip(&contract.params) {
            if parameter.dynamic && return_inference == ReturnInference::AuthoredBody {
                continue;
            }
            let Parameter::Name(name) = node else {
                return None;
            };
            if parameter.dynamic {
                return None;
            }
            let mut writer = Writer::default();
            writer.text(if parameter.optional { ": (" } else { ": " });
            writer
                .type_contract(
                    &parameter.ty,
                    None,
                    LuaCatsOriginKind::Parameter,
                    &parameter.name,
                    false,
                )
                .ok()?;
            if parameter.optional {
                writer.text(")?");
            }
            insertions.push(LuauGeneratedDataInsertion::authored_contract(
                extractor.coordinates.node(name)?.end,
                writer,
                &extractor.coordinates,
            ));
        }
        represented += tags.len();
        if contract.returns.is_empty() {
            continue;
        }
        let mut writer = Writer::default();
        writer.text(": ");
        let pack = contract.returns.len() > 1;
        if pack {
            writer.text("(");
        }
        for (index, returned) in contract.returns.iter().enumerate() {
            if index > 0 {
                writer.text(", ");
            }
            writer
                .type_contract(returned, None, LuaCatsOriginKind::Return, "", false)
                .ok()?;
        }
        if pack {
            writer.text(")");
        }
        insertions.push(LuauGeneratedDataInsertion::authored_contract(
            extractor
                .coordinates
                .node(body.parameters_parentheses().tokens().1)?
                .end,
            writer,
            &extractor.coordinates,
        ));
    }
    (represented > alias_count && represented == annotations.len()).then_some(insertions)
}

fn authored_alias_insertions(extractor: &Extractor<'_>) -> Option<Vec<LuauGeneratedDataInsertion>> {
    if extractor.aliases.is_empty() {
        return Some(Vec::new());
    }
    let block = extractor.parsed.ast.nodes();
    let statements = block
        .stmts()
        .filter_map(|statement| extractor.coordinates.node(statement))
        .chain(
            block
                .last_stmt()
                .and_then(|last| extractor.coordinates.node(last)),
        )
        .collect::<Vec<_>>();
    let mut insertions = Vec::with_capacity(extractor.aliases.len() * 2);
    for alias in &extractor.aliases {
        let name = &alias.name_source;
        let statement = statements.partition_point(|statement| statement.end <= name.start);
        if statements
            .get(statement)
            .is_some_and(|statement| statement.start < name.start)
        {
            // LuaCATS aliases belong to the module, even when their comment
            // is nested. Moving a native alias into that block changes scope.
            return None;
        }
        // Retain the authored name as the actual native declaration token.
        // End the annotation comment before it and keep the original type
        // spelling and prose in a comment after the generated Luau type.
        insertions.push(LuauGeneratedDataInsertion::new(
            name.start,
            "\nexport type ".to_owned(),
        ));
        let mut writer = Writer::default();
        writer.text(" = ");
        writer
            .type_contract(&alias.ty, None, LuaCatsOriginKind::Type, &alias.name, false)
            .ok()?;
        writer.text(" --");
        insertions.push(LuauGeneratedDataInsertion::authored_contract(
            name.end,
            writer,
            &extractor.coordinates,
        ));
    }
    Some(insertions)
}

fn generated_data_annotation(
    extractor: &Extractor<'_>,
    node: &impl Node,
) -> Result<Option<String>, LuaCatsIssue> {
    let docs = extractor.leading(node);
    let Some((annotation, ty)) = docs
        .iter()
        .rev()
        .find_map(|annotation| match &annotation.kind {
            LuaDocAnnotationKind::Type(ty) => Some((*annotation, ty)),
            _ => None,
        })
    else {
        return Ok(None);
    };
    let contract =
        extractor.type_contract(&ty.ty, ty.type_span, annotation.documentation.clone())?;
    let mut writer = Writer::default();
    writer
        .type_contract(&contract, None, LuaCatsOriginKind::Type, "", false)
        .map_err(|reason| extractor.unsupported(Some(contract.source), reason))?;
    Ok(Some(writer.source))
}

struct GeneratedLocalAnnotations<'a, 'source> {
    extractor: &'a Extractor<'source>,
    insertions: &'a mut BTreeMap<usize, String>,
    issue: Option<LuaCatsIssue>,
}

impl GeneratedLocalAnnotations<'_, '_> {
    fn annotation(&mut self, local: &ast::LocalAssignment) -> Result<(), LuaCatsIssue> {
        let Some(ty) = generated_data_annotation(self.extractor, local)? else {
            return Ok(());
        };
        let range = local
            .names()
            .iter()
            .next()
            .and_then(|name| self.extractor.coordinates.node(name))
            .ok_or_else(|| {
                self.extractor
                    .unsupported(None, "generated data binding has no source span")
            })?;
        self.insertions
            .entry(range.end)
            .or_default()
            .push_str(&format!(": {ty}"));
        Ok(())
    }
}

impl Visitor for GeneratedLocalAnnotations<'_, '_> {
    fn visit_local_assignment(&mut self, local: &ast::LocalAssignment) {
        if self.issue.is_none() {
            self.issue = self.annotation(local).err();
        }
    }
}

/// Re-express explicitly generated LuaCATS data contracts as native Luau
/// context on the original constructors. This preserves checking of each row
/// and exports the inferred result of the authored module.
pub(crate) fn project_generated_data(
    path: &Path,
    source: &str,
) -> Result<Vec<LuauGeneratedDataInsertion>, LuaCatsIssue> {
    let mut docs = crate::parse_lua_doc_annotations_with_options(
        path,
        SourceCoordinates::new(source).text,
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );
    let has_data_type = |docs: &crate::LuaDocParseResult| {
        docs.annotations
            .iter()
            .any(|annotation| matches!(annotation.kind, LuaDocAnnotationKind::Type(_)))
    };
    if !has_data_type(&docs) {
        return Ok(Vec::new());
    }
    let raw = crate::parse_raw_lua_source(path, source).map_err(LuaCatsIssue::Parse)?;
    crate::parser::retain_stock_lua_doc_comments(&raw, &mut docs);
    if !has_data_type(&docs) {
        return Ok(Vec::new());
    }
    let parsed = ParsedSource::from_raw_and_typed(
        raw,
        crate::TypedSourceModel {
            lua_doc_annotations: docs.annotations,
            lua_doc_diagnostics: docs.diagnostics,
            ..crate::TypedSourceModel::default()
        },
    );
    let mut extractor = Extractor::new(&parsed, source);
    extractor.collect_declarations()?;
    let mut insertions = BTreeMap::<usize, String>::new();
    let mut writer = Writer::default();
    for alias in &extractor.aliases {
        writer.alias(&extractor, alias)?;
    }
    for record in &extractor.records {
        writer.record(&extractor, record)?;
    }
    if !writer.source.is_empty() {
        let start = parsed
            .ast
            .nodes()
            .stmts()
            .next()
            .and_then(|statement| extractor.coordinates.node(statement))
            .or_else(|| extractor.coordinates.node(parsed.ast.nodes().last_stmt()?));
        if let Some(start) = start {
            insertions.insert(start.start, writer.source);
        }
    }
    let mut locals = GeneratedLocalAnnotations {
        extractor: &extractor,
        insertions: &mut insertions,
        issue: None,
    };
    locals.visit_ast(&parsed.ast);
    if let Some(issue) = locals.issue {
        return Err(issue);
    }
    if let Some(LastStmt::Return(returned)) = parsed.ast.nodes().last_stmt() {
        if let Some(ty) = generated_data_annotation(&extractor, returned)? {
            let (Some(expression), 1) =
                (returned.returns().iter().next(), returned.returns().len())
            else {
                return Err(extractor.unsupported(
                    extractor.coordinates.node(returned),
                    "generated data annotation must describe a single returned value",
                ));
            };
            let range = extractor.coordinates.node(expression).ok_or_else(|| {
                extractor.unsupported(None, "generated data result has no source span")
            })?;
            insertions
                .entry(range.start)
                .or_default()
                .push_str(&format!(
                    "(function() local {GENERATED_PREFIX}Value: {ty} = "
                ));
            insertions
                .entry(range.end)
                .or_default()
                .push_str(&format!("; return {GENERATED_PREFIX}Value end)()"));
        }
    }
    Ok(insertions
        .into_iter()
        .map(|(at, text)| LuauGeneratedDataInsertion::new(at, text))
        .collect())
}

/// Build an analysis-only host declaration from a trusted bundled runtime's
/// LuaDoc API. Unlike project LuaCATS interfaces, complete authored class
/// declarations are the intended catalog regardless of implementation-private
/// fields and metatable assembly. The ordinary project adapter never uses this
/// trusted mode. Public returned fields still require source-backed contracts.
pub(crate) fn project_builtin_luacats_definitions(
    path: &Path,
    source: &str,
    globals: &[&str],
    root_class: Option<&str>,
    ignored_root_fields: &[&str],
) -> Result<String, LuaCatsIssue> {
    let docs = crate::parse_lua_doc_annotations_with_options(
        path,
        source,
        LuaDocParseOptions {
            diagnostics_enabled: true,
        },
    );
    let raw = crate::parse_raw_lua_source(path, source).map_err(LuaCatsIssue::Parse)?;
    let parsed = ParsedSource::from_raw_and_typed(
        raw,
        crate::TypedSourceModel {
            lua_doc_annotations: docs.annotations,
            lua_doc_diagnostics: docs.diagnostics,
            ..crate::TypedSourceModel::default()
        },
    );
    let mut extractor = Extractor::new(&parsed, source);
    // Collect declarations and source-backed top-level bindings. No body
    // type inference, environment construction or project solver is used.
    extractor.collect_declarations()?;
    for statement in parsed.ast.nodes().stmts() {
        extractor.statement(statement)?;
    }
    let returned = if let Some(name) = root_class {
        let id = *extractor.classes.get(name).ok_or_else(|| {
            extractor.unsupported(None, format!("missing trusted LuaDoc module class {name}"))
        })?;
        Value::Record(id)
    } else {
        let Some(LastStmt::Return(returned)) = parsed.ast.nodes().last_stmt() else {
            return Err(extractor.unsupported(None, "runtime lacks its declared return"));
        };
        let expression = returned.returns().iter().next().ok_or_else(|| {
            extractor.unsupported(None, "runtime lacks its declared return value")
        })?;
        let docs = extractor.leading(returned);
        extractor.attached_value(Some(expression), &docs, returned, 0)?
    };
    // A documented class is the public interface, not its implementation
    // table. Include only authoritative fields (including overload sets).
    for record in &mut extractor.records {
        if record.exported {
            record.fields.retain(|_, field| field.explicit);
            record.dynamic = None;
        }
    }
    // Rot's generic choice/shuffle are deliberately annotated as ordinary
    // generic free functions in the same runtime; its field comments are
    // only the legacy dynamic method approximation.
    if globals == ["Rot"] {
        let id = extractor.classes["RotRng"];
        for (name, function) in [("choice", "rngChoice"), ("shuffle", "rngShuffle")] {
            let value = extractor.locals.get(function).cloned().ok_or_else(|| {
                extractor.unsupported(
                    None,
                    format!("missing Rot generic implementation {function}"),
                )
            })?;
            if !matches!(value, Value::Function(_)) {
                return Err(
                    extractor.unsupported(None, format!("Rot {function} lacks generic contract"))
                );
            }
            extractor.records[id]
                .fields
                .get_mut(name)
                .expect("declared Rot method")
                .value = value;
        }
    }
    // The runtime LuaDoc's dictionary shorthand omitted the absent
    // shader lookup. The documented contract explicitly allows nil until
    // the first successful compile. Preserve that known boundary.
    if globals == ["ShaderScan"] {
        let id = extractor.classes["ShaderScanInstance"];
        let Some(Property {
            value: Value::Types(types),
            ..
        }) = extractor.records[id].fields.get_mut("s")
        else {
            return Err(extractor.unsupported(None, "missing ShaderScan lookup contract"));
        };
        let [contract] = types.as_mut_slice() else {
            return Err(extractor.unsupported(None, "unexpected ShaderScan lookup overload"));
        };
        let TuaType::Dictionary { value, .. } = &mut contract.ty else {
            return Err(extractor.unsupported(None, "unexpected ShaderScan lookup dictionary"));
        };
        if **value != TuaType::Named("Shader".to_owned()) {
            return Err(extractor.unsupported(None, "ShaderScan lookup catalog changed"));
        }
        **value = TuaType::Union(vec![
            TuaType::Named("Shader".into()),
            TuaType::Named("nil".into()),
        ]);
    }
    if let Value::Record(id) = &returned {
        for name in ignored_root_fields {
            if extractor.records[*id].fields.remove(*name).is_none() {
                return Err(extractor.unsupported(
                    None,
                    format!("missing reviewed private runtime export {name}"),
                ));
            }
        }
    }
    let mut writer = Writer::default();
    let namespace = globals
        .first()
        .copied()
        .ok_or_else(|| extractor.unsupported(None, "missing builtin module global"))?;
    if globals == ["Scene3D"] {
        // The Scene3D runtime reads/copies these authored placements and
        // draw options. In particular fitBox returns a mutable pose, and
        // draw must accept that pose as well as an inferred finite record
        // with only its present optional fields. Keep both surfaces.
        for name in [
            "SceneMeshPose",
            "SceneModelBox",
            // world() and Fields.new() copy/read the authored options;
            // absent optional fields retain precise runtime defaults.
            "SceneWorldOptions",
            "SceneParticleFieldOptions",
            "SceneSolidPlacement",
            "SceneMaterial",
            "SceneStackPose",
            "SceneStackSize",
            "SceneBillboardStyle",
            "ScenePlacementTransform",
        ] {
            if !extractor.classes.contains_key(name) {
                return Err(extractor.unsupported(
                    None,
                    format!("missing qualified Scene3D input record {name}"),
                ));
            }
            writer.input_views.insert(name.to_owned());
        }
    }
    writer.text(&format!("-- {} runtime LuaDoc contracts\n", namespace));
    for alias in &extractor.aliases {
        writer.text(&format!("export type {} = ", alias.name));
        writer
            .type_contract(&alias.ty, None, LuaCatsOriginKind::Type, &alias.name, false)
            .map_err(|reason| extractor.unsupported(Some(alias.ty.source.clone()), reason))?;
        writer.text("\n\n");
    }
    for id in reachable_records(&extractor, &returned) {
        writer.record(&extractor, &extractor.records[id])?;
    }
    for name in writer.input_views.clone() {
        writer.input_view(&extractor, &extractor.records[extractor.classes[&name]])?;
    }
    for name in globals {
        if !identifier(name) {
            return Err(extractor.unsupported(None, "invalid built-in global name"));
        }
        writer.text(&format!("declare {name}: "));
        writer.value(&extractor, &returned, None, name)?;
        writer.text("\n");
    }
    writer.text("\n");
    // Synthetic record names are scoped by module to avoid cross-catalog
    // collisions. Authored type names may not use the reserved prefix.
    Ok(writer.source.replace(
        &format!("{GENERATED_PREFIX}Record"),
        &format!("__TuaBuiltin{namespace}Record"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(declaration: &str, runtime: Option<&str>, key: &str) -> ResolvedLuauModule {
        ResolvedLuauModule {
            analysis_path: declaration.into(),
            runtime_path: runtime.map(PathBuf::from),
            canonical_runtime_key: key.into(),
            authored_runtime_key: key.into(),
        }
    }

    fn project(source: &str) -> Result<LuaCatsProjection, LuaCatsIssue> {
        let module = module("src/legacy.lua", Some("src/legacy.lua"), "legacy");
        project_luacats_interface(LuaCatsInput {
            module: &module,
            declaration_path: &module.analysis_path,
            source,
            library: None,
        })
    }

    fn project_static(source: &str) -> Result<LuaCatsProjection, LuaCatsIssue> {
        let module = module("src/legacy.lua", Some("src/legacy.lua"), "legacy");
        project_static_lua_interface(LuaCatsInput {
            module: &module,
            declaration_path: &module.analysis_path,
            source,
            library: None,
        })
    }

    fn assert_origins(projection: &LuaCatsProjection, authored: &str) {
        for origin in &projection.origins {
            assert!(!origin.source.is_empty(), "{origin:?}");
            assert!(!origin.projected.is_empty(), "{origin:?}");
            assert!(authored.get(origin.source.clone()).is_some(), "{origin:?}");
            let projected = projection
                .analysis_source
                .get(origin.projected.clone())
                .expect("valid projected UTF-8 boundaries");
            assert!(!projected.is_empty());
            assert!(projection.origin_for(origin.projected.clone()).is_some());
        }
    }

    #[test]
    fn luacats_interface_actual_feel_declaration_runtime_pair_and_spans() {
        let declaration = "examples/love-tua/lib/feel/types/feel.lua";
        let source = include_str!("../../../../examples/love-tua/lib/feel/types/feel.lua");
        let library =
            ProjectTypeLibrary::new("examples/love-tua/lib/feel/types", "feel", "lib.feel");
        let module = module(
            declaration,
            Some("examples/love-tua/lib/feel/init.lua"),
            "lib.feel",
        );
        let key = luacats_declared_module_key(Path::new(declaration), source, &library).unwrap();
        assert_eq!(key.runtime_key, "lib.feel");
        assert_eq!(&source[key.meta_source.clone()], "feel");
        let result = project_luacats_interface(LuaCatsInput {
            module: &module,
            declaration_path: Path::new(declaration),
            source,
            library: Some(&library),
        })
        .unwrap();
        assert_eq!(result.module, module);
        assert_eq!(result.mapping, Some(key));
        assert!(result.annotation_diagnostics.is_empty());
        assert!(result.analysis_source.contains("export type FeelCue"));
        assert!(result.analysis_source.contains("export type Feel"));
        assert!(result
            .analysis_source
            .contains("amount: ((name: string) -> number)"));
        assert!(result
            .analysis_source
            .contains("define: ((name: string, cue: FeelCue) -> ())"));
        assert!(result
            .analysis_source
            .contains("play: ((name: string) -> boolean)"));
        assert!(result.analysis_source.contains("Module(): Feel"));
        let origin = result
            .origins
            .iter()
            .find(|origin| origin.kind == LuaCatsOriginKind::Field && origin.name == "amount")
            .unwrap();
        assert_eq!(&source[origin.source.clone()], "amount");
        assert_eq!(&result.analysis_source[origin.projected.clone()], "amount");
        assert_eq!(result.origin_for(origin.projected.clone()), Some(origin));
        assert_origins(&result, source);
    }

    #[test]
    fn luacats_interface_actual_hump_receiver_and_contextual_callback() {
        let declaration = "examples/type-libraries/hump/timer.lua";
        let source = include_str!("../../../../examples/type-libraries/hump/timer.lua");
        let library =
            ProjectTypeLibrary::new("examples/type-libraries/hump", "hump", "libraries.hump");
        let module = module(
            declaration,
            Some("src/libraries/hump/timer.lua"),
            "libraries.hump.timer",
        );
        let result = project_luacats_interface(LuaCatsInput {
            module: &module,
            declaration_path: Path::new(declaration),
            source,
            library: Some(&library),
        })
        .unwrap();
        assert_eq!(
            result.mapping.as_ref().unwrap().runtime_key,
            "libraries.hump.timer"
        );
        assert!(result
            .analysis_source
            .contains("export type HumpTimerHandle"));
        assert!(result.analysis_source.contains(
            "after: (self: HumpTimer, delay: number, action: () -> ()) -> HumpTimerHandle"
        ));
        assert!(result.analysis_source.contains("during: (self: HumpTimer, delay: number, action: (dt: number, remaining: number) -> ()"));
        assert!(result.analysis_source.contains("new: (() -> HumpTimer)"));
        assert!(result
            .analysis_source
            .contains("Module(): __TuaLuaCatsRecord2"));
        let instance = result
            .analysis_source
            .split("export type HumpTimer = {")
            .nth(1)
            .unwrap()
            .split("}\n\n")
            .next()
            .unwrap();
        assert!(
            !instance.contains("new:"),
            "constructor is not an instance member"
        );
        assert!(result.origins.iter().any(|origin| {
            origin.kind == LuaCatsOriginKind::Function
                && origin.name == "new"
                && origin
                    .documentation
                    .as_deref()
                    .is_some_and(|docs| docs.contains("Create an independent timer"))
        }));
        assert_origins(&result, source);
    }

    const CONTRACT_SOURCE: &str = r#"---@alias Mode "static" | "stream"

---@class Base
---@field id number

---@class Actor : Base
---@field peer Self?
---@field load fun(path: string): number
---@field load fun(path: string, mode: "stream"): string
local Actor = {}

---@param action fun(point: Actor): boolean
---@param mode? Mode
---@vararg string
---@return Self, boolean
---@nodiscard
function Actor:step(action, mode, ...)
  return self, true
end

---@return Actor
function Actor.new()
  return {}
end

---@overload fun(value: string): string
---@overload fun(value: number): number
---@deprecated
local function choose(value)
  return value
end

---@generic T
---@param value T
---@return T
local function identity(value)
  return value
end

local module = { actor = Actor, choose = choose, identity = identity }
module.flags = { ready = true, count = 2 }
local alias = module
return alias
"#;

    #[test]
    fn luacats_interface_class_overloads_packs_generics_and_original_anchors() {
        let source = format!(
            "\u{feff}--- Café\r\n{}",
            CONTRACT_SOURCE.replace('\n', "\r\n")
        );
        let result = project(&source).unwrap();
        let generated = &result.analysis_source;
        assert!(generated.contains("export type Mode = (\"static\" | \"stream\")"));
        assert!(generated.contains("export type Actor = Base & {"));
        assert!(generated.contains("peer: (Actor | nil)"));
        assert!(generated.contains(
            "load: ((path: string) -> number) & ((path: string, mode: \"stream\") -> string)"
        ));
        assert!(generated.contains("step: ((self: Actor, action: (point: Actor) -> boolean, mode: (Mode)?, ...string) -> (Actor, boolean))"));
        assert!(
            generated.contains("choose: ((value: string) -> string) & ((value: number) -> number)")
        );
        assert!(generated.contains("identity: (<T>(value: T) -> T)"));
        assert!(generated.contains("ready: boolean"));
        assert!(generated.contains("count: number"));
        assert!(result
            .annotations
            .iter()
            .any(|annotation| matches!(annotation.kind, LuaDocAnnotationKind::Deprecated(_))));
        assert!(result
            .annotations
            .iter()
            .any(|annotation| matches!(annotation.kind, LuaDocAnnotationKind::NoDiscard(_))));
        assert!(result
            .origins
            .iter()
            .any(|origin| origin.kind == LuaCatsOriginKind::Receiver));
        assert!(result
            .origins
            .iter()
            .any(|origin| origin.kind == LuaCatsOriginKind::Overload));
        let parameter = result
            .origins
            .iter()
            .find(|origin| {
                origin.kind == LuaCatsOriginKind::Parameter
                    && origin.name == "action"
                    && &generated[origin.projected.clone()] == "action"
            })
            .unwrap();
        assert_eq!(&source[parameter.source.clone()], "action");
        assert_origins(&result, &source);
    }

    #[test]
    fn luacats_interface_annotated_luajit_body_never_executes_or_enters_projection() {
        let source = r#"---@class Module
local Module = {}

---@param value number
---@return number, boolean
function Module.measure(value)
  goto measured
  ::measured::
  return value + 1LL, true
end

return Module
"#;
        let result = project(source).unwrap();
        assert!(result
            .analysis_source
            .contains("measure: ((value: number) -> (number, boolean))"));
        assert!(!result.analysis_source.contains("goto"));
        assert!(!result.analysis_source.contains("1LL"));
        assert_origins(&result, source);
    }

    const STATIC_LUAJIT_SOURCE: &str = r#"local M = { magnitude = 0x1.fp3 }

function M.measure(message)
  goto ready
  ::ready::
  return message, true
end

return M
"#;

    #[test]
    fn luacats_interfaces_and_generated_data_ignore_literal_annotation_examples() {
        let source = r#"--!tua generated
local sample = [=[
---@type { score: string }
local fictitious = { score = "sample" }
]=]

return { score = 1, sample = sample }
"#;
        assert_eq!(project(source), Err(LuaCatsIssue::NoContract));
        assert!(project_generated_data(Path::new("data.lua"), source)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn luacats_static_interface_for_incompatible_luajit_source_only() {
        // Ordinary compatible source must retain its upstream analysis,
        // not be silently replaced by an unannotated interface.
        assert_eq!(project(STATIC_LUAJIT_SOURCE), Err(LuaCatsIssue::NoContract));
        let result = project_static(STATIC_LUAJIT_SOURCE).unwrap();
        assert!(result.analysis_source.contains("magnitude: number"));
        assert!(result
            .analysis_source
            .contains("measure: ((message: any) -> (any, boolean))"));
        assert!(result
            .origins
            .iter()
            .any(|origin| origin.kind == LuaCatsOriginKind::DynamicBoundary));
        assert!(!result.analysis_source.contains("goto"));
        assert!(!result.analysis_source.contains("0x1.fp3"));
        assert_origins(&result, STATIC_LUAJIT_SOURCE);
        assert!(project_static("goto done\n::done::\nreturn 0x1p-2\n")
            .unwrap()
            .analysis_source
            .contains("Module(): number"));
        assert!(matches!(
            project_static("return 1LL\n"),
            Err(LuaCatsIssue::Unsupported { .. })
        ));
        assert!(matches!(
            project_static("local M = {}\ngoto done\nM.value = 1\n::done::\nreturn M\n"),
            Err(LuaCatsIssue::Unsupported { .. })
        ));
    }

    #[test]
    fn luacats_static_luajit_cdata_contract_keeps_literal_origin() {
        let module = module("src/legacy.lua", Some("src/legacy.lua"), "legacy");
        let project = |source| {
            project_static_lua_interface_for_target(
                LuaCatsInput {
                    module: &module,
                    declaration_path: &module.analysis_path,
                    source,
                    library: None,
                },
                LuaVersion::LuaJit,
            )
        };
        let source = "local token = 1ULL\nreturn { token = token }\n";
        let projection = project(source).unwrap();
        assert!(projection.analysis_source.contains("token: TuaLuaJitCdata"));
        assert!(projection.origins.iter().any(|origin| {
            &source[origin.source.clone()] == "1ULL"
                && projection.analysis_source[origin.projected.clone()].contains("TuaLuaJitCdata")
        }));
        assert!(matches!(
            project("---@alias TuaLuaJitCdata number\nreturn 1ULL\n"),
            Err(LuaCatsIssue::Unsupported { .. })
        ));
    }

    #[test]
    fn luacats_interface_does_not_fabricate_dynamic_export_shapes() {
        let source = r#"---@class Module
local Module = {}
local key = os.getenv("MODULE_KEY")
Module[key] = 7
return Module
"#;
        assert!(matches!(
            project(source),
            Err(LuaCatsIssue::Unsupported {
                source: Some(_),
                ..
            })
        ));
        let source = r#"---@param input number
local function compute(input)
  local result = input + 1
  return result
end
return { compute = compute }
"#;
        assert!(matches!(
            project(source),
            Err(LuaCatsIssue::Unsupported {
                source: Some(_),
                ..
            })
        ));
        assert_eq!(
            project("return { number = 1 }\n"),
            Err(LuaCatsIssue::NoContract)
        );
        assert_eq!(
            project("local incomplete = (\n"),
            Err(LuaCatsIssue::NoContract)
        );
        assert!(matches!(
            project("---@type number\nlocal incomplete = (\n"),
            Err(LuaCatsIssue::Parse(_))
        ));
        let source = r#"---@class Module
local Module = {}
populate(Module)
return Module
"#;
        assert!(matches!(
            project(source),
            Err(LuaCatsIssue::Unsupported {
                source: Some(_),
                ..
            })
        ));
    }

    #[test]
    fn luacats_interface_anonymous_method_retains_explicit_self() {
        let source = r#"---@class Module
local Module = {}

---@param self Self
---@return Self
Module.copy = function(self)
  return self
end

return Module
"#;
        let result = project(source).unwrap();
        assert!(result
            .analysis_source
            .contains("copy: ((self: Module) -> Module)"));
        assert!(result
            .origins
            .iter()
            .any(|origin| origin.kind == LuaCatsOriginKind::Receiver));
        assert_origins(&result, source);
    }

    #[test]
    fn luacats_declaration_key_is_source_only_prefix_and_path_confined() {
        let library = ProjectTypeLibrary::new("types/vendor", "vendor", "runtime.vendor");
        let path = Path::new("types/vendor/feature.lua");
        let source = "---@meta \"vendor.feature\"\nnot valid Lua!\n";
        let mapping = luacats_declared_module_key(path, source, &library).unwrap();
        assert_eq!(mapping.runtime_key, "runtime.vendor.feature");
        assert_eq!(&source[mapping.meta_source], "\"vendor.feature\"");
        assert!(matches!(
            luacats_declared_module_key(path, "---@meta vendorWrong.feature\n", &library),
            Err(LuaCatsIssue::InvalidMapping { .. })
        ));
        assert!(matches!(
            luacats_declared_module_key(Path::new("types/other/feature.lua"), source, &library),
            Err(LuaCatsIssue::InvalidMapping { .. })
        ));
        assert!(matches!(
            luacats_declared_module_key(
                path,
                "---@meta vendor.feature\n---@meta vendor.other\n",
                &library
            ),
            Err(LuaCatsIssue::InvalidMapping { .. })
        ));
    }

    #[cfg(feature = "luau-migration-spike")]
    #[test]
    fn luacats_generated_interfaces_drive_actual_upstream_checking() {
        use crate::analysis::luau_spike::{
            LuauModuleEdge, LuauProjectInput, LuauQuery, LuauSession, LuauSettings, LuauStatus,
        };
        use crate::vfs::{VfsSourceKind, VirtualFileSystem};

        let feel_path = "vendor/feel.lua";
        let timer_path = "vendor/timer.lua";
        let legacy_path = "src/legacy.lua";
        let jit_path = "src/jit.lua";
        let main_path = "src/main.tua";
        let feel = project_luacats_interface(LuaCatsInput {
            module: &module(feel_path, Some("src/lib/feel/init.lua"), "lib.feel"),
            declaration_path: Path::new(feel_path),
            source: include_str!("../../../../examples/love-tua/lib/feel/types/feel.lua"),
            library: None,
        })
        .unwrap();
        let timer = project_luacats_interface(LuaCatsInput {
            module: &module(
                timer_path,
                Some("src/libraries/hump/timer.lua"),
                "libraries.hump.timer",
            ),
            declaration_path: Path::new(timer_path),
            source: include_str!("../../../../examples/type-libraries/hump/timer.lua"),
            library: None,
        })
        .unwrap();
        let legacy = project(CONTRACT_SOURCE).unwrap();
        let jit = project_static(STATIC_LUAJIT_SOURCE).unwrap();
        let source = r#"--!strict
local Feel = require("lib.feel")
local Timer = require("libraries.hump.timer")
local Procedures = require("legacy")
local Jit = require("jit")
local magnitude = Jit.magnitude
local _, measured = Jit.measure("test")
local amount = Feel.amount("hit")
Feel.define("hit", { duration = 0.4 })
local timer = Timer.new()
timer:during(1, function(dt, remaining)
  local elapsed: number = dt
  local left: number = remaining
  print(elapsed, left)
end)
local choiceN = Procedures.choose(4)
local choiceS = Procedures.choose("one")
local echo = Procedures.identity({ hp = 4 })
local hp = echo.hp
local actor = Procedures.actor
local result, ok = actor:step(function(point)
  local id: number = point.id
  return id > 0
end, "static", "tail")
local first = actor.load("path")
local second = actor.load("path", "stream")
return { amount, choiceN, choiceS, hp, result, ok, first, second, magnitude, measured }
"#;
        let mut vfs = VirtualFileSystem::default();
        vfs.set_disk_file(main_path, source, VfsSourceKind::Tua);
        // This test checks the actual generated module surfaces. Project
        // integration owns immutable authored source overrides and original
        // source-map navigation separately; no runtime file is written.
        vfs.set_disk_file(feel_path, &feel.analysis_source, VfsSourceKind::Tua);
        vfs.set_disk_file(timer_path, &timer.analysis_source, VfsSourceKind::Tua);
        vfs.set_disk_file(legacy_path, &legacy.analysis_source, VfsSourceKind::Tua);
        vfs.set_disk_file(jit_path, &jit.analysis_source, VfsSourceKind::Tua);
        let paths = [main_path, feel_path, timer_path, legacy_path, jit_path].map(PathBuf::from);
        let edges = [
            ("lib.feel", feel_path),
            ("libraries.hump.timer", timer_path),
            ("legacy", legacy_path),
            ("jit", jit_path),
        ]
        .map(|(literal, target)| LuauModuleEdge {
            importer: main_path.into(),
            literal: literal.into(),
            target: target.into(),
        });
        let query = |id: &str, needle: &str, offset: usize, complete| {
            let before = &source[..source.find(needle).unwrap() + offset];
            LuauQuery {
                id: id.into(),
                position: crate::SourcePosition {
                    line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                    column: before.rsplit('\n').next().unwrap().chars().count() + 1,
                },
                operation: None,
                options: None,
                complete,
            }
        };
        let queries = [
            query("amount", "return { amount", "return { a".len(), false),
            query(
                "dt",
                "local elapsed: number = dt",
                "local elapsed: number = d".len(),
                false,
            ),
            query(
                "remaining",
                "local left: number = remaining",
                "local left: number = r".len(),
                false,
            ),
            query("id", "point.id", "point.".len(), true),
            query("hp", "echo.hp", "echo.".len(), true),
            query("choiceN", "choiceN, choiceS", 1, false),
            query("choiceS", "choiceN, choiceS", "choiceN, c".len(), false),
            query("first", "first, second", 1, false),
            query("second", "first, second", "first, s".len(), false),
            query("magnitude", "magnitude, measured", 1, false),
            query(
                "measured",
                "magnitude, measured",
                "magnitude, m".len(),
                false,
            ),
        ];
        let mut session = LuauSession::new();
        let mut check = |revision, vfs: &VirtualFileSystem, queries: &[LuauQuery]| {
            session
                .analyze(
                    LuauProjectInput {
                        revision,
                        snapshot: &vfs.snapshot(),
                        source_paths: &paths,
                        source_overrides: &[],
                        host_modules: &[],
                        allow_incomplete: false,
                        edges: &edges,
                        unresolved_requires: &[],
                        definitions: "",
                        settings: &LuauSettings::default(),
                        entry: Path::new(main_path),
                        queries,
                    },
                    None,
                )
                .unwrap_or_else(|error| panic!(
                    "{error:?}\nGenerated Feel:\n{}\nGenerated HUMP:\n{}\nGenerated class/overload module:\n{}\nGenerated LuaJIT module:\n{}",
                    feel.analysis_source, timer.analysis_source, legacy.analysis_source, jit.analysis_source,
                ))
        };
        let result = check(1, &vfs, &queries);
        assert_eq!(result.status, LuauStatus::Checked, "{result:?}");
        assert!(result.diagnostics.is_empty(), "{result:?}");
        for result in &result.queries {
            let expected = match result.id.as_str() {
                "choiceS" | "second" => "string",
                "measured" => "boolean",
                _ => "number",
            };
            assert_eq!(result.ty.as_deref(), Some(expected), "{result:?}");
        }
        let member = result
            .queries
            .iter()
            .find(|query| query.id == "id")
            .unwrap();
        assert_eq!(
            member.completions.get("id").and_then(Option::as_deref),
            Some("number")
        );
        let negative = source
            .replace("Feel.amount(\"hit\")", "Feel.amount(3)")
            .replace("timer:during(1", "timer:during(\"wrong\"")
            .replace(
                "local timer = Timer.new()",
                "local timer = Timer.new()\nTimer:clear()",
            )
            .replace("Procedures.choose(4)", "Procedures.choose(true)")
            .replace("local id: number = point.id", "local id: string = point.id")
            .replace(
                "actor.load(\"path\", \"stream\")",
                "actor.load(\"path\", \"invalid\")",
            );
        vfs.open_file(main_path, &negative, VfsSourceKind::Tua);
        let result = check(2, &vfs, &[]);
        assert_eq!(result.status, LuauStatus::Checked, "{result:?}");
        assert!(result.diagnostics.len() >= 6, "{result:?}");
        assert!(
            result
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.module == Path::new(main_path)),
            "{result:?}"
        );
    }
}
