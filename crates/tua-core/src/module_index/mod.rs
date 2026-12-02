use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use full_moon::ast::{
    self, Expression, Field, FunctionArgs, LastStmt, Prefix, Suffix, TableConstructor, Var,
};
use full_moon::node::Node;
use full_moon::visitors::Visitor;

use crate::ast_utils::{field_chain_before_first_call, plain_field_chain_from_var};
use crate::deprecation::{deprecated_declarations, Deprecation};
use crate::module_link::ModuleSpecifierKind;
use crate::must_use::must_use_paths;
use crate::parser::{LuaDocAnnotation, LuaDocAnnotationKind};
use crate::project_model::ProjectModel;
use crate::semantic::SemanticModel;
use crate::semantic_domains::BuiltinDomainRegistry;
use crate::source_text::function_name_table_field;
use crate::types::{
    build_type_environment, deduplicate_inferred_types, function_type_from_tua_signature,
    inferred_function_type_from_body, inferred_function_type_from_body_with_locals,
    FunctionParameter, FunctionType, TableField, Type, TypeEnvironment, TypedFunction,
};
use crate::{parse_lua_source, parse_tua_source, ParsedSource, SourceSpan};

const MAX_CACHED_REQUIRED_MODULE_EXPORTS: usize = 128;
const MAX_TRACKED_MODULE_DEPENDENCIES: usize = 512;

thread_local! {
    static REQUIRED_MODULE_EXPORT_CACHE: RefCell<BTreeMap<PathBuf, CachedRequiredModuleExports>> =
        const { RefCell::new(BTreeMap::new()) };
    // Oversized dependency graphs can still share work within one resolution
    // walk, without retaining unvalidated inputs across requests.
    static MODULE_EXPORT_WALK_CACHE: RefCell<BTreeMap<PathBuf, CachedRequiredModuleExports>> =
        const { RefCell::new(BTreeMap::new()) };
    static BATCH_EXPORTS: RefCell<Option<BTreeMap<PathBuf, Option<ModuleExports>>>> =
        const { RefCell::new(None) };
    static MODULE_EXPORT_CYCLE_REVISION: Cell<u64> = const { Cell::new(0) };
    #[cfg(test)]
    static MODULE_EXPORT_INFERENCE_COUNT: Cell<usize> = const { Cell::new(0) };
    static RESOLVING_MODULE_EXPORTS: RefCell<BTreeSet<PathBuf>> =
        const { RefCell::new(BTreeSet::new()) };
}

struct ModuleExportResolutionGuard(PathBuf);

impl Drop for ModuleExportResolutionGuard {
    fn drop(&mut self) {
        let finished = RESOLVING_MODULE_EXPORTS.with(|paths| {
            let mut paths = paths.borrow_mut();
            paths.remove(&self.0);
            paths.is_empty()
        });
        if finished {
            MODULE_EXPORT_WALK_CACHE.with(|cache| cache.borrow_mut().clear());
        }
    }
}

#[derive(Clone, Debug)]
struct CachedRequiredModuleExports {
    source: String,
    exports: Option<ModuleExports>,
    dependencies: Vec<ModuleDependencyInput>,
}

#[derive(Clone, Debug)]
struct ModuleDependencyInput {
    path: PathBuf,
    source: Arc<str>,
    literals: Vec<crate::module_link::ModuleSpecifierLiteral>,
    links: Vec<crate::ModuleLink>,
}

impl ModuleDependencyInput {
    fn is_current(&self) -> bool {
        if crate::input_limits::read_source(&self.path).ok().as_deref()
            != Some(self.source.as_ref())
        {
            return false;
        }
        self.literals.is_empty()
            || ProjectModel::load_for_path(&self.path).is_ok_and(|model| {
                crate::module_link::resolve_module_specifier_literals(
                    &self.path,
                    &self.literals,
                    &model,
                )
                .links
                    == self.links
            })
    }
}

// Capture both contents and resolution edges: file creation/deletion and a new
// higher-priority declaration can invalidate an unchanged importing source.
fn module_dependency_inputs(path: &Path, source: &str) -> Option<Vec<ModuleDependencyInput>> {
    let mut inputs = BTreeMap::new();
    let mut pending = vec![path.to_path_buf()];
    while let Some(current) = pending.pop() {
        if inputs.contains_key(&current) {
            continue;
        }
        if inputs.len() >= MAX_TRACKED_MODULE_DEPENDENCIES {
            return None;
        }
        let text: Arc<str> = if current == path {
            Arc::from(source)
        } else {
            Arc::from(crate::input_limits::read_source(&current).ok()?)
        };
        let literals = crate::module_link::module_specifier_literals(&text);
        let links = if literals.is_empty() {
            Vec::new()
        } else {
            let model = ProjectModel::load_for_path(&current).ok()?;
            crate::module_link::resolve_module_specifier_literals(&current, &literals, &model).links
        };
        pending.extend(
            links
                .iter()
                .map(|link| crate::vfs::normalize_path(&link.target)),
        );
        inputs.insert(
            current.clone(),
            ModuleDependencyInput {
                path: current,
                source: text,
                literals,
                links,
            },
        );
    }
    Some(inputs.into_values().collect())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModuleExports {
    pub path: PathBuf,
    pub value_type: Type,
    pub fields: BTreeMap<String, ModuleExportField>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModuleExportField {
    pub ty: Type,
    pub documentation: Option<String>,
    pub deprecation: Option<Deprecation>,
    pub must_use: bool,
    pub parameter_names: Vec<String>,
    pub parameter_documentation: Vec<Option<String>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequiredModule {
    pub module: String,
    pub kind: ModuleSpecifierKind,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequireBinding {
    pub alias: String,
    pub module: String,
    pub kind: ModuleSpecifierKind,
}

impl ModuleExports {
    pub fn field(&self, name: &str) -> Option<&Type> {
        self.fields.get(name).map(|field| &field.ty)
    }

    pub fn field_documentation(&self, name: &str) -> Option<&str> {
        self.fields
            .get(name)
            .and_then(|field| field.documentation.as_deref())
    }
}

pub fn require_bindings_for_parsed_source(parsed: &ParsedSource) -> Vec<RequireBinding> {
    require_bindings(parsed).into_values().collect()
}

pub fn required_module_for_receiver(
    parsed: &ParsedSource,
    receiver: &str,
) -> Option<RequiredModule> {
    let module = require_bindings(parsed).remove(receiver)?;
    let path = resolve_module_specifier(&parsed.path, &module.module, module.kind)?;

    Some(RequiredModule {
        module: module.module,
        kind: module.kind,
        path,
    })
}

pub fn required_module_exports_for_receiver(
    parsed: &ParsedSource,
    receiver: &str,
) -> Option<ModuleExports> {
    let required = required_module_for_receiver(parsed, receiver)?;

    required_module_exports_for_path(&required.path)
}

pub fn required_module_export_type_for_fields(
    parsed: &ParsedSource,
    receiver: &str,
    fields: &[String],
) -> Option<Type> {
    required_module_export_for_fields(parsed, receiver, fields).map(|field| field.ty)
}

pub fn required_module_export_for_fields(
    parsed: &ParsedSource,
    receiver: &str,
    fields: &[String],
) -> Option<ModuleExportField> {
    let exports = required_module_exports_for_receiver(parsed, receiver)?;

    exported_field_for_fields(&exports, fields)
}

pub fn exported_field_for_fields(
    exports: &ModuleExports,
    fields: &[String],
) -> Option<ModuleExportField> {
    let (first, rest) = fields.split_first()?;
    let field = exports.fields.get(first)?;

    if rest.is_empty() {
        return Some(field.clone());
    }

    export_field_type(&field.ty, rest).map(|ty| ModuleExportField {
        ty,
        documentation: None,
        deprecation: None,
        must_use: false,
        parameter_names: Vec::new(),
        parameter_documentation: Vec::new(),
    })
}

pub fn exported_type_for_fields(exports: &ModuleExports, fields: &[String]) -> Option<Type> {
    exported_field_for_fields(exports, fields).map(|field| field.ty)
}

pub fn resolve_required_module(current_path: &Path, module: &str) -> Option<PathBuf> {
    ProjectModel::load_for_path(current_path)
        .ok()
        .and_then(|model| model.resolve_required_module(current_path, module))
}

pub fn resolve_module_specifier(
    current_path: &Path,
    module: &str,
    kind: ModuleSpecifierKind,
) -> Option<PathBuf> {
    ProjectModel::load_for_path(current_path)
        .ok()
        .and_then(|model| match kind {
            ModuleSpecifierKind::Require => model.resolve_required_module(current_path, module),
            ModuleSpecifierKind::Import => model.resolve_imported_module(current_path, module),
        })
}

fn export_field_type(ty: &Type, fields: &[String]) -> Option<Type> {
    let mut current = ty.clone();

    for field in fields {
        current = export_table_field_type(&current, field)?;
    }

    Some(current)
}

pub(crate) fn export_table_field_type(ty: &Type, field: &str) -> Option<Type> {
    match ty {
        Type::Readonly(inner) => export_table_field_type(inner, field).map(Type::readonly),
        Type::Table(table) => table.semantic_field(field).map(|field| field.ty.clone()),
        Type::Union(types) => {
            let mut resolved = Vec::new();

            for ty in types {
                if let Some(field_ty) = export_table_field_type(ty, field) {
                    resolved.push(field_ty);
                }
            }

            match resolved.len() {
                0 => None,
                1 => resolved.into_iter().next(),
                _ => Some(Type::union(resolved)),
            }
        }
        Type::Any
        | Type::Alias(_)
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Dictionary { .. }
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

pub fn infer_module_exports(parsed: &ParsedSource) -> Option<ModuleExports> {
    let environment = build_type_environment(parsed).ok();

    infer_module_exports_with_optional_environment(parsed, environment.as_ref())
}

pub fn infer_module_exports_with_environment(
    parsed: &ParsedSource,
    environment: &TypeEnvironment,
) -> Option<ModuleExports> {
    infer_module_exports_with_optional_environment(parsed, Some(environment))
}

pub(crate) fn infer_module_exports_with_optional_environment(
    parsed: &ParsedSource,
    environment: Option<&TypeEnvironment>,
) -> Option<ModuleExports> {
    if parsed
        .path
        .extension()
        .is_some_and(|extension| extension == "tdialogue")
    {
        return Some(crate::dialogue::document_exports(&parsed.path));
    }
    let mut inferer = ExportInferer::new(parsed, environment);

    inferer.collect_top_level();
    inferer.exports()
}

fn parse_module_source(
    path: &Path,
    source: String,
) -> Result<ParsedSource, Vec<crate::Diagnostic>> {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("lua") => parse_lua_source(path, source),
        Some("tdialogue") => crate::dialogue_asset::parse_module_source(path, &source),
        _ => parse_tua_source(path, source),
    }
}

/// Share completed top-level fallback queries during one read-only CLI analysis pass.
pub fn with_build_module_exports<T>(analyze: impl FnOnce() -> T) -> T {
    struct Restore(Option<BTreeMap<PathBuf, Option<ModuleExports>>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            BATCH_EXPORTS.with(|cache| cache.replace(self.0.take()));
        }
    }
    let _restore = Restore(BATCH_EXPORTS.with(|cache| cache.replace(Some(BTreeMap::new()))));
    analyze()
}

pub(crate) fn required_module_exports_for_path(path: &Path) -> Option<ModuleExports> {
    if !BATCH_EXPORTS.with(|cache| cache.borrow().is_some())
        || !RESOLVING_MODULE_EXPORTS.with(|paths| paths.borrow().is_empty())
    {
        return resolve_required_module_exports(path);
    }
    if let Some(exports) = BATCH_EXPORTS.with(|cache| cache.borrow().as_ref()?.get(path).cloned()) {
        return exports;
    }
    let revision = MODULE_EXPORT_CYCLE_REVISION.with(Cell::get);
    let exports = resolve_required_module_exports(path);
    if revision == MODULE_EXPORT_CYCLE_REVISION.with(Cell::get) {
        BATCH_EXPORTS.with(|cache| {
            if let Some(cache) = cache.borrow_mut().as_mut() {
                if cache.len() < MAX_TRACKED_MODULE_DEPENDENCIES {
                    cache.insert(path.to_owned(), exports.clone());
                }
            }
        });
    }
    exports
}

fn resolve_required_module_exports(path: &Path) -> Option<ModuleExports> {
    let path = crate::vfs::normalize_path(path);
    let source = crate::input_limits::read_source(&path).ok()?;
    // Snapshots own project queries; this fallback validates all filesystem
    // inputs before reusing standalone import inference.
    let self_contained = path.extension().is_some_and(|ext| ext == "tdialogue")
        || crate::module_link::module_specifier_literals(&source).is_empty();

    if let Some(cached) = REQUIRED_MODULE_EXPORT_CACHE
        .with(|cache| {
            cache
                .borrow()
                .get(&path)
                .filter(|cached| cached.source == source)
                .cloned()
        })
        .filter(|cached| {
            cached
                .dependencies
                .iter()
                .all(ModuleDependencyInput::is_current)
        })
    {
        return cached.exports;
    }

    if !self_contained {
        if let Some(cached) = MODULE_EXPORT_WALK_CACHE.with(|cache| {
            cache
                .borrow()
                .get(&path)
                .filter(|cached| cached.source == source)
                .cloned()
        }) {
            return cached.exports;
        }
    }

    let (entered, cycle) = RESOLVING_MODULE_EXPORTS.with(|paths| {
        let mut paths = paths.borrow_mut();
        if paths.contains(&path) {
            (false, true)
        } else if paths.len() >= 32 {
            (false, false)
        } else {
            paths.insert(path.clone());
            (true, false)
        }
    });
    if !entered {
        // A real cycle makes every export inferred through that cycle
        // context-dependent, so none of the surrounding results are safe to
        // retain. Reaching the defensive depth bound is different: the
        // truncated `any` result is stable for the same dependency inputs and
        // may be memoized by the surrounding walk.
        if cycle {
            MODULE_EXPORT_CYCLE_REVISION
                .with(|revision| revision.set(revision.get().wrapping_add(1)));
        }
        return None;
    }
    let _guard = ModuleExportResolutionGuard(path.clone());
    let cycle_revision = MODULE_EXPORT_CYCLE_REVISION.with(Cell::get);
    #[cfg(test)]
    MODULE_EXPORT_INFERENCE_COUNT.with(|count| count.set(count.get() + 1));

    // Capture inputs before inference and validate them afterward. An edit
    // during inference must not stamp older exports with newer dependency text.
    let dependencies = if self_contained {
        Some(Vec::new())
    } else {
        module_dependency_inputs(&path, &source)
    };
    let exports = parse_module_source(&path, source.clone())
        .ok()
        .and_then(|parsed| infer_module_exports(&parsed));

    if cycle_revision == MODULE_EXPORT_CYCLE_REVISION.with(Cell::get) {
        if let Some(dependencies) = dependencies {
            if !dependencies.iter().all(ModuleDependencyInput::is_current) {
                return exports;
            }
            REQUIRED_MODULE_EXPORT_CACHE.with(|cache| {
                let mut cache = cache.borrow_mut();
                if cache.len() >= MAX_CACHED_REQUIRED_MODULE_EXPORTS {
                    cache.pop_first();
                }
                cache.insert(
                    path,
                    CachedRequiredModuleExports {
                        source,
                        exports: exports.clone(),
                        dependencies,
                    },
                );
            });
        } else {
            // Large walks still memoize within this query, without keeping
            // unvalidated dependencies across independent requests.
            MODULE_EXPORT_WALK_CACHE.with(|cache| {
                let mut cache = cache.borrow_mut();
                if cache.len() < MAX_CACHED_REQUIRED_MODULE_EXPORTS {
                    cache.insert(
                        path,
                        CachedRequiredModuleExports {
                            source,
                            exports: exports.clone(),
                            dependencies: Vec::new(),
                        },
                    );
                }
            });
        }
    }

    exports
}

fn require_bindings(parsed: &ParsedSource) -> BTreeMap<String, RequireBinding> {
    let mut bindings = BTreeMap::new();

    for stmt in parsed.ast.nodes().stmts() {
        let ast::Stmt::LocalAssignment(local) = stmt else {
            continue;
        };

        let names = local.names();
        let expressions = local.expressions().into_iter().collect::<Vec<_>>();

        for (name, expression) in names.iter().zip(expressions.iter()) {
            // An extracted field/call result is not an alias of the entire module.
            if matches!(expression, Expression::FunctionCall(call) if call.suffixes().count() != 1)
            {
                continue;
            }
            let Some((module, kind)) =
                module_specifier_from_expression(expression, names.len(), expressions.len())
            else {
                continue;
            };

            let alias = token_text(name);

            bindings.insert(
                alias.clone(),
                RequireBinding {
                    alias,
                    module,
                    kind,
                },
            );
        }
    }

    bindings
}

fn module_specifier_from_expression(
    expression: &Expression,
    name_count: usize,
    expression_count: usize,
) -> Option<(String, ModuleSpecifierKind)> {
    let Expression::FunctionCall(call) = expression else {
        return None;
    };
    let Prefix::Name(name) = call.prefix() else {
        return None;
    };

    let kind = match token_text(name).as_str() {
        "require" => ModuleSpecifierKind::Require,
        "import" if name_count == 1 && expression_count == 1 => ModuleSpecifierKind::Import,
        _ => return None,
    };

    let first_call = call.suffixes().find_map(|suffix| match suffix {
        Suffix::Call(call) => Some(call),
        _ => None,
    })?;
    let module = match crate::ast_utils::anonymous_call_arguments(first_call) {
        Some(FunctionArgs::Parentheses { arguments, .. }) => {
            let Expression::String(module) = arguments.iter().next()? else {
                return None;
            };
            unquote_string(&module.to_string())
        }
        Some(FunctionArgs::String(module)) if kind == ModuleSpecifierKind::Require => {
            unquote_string(&module.to_string())
        }
        _ => return None,
    };

    if kind == ModuleSpecifierKind::Import && !is_static_import_specifier(&module) {
        return None;
    }

    Some((module, kind))
}

fn is_static_import_specifier(module: &str) -> bool {
    is_child_relative_import_specifier(module) || is_project_import_specifier(module)
}

fn is_child_relative_import_specifier(module: &str) -> bool {
    module.starts_with("./") && !has_parent_path_component(module)
}

fn is_project_import_specifier(module: &str) -> bool {
    !module.is_empty() && !module.starts_with('.') && !has_parent_path_component(module)
}

fn has_parent_path_component(module: &str) -> bool {
    Path::new(module)
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
}

#[derive(Default)]
struct ReferencedLocalNames(BTreeSet<String>);

impl Visitor for ReferencedLocalNames {
    fn visit_var(&mut self, var: &Var) {
        if let Some(root) =
            plain_field_chain_from_var(var).and_then(|parts| parts.into_iter().next())
        {
            self.0.insert(root);
        }
    }

    fn visit_function_call(&mut self, call: &ast::FunctionCall) {
        if let Prefix::Name(name) = call.prefix() {
            self.0.insert(token_text(name));
        }
    }
}

#[derive(Clone)]
struct ExportInferer<'a> {
    parsed: &'a ParsedSource,
    environment: Option<&'a TypeEnvironment>,
    semantic_model: Option<Rc<SemanticModel<'a>>>,
    referenced_names: Rc<BTreeSet<String>>,
    code_field_docs: BTreeMap<String, Vec<&'a LuaDocAnnotation>>,
    locals: BTreeMap<String, Type>,
    function_docs: BTreeMap<String, String>,
    deprecations: BTreeMap<String, Deprecation>,
    must_use_paths: std::collections::BTreeSet<Vec<String>>,
    function_parameter_names: BTreeMap<String, Vec<String>>,
    function_parameter_docs: BTreeMap<String, Vec<Option<String>>>,
    table_members: BTreeMap<String, BTreeMap<String, ModuleExportField>>,
    method_members: BTreeMap<String, std::collections::BTreeSet<String>>,
    local_aliases: BTreeMap<String, String>,
    return_expr: Option<&'a Expression>,
}

impl<'a> ExportInferer<'a> {
    fn new(parsed: &'a ParsedSource, environment: Option<&'a TypeEnvironment>) -> Self {
        let mut referenced_names = ReferencedLocalNames::default();
        referenced_names.visit_ast(&parsed.ast);
        let deprecations = deprecated_declarations(parsed)
            .into_iter()
            .filter(|declaration| {
                matches!(
                    declaration.kind,
                    crate::hir::HirSymbolKind::Local | crate::hir::HirSymbolKind::Function
                )
            })
            .map(|declaration| (declaration.path.join("."), declaration.deprecation))
            .collect();
        let must_use_paths = must_use_paths(parsed);

        Self {
            parsed,
            environment,
            semantic_model: environment
                .map(|environment| Rc::new(SemanticModel::new(parsed, environment))),
            referenced_names: Rc::new(referenced_names.0),
            code_field_docs: lua_doc_code_field_annotations(parsed),
            locals: BTreeMap::new(),
            function_docs: BTreeMap::new(),
            deprecations,
            must_use_paths,
            function_parameter_names: BTreeMap::new(),
            function_parameter_docs: BTreeMap::new(),
            table_members: BTreeMap::new(),
            method_members: BTreeMap::new(),
            local_aliases: BTreeMap::new(),
            return_expr: None,
        }
    }

    fn collect_top_level(&mut self) {
        if let Some(environment) = &self.environment {
            for function in environment.functions() {
                let Some(name) = &function.name else {
                    continue;
                };

                if let Some((table, field)) = name.split_once('.') {
                    let ty = self.resolve_export_type(&typed_function_type(function));

                    self.table_members
                        .entry(table.trim().to_owned())
                        .or_default()
                        .insert(
                            field.trim().to_owned(),
                            ModuleExportField {
                                ty,
                                documentation: function.documentation.clone(),
                                deprecation: self.deprecations.get(name).cloned(),
                                must_use: self
                                    .must_use_paths
                                    .contains(&normalized_export_path(name)),
                                parameter_names: parameter_names(function),
                                parameter_documentation: parameter_documentation(function),
                            },
                        );
                } else {
                    if let Some(documentation) = &function.documentation {
                        self.function_docs
                            .entry(name.clone())
                            .or_insert_with(|| documentation.clone());
                    }

                    self.function_parameter_docs
                        .entry(name.clone())
                        .or_insert_with(|| parameter_documentation(function));
                    self.function_parameter_names
                        .entry(name.clone())
                        .or_insert_with(|| parameter_names(function));
                }
            }
        }

        for stmt in self.parsed.ast.nodes().stmts() {
            self.collect_stmt(stmt);
            if let ast::Stmt::LocalFunction(function) = stmt {
                if let Some(position) = function.start_position() {
                    if let Some(plain) = crate::source_text::leading_doc_comment(
                        &self.parsed.source,
                        position.line(),
                    ) {
                        let name = token_text(function.name());
                        let docs = self.function_docs.entry(name).or_default();
                        *docs = if docs.is_empty() {
                            plain
                        } else {
                            format!("{plain}\n{docs}")
                        };
                    }
                }
            }
        }

        if let Some(LastStmt::Return(return_stmt)) = self.parsed.ast.nodes().last_stmt() {
            self.return_expr = return_stmt.returns().iter().next();
        }
    }

    fn collect_stmt(&mut self, stmt: &'a ast::Stmt) {
        match stmt {
            ast::Stmt::Assignment(assignment) => {
                for (var, expression) in assignment.variables().iter().zip(assignment.expressions())
                {
                    let Some(parts) = plain_field_chain_from_var(var) else {
                        continue;
                    };
                    if let [name] = parts.as_slice() {
                        self.update_local_alias(name, expression);
                        continue;
                    }
                    self.collect_table_member_assignment(&parts, expression);
                }
            }
            ast::Stmt::FunctionDeclaration(function) => {
                let function_name = function.name().to_string();
                if let Some((table, field, is_method)) = function_name_table_field(&function_name) {
                    if is_method {
                        self.method_members
                            .entry(table.clone())
                            .or_default()
                            .insert(field.clone());
                    }
                    let mut inferred = self
                        .environment
                        .map(|environment| {
                            inferred_function_type_from_body(
                                self.parsed,
                                environment,
                                function.body(),
                            )
                        })
                        .unwrap_or_else(|| function_type_from_body(function.body()));
                    if is_method {
                        if let Type::Function(signature) = &mut inferred {
                            signature
                                .parameters
                                .insert(0, FunctionParameter::named("self", Type::Any));
                            signature.required_parameter_count += 1;
                        }
                    }
                    let entry = self
                        .table_members
                        .entry(table.clone())
                        .or_default()
                        .entry(field.clone())
                        .or_insert_with(|| ModuleExportField {
                            ty: inferred.clone(),
                            documentation: None,
                            deprecation: self
                                .deprecations
                                .get(&function_name.replace(':', "."))
                                .cloned(),
                            must_use: self
                                .must_use_paths
                                .contains(&normalized_export_path(&function_name)),
                            parameter_names: parameter_names_from_body(function.body()),
                            parameter_documentation: Vec::new(),
                        });

                    if function_returns_unresolved(&entry.ty)
                        && !function_returns_unresolved(&inferred)
                    {
                        entry.ty = inferred;
                    }
                }
            }
            ast::Stmt::LocalAssignment(local) => {
                for (name, expression) in local.names().iter().zip(local.expressions()) {
                    let explicit_contract = node_span(name).is_some_and(|span| {
                        self.environment.is_some_and(|environment| {
                            environment.has_local_contract_at(span.start)
                        })
                    });
                    let name = token_text(name);
                    self.update_local_alias(&name, expression);
                    if explicit_contract {
                        continue;
                    }
                    // Module aliases that no expression reads cannot affect the
                    // exported shape. Avoid resolving their imports a second
                    // time while indexing this file's exports.
                    if !self.referenced_names.contains(&name)
                        && module_specifier_from_expression(
                            expression,
                            local.names().len(),
                            local.expressions().len(),
                        )
                        .is_some()
                    {
                        continue;
                    }
                    let inferred = self.infer_expression(expression);
                    if inferred != Type::Any {
                        self.locals.entry(name).or_insert(inferred);
                    }
                }
            }
            ast::Stmt::LocalFunction(function) => {
                let inferred = self
                    .environment
                    .map(|environment| {
                        inferred_function_type_from_body_with_locals(
                            self.parsed,
                            environment,
                            function.body(),
                            &self.locals,
                        )
                    })
                    .unwrap_or_else(|| function_type_from_body(function.body()));
                self.locals
                    .entry(token_text(function.name()))
                    .or_insert(inferred);
            }
            ast::Stmt::If(if_stmt) => self.collect_conditional_members(if_stmt),
            _ => {}
        }
    }

    fn collect_conditional_members(&mut self, if_stmt: &'a ast::If) {
        let baseline = self.table_members.clone();
        let mut branches = vec![self.members_after_block(if_stmt.block())];

        if let Some(else_ifs) = if_stmt.else_if() {
            branches.extend(
                else_ifs
                    .iter()
                    .map(|else_if| self.members_after_block(else_if.block())),
            );
        }

        if let Some(else_block) = if_stmt.else_block() {
            branches.push(self.members_after_block(else_block));
        } else {
            branches.push(baseline);
        }

        self.table_members = merge_conditional_members(branches);
    }

    fn members_after_block(
        &self,
        block: &'a ast::Block,
    ) -> BTreeMap<String, BTreeMap<String, ModuleExportField>> {
        let mut branch = self.clone();
        for stmt in block.stmts() {
            branch.collect_stmt(stmt);
        }
        branch.table_members
    }

    fn collect_table_member_assignment(&mut self, parts: &[String], expression: &Expression) {
        let Some((table, fields)) = parts.split_first() else {
            return;
        };
        let Some((field, nested)) = fields.split_first() else {
            return;
        };
        let table = self.canonical_local(table);
        let ty = self.infer_expression(expression);
        let members = self.table_members.entry(table).or_default();
        let entry = members
            .entry(field.clone())
            .or_insert_with(|| ModuleExportField {
                ty: Type::empty_table(),
                documentation: None,
                deprecation: None,
                must_use: false,
                parameter_names: Vec::new(),
                parameter_documentation: Vec::new(),
            });

        if nested.is_empty() {
            entry.ty = ty;
            entry.deprecation = self.deprecations.get(&parts.join(".")).cloned();
            entry.must_use = self.must_use_paths.contains(parts);
        } else {
            if !matches!(entry.ty, Type::Table(_)) {
                entry.ty = Type::empty_table();
            }
            if let Type::Table(table) = &mut entry.ty {
                table.insert_field_path(nested, ty);
            }
        }
    }

    fn exports(&mut self) -> Option<ModuleExports> {
        let expression = self.return_expr?;
        let (value_type, mut fields) = match expression {
            Expression::TableConstructor(table) => {
                let fields = self.infer_table_fields(table);
                (table_type_from_export_fields(&fields), fields)
            }
            Expression::Var(Var::Name(name)) => {
                let name = self.canonical_local(&token_text(name));
                let mut fields = self.fields_for_returned_local(&name);
                enrich_self_index_constructor_returns(&mut fields, self.method_members.get(&name));
                let value_type = if fields.is_empty() {
                    self.local_type(&name).unwrap_or(Type::Any)
                } else {
                    table_type_from_export_fields(&fields)
                };
                (value_type, fields)
            }
            Expression::Parentheses { expression, .. } => match expression.as_ref() {
                Expression::TableConstructor(table) => {
                    let fields = self.infer_table_fields(table);
                    (table_type_from_export_fields(&fields), fields)
                }
                Expression::Var(Var::Name(name)) => {
                    let name = self.canonical_local(&token_text(name));
                    let mut fields = self.fields_for_returned_local(&name);
                    enrich_self_index_constructor_returns(
                        &mut fields,
                        self.method_members.get(&name),
                    );
                    let value_type = if fields.is_empty() {
                        self.local_type(&name).unwrap_or(Type::Any)
                    } else {
                        table_type_from_export_fields(&fields)
                    };
                    (value_type, fields)
                }
                _ => (self.infer_expression(expression), BTreeMap::new()),
            },
            _ => (self.infer_expression(expression), BTreeMap::new()),
        };

        if fields.is_empty() && matches!(value_type, Type::Table(_)) {
            collect_table_fields(&value_type, &mut fields);
        }
        (!fields.is_empty() || module_value_is_informative(&value_type)).then(|| ModuleExports {
            path: self.parsed.path.clone(),
            value_type,
            fields,
        })
    }

    fn fields_for_returned_local(&mut self, name: &str) -> BTreeMap<String, ModuleExportField> {
        let mut fields = BTreeMap::new();

        if let Some(ty) = self.local_type(name) {
            collect_table_fields(&ty, &mut fields);
        }

        if let Some(members) = self.table_members.get(name) {
            fields.extend(members.clone());
        }

        fields
    }

    fn infer_table_fields(
        &mut self,
        table: &TableConstructor,
    ) -> BTreeMap<String, ModuleExportField> {
        table
            .fields()
            .iter()
            .filter_map(|field| {
                let Field::NameKey { key, value, .. } = field else {
                    return None;
                };
                let name = token_text(key);
                let lua_doc_export = self.lua_doc_function_export_for_field(field);
                let documentation = self.field_documentation(field).or_else(|| {
                    let Expression::Var(Var::Name(name)) = &**value else {
                        return None;
                    };

                    self.function_docs.get(&token_text(name)).cloned()
                });
                let parameter_documentation = lua_doc_export
                    .as_ref()
                    .map(|export| export.parameter_documentation.clone())
                    .or_else(|| {
                        let Expression::Var(Var::Name(name)) = &**value else {
                            return None;
                        };

                        self.function_parameter_docs.get(&token_text(name)).cloned()
                    })
                    .unwrap_or_default();
                let parameter_names = lua_doc_export
                    .as_ref()
                    .map(|export| export.parameter_names.clone())
                    .or_else(|| {
                        let Expression::Function(function) = &**value else {
                            return None;
                        };

                        Some(parameter_names_from_body(function.body()))
                    })
                    .or_else(|| {
                        let Expression::Var(Var::Name(name)) = &**value else {
                            return None;
                        };

                        self.function_parameter_names
                            .get(&token_text(name))
                            .cloned()
                    })
                    .unwrap_or_default();
                let ty = lua_doc_export
                    .map(|export| export.ty)
                    .unwrap_or_else(|| self.infer_expression(value));
                let deprecation = self.field_deprecation(field).or_else(|| {
                    let Expression::Var(Var::Name(name)) = &**value else {
                        return None;
                    };

                    self.deprecations.get(&token_text(name)).cloned()
                });
                let must_use = self.field_must_use(field)
                    || matches!(&**value, Expression::Var(Var::Name(name)) if self.must_use_paths.contains(&vec![token_text(name)]));

                Some((
                    name,
                    ModuleExportField {
                        ty,
                        documentation,
                        deprecation,
                        must_use,
                        parameter_names,
                        parameter_documentation,
                    },
                ))
            })
            .collect()
    }

    fn infer_expression(&mut self, expression: &Expression) -> Type {
        match expression {
            Expression::Number(_) => Type::number(),
            Expression::String(_) => Type::string(),
            Expression::Symbol(symbol) => match token_text(symbol).as_str() {
                "true" | "false" => Type::boolean(),
                "nil" => Type::nil(),
                _ => Type::Any,
            },
            Expression::TableConstructor(table) => self.infer_table_type(table),
            Expression::Function(function) => self
                .environment
                .map(|environment| {
                    inferred_function_type_from_body(self.parsed, environment, function.body())
                })
                .unwrap_or_else(|| function_type_from_body(function.body())),
            Expression::FunctionCall(call)
                if self.parsed.raw.language == crate::ParsedLanguage::Tua =>
            {
                if let Some(parts) = field_chain_before_first_call(call) {
                    if (parts.as_slice() == ["Dialogue", "context"]
                        || parts.as_slice() == ["Dialogue", "events"]
                        || parts.as_slice() == ["Dialogue", "actions"])
                        && node_span(call).is_some_and(|span| {
                            !crate::scope::scope_map_parsed_source(self.parsed)
                                .has_non_builtin_binding_at("Dialogue", span.start)
                        })
                    {
                        let argument = crate::save::first_argument(call)
                            .map(|argument| self.infer_expression(argument));
                        if let Some(ty) =
                            crate::dialogue::inferred_factory(&parts, argument.as_ref())
                        {
                            return ty;
                        }
                    }
                    if parts
                        .first()
                        .is_some_and(|part| part == crate::save::MODULE_NAME)
                        && node_span(call).is_some_and(|span| {
                            !crate::scope::scope_map_parsed_source(self.parsed)
                                .has_non_builtin_binding_at(crate::save::MODULE_NAME, span.start)
                        })
                    {
                        let argument = call
                            .suffixes()
                            .find_map(|suffix| {
                                match crate::ast_utils::anonymous_suffix_arguments(suffix) {
                                    Some(FunctionArgs::Parentheses { arguments, .. }) => {
                                        arguments.iter().next()
                                    }
                                    _ => None,
                                }
                            })
                            .map(|argument| self.infer_expression(argument));
                        if let Some(ty) =
                            crate::save::inferred_call_return(&parts, argument.as_ref(), call)
                        {
                            return ty;
                        }
                    }
                }
                self.semantic_model
                    .as_ref()
                    .and_then(|semantic| {
                        let position = node_span(expression)?.start;
                        semantic.type_of_expression_return(expression, position, 0)
                    })
                    .map(|ty| self.resolve_export_type(&ty))
                    .unwrap_or(Type::Any)
            }
            Expression::FunctionCall(_) | Expression::Var(Var::Expression(_)) => self
                .semantic_model
                .as_ref()
                .and_then(|semantic| {
                    let position = node_span(expression)?.start;
                    semantic.type_of_expression_return(expression, position, 0)
                })
                .map(|ty| self.resolve_export_type(&ty))
                .unwrap_or(Type::Any),
            Expression::Parentheses { expression, .. } => self.infer_expression(expression),
            Expression::Var(Var::Name(name)) => {
                self.local_type(&token_text(name)).unwrap_or(Type::Any)
            }
            _ => Type::Any,
        }
    }

    fn infer_table_type(&mut self, table: &TableConstructor) -> Type {
        let mut fields = Vec::new();
        let mut array_items = Vec::new();

        for field in table.fields() {
            match field {
                Field::NameKey { key, value, .. } => {
                    fields.push((
                        token_text(key),
                        TableField::required(self.infer_expression(value)),
                    ));
                }
                Field::ExpressionKey { key, value, .. } => {
                    let ty = self.infer_expression(value);

                    if let Some(key) = string_literal_expression(key) {
                        fields.push((key, TableField::required(ty)));
                    } else if expression_is_number(key) {
                        array_items.push(ty);
                    }
                }
                Field::NoKey(value) => {
                    array_items.push(self.infer_expression(value));
                }
                _ => {}
            }
        }

        table_or_array_type(fields, array_items)
    }

    fn local_type(&mut self, name: &str) -> Option<Type> {
        let name = self.canonical_local(name);
        if let Some(ty) = self
            .environment
            .and_then(|environment| environment.class_value_type(&name))
        {
            let ty = self.resolve_export_type(&ty);
            self.locals.insert(name.clone(), ty.clone());

            return Some(ty);
        }

        if let Some(function) = self
            .environment
            .and_then(|environment| environment.function(&name))
        {
            let ty = self.resolve_export_type(&typed_function_type(function));
            if function_returns_unresolved(&ty) {
                if let Some(inferred) = self.locals.get(&name) {
                    if !function_returns_unresolved(inferred) {
                        return Some(inferred.clone());
                    }
                }
            }

            self.locals.insert(name.clone(), ty.clone());

            return Some(ty);
        }

        if let Some(ty) = self.locals.get(&name).cloned() {
            return Some(ty);
        }

        let ty = self
            .environment
            .and_then(|environment| environment.local(&name))
            .map(|ty| self.resolve_export_type(ty))?;

        self.locals.insert(name, ty.clone());

        Some(ty)
    }

    fn update_local_alias(&mut self, name: &str, expression: &Expression) {
        self.invalidate_aliases_to(name);
        let target = match expression {
            Expression::Var(Var::Name(target)) => Some(token_text(target)),
            Expression::Parentheses { expression, .. } => match expression.as_ref() {
                Expression::Var(Var::Name(target)) => Some(token_text(target)),
                _ => None,
            },
            _ => None,
        };

        if let Some(target) = target {
            let target = self.canonical_local(&target);
            if target != name {
                self.local_aliases.insert(name.to_owned(), target);
                return;
            }
        }

        self.local_aliases.remove(name);
    }

    fn invalidate_aliases_to(&mut self, name: &str) {
        let aliases = self
            .local_aliases
            .keys()
            .filter(|alias| self.canonical_local(alias) == name)
            .cloned()
            .collect::<Vec<_>>();

        for alias in aliases {
            self.local_aliases.remove(&alias);
        }
    }

    fn canonical_local(&self, name: &str) -> String {
        let mut current = name;
        for _ in 0..16 {
            let Some(next) = self.local_aliases.get(current) else {
                break;
            };
            if next == current {
                break;
            }
            current = next;
        }
        current.to_owned()
    }

    fn lua_doc_function_export_for_field(&self, field: &Field) -> Option<ModuleExportField> {
        let Field::NameKey { key, value, .. } = field else {
            return None;
        };
        let body = function_body_from_expression(value)?;
        let docs = self.lua_doc_annotations_for_field(&token_text(key), field);

        if !docs.iter().any(|annotation| {
            matches!(
                annotation.kind,
                LuaDocAnnotationKind::Param(_) | LuaDocAnnotationKind::Return(_)
            )
        }) {
            return None;
        }

        let param_annotations = lua_doc_param_annotations(&docs);
        let parameters = body
            .parameters()
            .iter()
            .filter_map(|parameter| {
                let ast::Parameter::Name(name) = parameter else {
                    return None;
                };

                let name = token_text(name);
                Some(
                    param_annotations
                        .get(&name)
                        .map(|annotation| type_from_lua_doc_type(&annotation.0.ty))
                        .unwrap_or(Type::Any),
                )
            })
            .collect::<Vec<_>>();
        let parameter_documentation = body
            .parameters()
            .iter()
            .filter_map(|parameter| {
                let ast::Parameter::Name(name) = parameter else {
                    return None;
                };

                Some(
                    param_annotations
                        .get(&token_text(name))
                        .and_then(|annotation| annotation.1.clone()),
                )
            })
            .collect::<Vec<_>>();
        let return_types = docs
            .iter()
            .find_map(|annotation| match &annotation.kind {
                LuaDocAnnotationKind::Return(return_annotation) => Some(
                    return_annotation
                        .returns
                        .iter()
                        .map(|return_type| type_from_lua_doc_type(&return_type.ty))
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .filter(|returns| !returns.is_empty())
            .unwrap_or_else(|| vec![Type::Any]);

        let required_parameter_count = crate::types::lua_doc_required_parameter_count(
            body.parameters().iter().filter_map(|parameter| {
                let ast::Parameter::Name(name) = parameter else {
                    return None;
                };
                Some(param_annotations.get(&token_text(name)).map(|doc| doc.0))
            }),
        );

        Some(ModuleExportField {
            ty: Type::function_returns_with_required(
                parameters,
                required_parameter_count,
                return_types,
            ),
            documentation: self.field_documentation(field),
            deprecation: self.field_deprecation(field),
            must_use: self.field_must_use(field),
            parameter_names: parameter_names_from_body(body),
            parameter_documentation,
        })
    }

    fn field_documentation(&self, field: &Field) -> Option<String> {
        let Field::NameKey { key, .. } = field else {
            return None;
        };
        let docs = self.lua_doc_annotations_for_field(&token_text(key), field);
        let documentation = docs
            .iter()
            .filter(|annotation| !matches!(annotation.kind, LuaDocAnnotationKind::Deprecated(_)))
            .filter_map(|annotation| annotation.documentation.as_deref())
            .collect::<Vec<_>>();

        (!documentation.is_empty()).then(|| documentation.join("\n"))
    }

    fn field_deprecation(&self, field: &Field) -> Option<Deprecation> {
        let Field::NameKey { key, .. } = field else {
            return None;
        };
        let docs = self.lua_doc_annotations_for_field(&token_text(key), field);

        Deprecation::from_annotations(&docs)
    }

    fn field_must_use(&self, field: &Field) -> bool {
        let Field::NameKey { key, .. } = field else {
            return false;
        };
        self.lua_doc_annotations_for_field(&token_text(key), field)
            .iter()
            .any(|annotation| matches!(annotation.kind, LuaDocAnnotationKind::NoDiscard(_)))
    }

    fn lua_doc_annotations_for_field(
        &self,
        name: &str,
        field: &Field,
    ) -> Vec<&'a LuaDocAnnotation> {
        let docs = node_span(field)
            .and_then(|span| first_code_line_span(self.parsed, span))
            .map(|span| leading_lua_doc_annotations(self.parsed, span.start.line))
            .unwrap_or_default();

        if !docs.is_empty() {
            return docs;
        }

        self.code_field_docs.get(name).cloned().unwrap_or_default()
    }

    fn resolve_export_type(&self, ty: &Type) -> Type {
        let Some(environment) = &self.environment else {
            return ty.clone();
        };

        resolve_export_aliases(self.parsed, environment, ty)
    }
}

fn collect_table_fields(ty: &Type, fields: &mut BTreeMap<String, ModuleExportField>) {
    match ty {
        Type::Readonly(inner) => {
            let mut nested = BTreeMap::new();
            collect_table_fields(inner, &mut nested);
            fields.extend(nested.into_iter().map(|(name, mut field)| {
                field.ty = Type::readonly(field.ty);
                (name, field)
            }));
        }
        Type::Table(table) => {
            fields.extend(table.fields().map(|(name, field)| {
                (
                    name.to_owned(),
                    ModuleExportField {
                        ty: field.ty.clone(),
                        documentation: None,
                        deprecation: None,
                        must_use: false,
                        parameter_names: Vec::new(),
                        parameter_documentation: Vec::new(),
                    },
                )
            }));
        }
        Type::Union(types) => {
            for ty in types {
                collect_table_fields(ty, fields);
            }
        }
        Type::Any
        | Type::Alias(_)
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Dictionary { .. }
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => {}
    }
}

fn module_value_is_informative(ty: &Type) -> bool {
    match ty {
        Type::Any => false,
        Type::Table(table) => !table.is_plain_empty(),
        _ => true,
    }
}

fn normalized_export_path(name: &str) -> Vec<String> {
    name.replace(':', ".")
        .split('.')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn function_returns_unresolved(ty: &Type) -> bool {
    let Type::Function(function) = ty else {
        return false;
    };

    fn unresolved(ty: &Type) -> bool {
        match ty {
            Type::Any => true,
            Type::Union(types) => types.iter().any(unresolved),
            _ => false,
        }
    }
    function.return_types_or_any().iter().any(unresolved)
}

fn enrich_self_index_constructor_returns(
    fields: &mut BTreeMap<String, ModuleExportField>,
    method_names: Option<&std::collections::BTreeSet<String>>,
) {
    if !fields.contains_key("__index") {
        return;
    }

    let instance_fields = method_names
        .into_iter()
        .flatten()
        .filter_map(|name| {
            let field = fields.get(name)?;
            matches!(field.ty, Type::Function(_))
                .then(|| (name.clone(), TableField::required(field.ty.clone())))
        })
        .collect::<Vec<_>>();
    let Some(constructor) = fields.get_mut("new") else {
        return;
    };
    let Type::Function(function) = &mut constructor.ty else {
        return;
    };

    for return_type in &mut function.return_types {
        let Type::Table(table) = return_type else {
            continue;
        };
        for (name, field) in &instance_fields {
            table.insert(name.clone(), field.clone());
        }
    }

    if let Some(first) = function.return_types.first().cloned() {
        *function.return_type = first;
    }
}

fn merge_conditional_members(
    branches: Vec<BTreeMap<String, BTreeMap<String, ModuleExportField>>>,
) -> BTreeMap<String, BTreeMap<String, ModuleExportField>> {
    let mut roots = BTreeMap::<String, BTreeMap<String, ModuleExportField>>::new();
    let root_names = branches
        .iter()
        .flat_map(|branch| branch.keys().cloned())
        .collect::<std::collections::BTreeSet<_>>();

    for root in root_names {
        let field_names = branches
            .iter()
            .filter_map(|branch| branch.get(&root))
            .flat_map(|fields| fields.keys().cloned())
            .collect::<std::collections::BTreeSet<_>>();
        let mut merged_fields = BTreeMap::new();

        for field in field_names {
            let template = branches
                .iter()
                .find_map(|branch| branch.get(&root)?.get(&field))
                .cloned()
                .expect("conditional field should have a source branch");
            let types = branches
                .iter()
                .map(|branch| {
                    branch
                        .get(&root)
                        .and_then(|fields| fields.get(&field))
                        .map(|field| field.ty.clone())
                        .unwrap_or_else(Type::nil)
                })
                .collect::<Vec<_>>();
            let mut merged = template;
            merged.ty = union_types(types);
            merged_fields.insert(field, merged);
        }

        roots.insert(root, merged_fields);
    }

    roots
}

fn table_type_from_export_fields(fields: &BTreeMap<String, ModuleExportField>) -> Type {
    Type::table(
        fields
            .iter()
            .map(|(name, field)| (name.clone(), TableField::required(field.ty.clone()))),
    )
}

fn resolve_export_aliases(parsed: &ParsedSource, environment: &TypeEnvironment, ty: &Type) -> Type {
    resolve_export_aliases_inner(
        parsed,
        environment,
        ty,
        true,
        &mut std::collections::BTreeSet::new(),
    )
}

fn resolve_export_aliases_inner(
    parsed: &ParsedSource,
    environment: &TypeEnvironment,
    ty: &Type,
    expand_non_class_alias: bool,
    visiting: &mut std::collections::BTreeSet<String>,
) -> Type {
    match ty {
        Type::Readonly(inner) => Type::readonly(resolve_export_aliases_inner(
            parsed,
            environment,
            inner,
            expand_non_class_alias,
            visiting,
        )),
        Type::Alias(name) => {
            if environment.alias(name).is_some_and(|resolved| {
                BuiltinDomainRegistry::with_ecs(true).defines_alias(name, resolved)
            }) {
                return ty.clone();
            }
            if !environment.is_class(name) && !expand_non_class_alias {
                // An imported instance alias may occur inside an exported
                // function signature. Keep ordinary aliases symbolic, but
                // carry nominal class identity across the next module hop.
                if !parsed.type_imports.is_empty() {
                    if let Some(nominal) = resolve_imported_nominal_alias(parsed, name) {
                        return nominal;
                    }
                }
                return ty.clone();
            }
            if !visiting.insert(name.clone()) {
                return nominal_alias_stub(environment, name).unwrap_or(Type::Any);
            }

            let resolved = if environment.is_class(name) {
                environment.alias(name).cloned()
            } else {
                Some(environment.resolve_aliases(ty))
            };
            let result = resolved
                .filter(|resolved| resolved != ty)
                .map(|resolved| {
                    resolve_export_aliases_inner(parsed, environment, &resolved, false, visiting)
                })
                .unwrap_or_else(|| ty.clone());
            visiting.remove(name);

            result
        }
        Type::Function(function) => {
            let parameters = function
                .parameters
                .iter()
                .map(|parameter| FunctionParameter {
                    documentation: parameter.documentation.clone(),
                    name: parameter.name.clone(),
                    ty: resolve_export_aliases_inner(
                        parsed,
                        environment,
                        &parameter.ty,
                        false,
                        visiting,
                    ),
                })
                .collect::<Vec<_>>();
            let vararg_type = function
                .vararg_type
                .as_deref()
                .map(|ty| resolve_export_aliases_inner(parsed, environment, ty, false, visiting));
            let return_types = function
                .return_types_or_any()
                .iter()
                .map(|ty| resolve_export_aliases_inner(parsed, environment, ty, false, visiting))
                .collect::<Vec<_>>();
            let guarded = function.guarded_return_types.as_ref().map(|types| {
                types
                    .iter()
                    .map(|ty| {
                        resolve_export_aliases_inner(parsed, environment, ty, false, visiting)
                    })
                    .collect()
            });

            let overloads = function
                .overloads
                .iter()
                .map(|overload| {
                    let Type::Function(overload) = resolve_export_aliases_inner(
                        parsed,
                        environment,
                        &Type::Function(overload.clone()),
                        false,
                        visiting,
                    ) else {
                        unreachable!()
                    };
                    overload
                })
                .collect::<Vec<_>>();
            Type::Function(
                FunctionType::new_signature(
                    parameters,
                    function.required_parameter_count,
                    vararg_type,
                    return_types,
                )
                .with_guarded_return_types(guarded)
                .with_overloads(overloads)
                .with_generic_parameters(function.generic_parameters.clone()),
            )
        }
        Type::Table(table) => {
            let mut resolved =
                crate::TableShape::from_fields(table.fields().map(|(name, field)| {
                    (
                        name.to_owned(),
                        TableField {
                            ty: resolve_export_aliases_inner(
                                parsed,
                                environment,
                                &field.ty,
                                false,
                                visiting,
                            ),
                            optional: field.optional,
                        },
                    )
                }));
            resolved.copy_semantic_metadata_from(table);

            Type::Table(resolved)
        }
        Type::Union(types) => Type::union(types.iter().map(|ty| {
            resolve_export_aliases_inner(parsed, environment, ty, expand_non_class_alias, visiting)
        })),
        Type::Array(item) => Type::array(resolve_export_aliases_inner(
            parsed,
            environment,
            item,
            expand_non_class_alias,
            visiting,
        )),
        Type::Tuple(items) => Type::tuple(items.iter().map(|ty| {
            resolve_export_aliases_inner(parsed, environment, ty, expand_non_class_alias, visiting)
        })),
        Type::Dictionary { key, value } => Type::dictionary(
            resolve_export_aliases_inner(
                parsed,
                environment,
                key,
                expand_non_class_alias,
                visiting,
            ),
            resolve_export_aliases_inner(
                parsed,
                environment,
                value,
                expand_non_class_alias,
                visiting,
            ),
        ),
        Type::Any
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => ty.clone(),
    }
}

fn resolve_imported_nominal_alias(parsed: &ParsedSource, name: &str) -> Option<Type> {
    fn resolve(
        parsed: &ParsedSource,
        name: &str,
        visiting: &mut std::collections::BTreeSet<(PathBuf, String)>,
    ) -> Option<Type> {
        let key = (parsed.path.clone(), name.to_owned());
        if visiting.len() >= 32 || !visiting.insert(key.clone()) {
            return None;
        }
        let result = (|| {
            let binding = parsed
                .type_imports
                .iter()
                .flat_map(|import| import.bindings.iter().map(move |binding| (import, binding)))
                .find(|(_, binding)| binding.local == name)?;
            let model = ProjectModel::load_for_path(&parsed.path).ok()?;
            let path = model.resolve_type_imported_module(&parsed.path, &binding.0.module)?;
            let source = crate::input_limits::read_source(&path).ok()?;
            let imported = parse_module_source(&path, source).ok()?;
            let target = binding.1.imported.as_str();
            if imported
                .type_aliases
                .iter()
                .any(|alias| alias.name == target && alias.exported)
            {
                let environment = build_type_environment(&imported).ok()?;
                let Type::Table(table) =
                    environment.resolve_aliases(&Type::Alias(target.to_owned()))
                else {
                    return None;
                };
                return (table.nominal_identity().is_some()).then_some(Type::Table(table));
            }
            imported
                .type_imports
                .iter()
                .any(|import| import.reexport && import.bindings.iter().any(|b| b.local == target))
                .then(|| resolve(&imported, target, visiting))
                .flatten()
        })();
        visiting.remove(&key);
        result
    }

    resolve(parsed, name, &mut std::collections::BTreeSet::new())
}

fn nominal_alias_stub(environment: &TypeEnvironment, name: &str) -> Option<Type> {
    let Type::Table(table) = environment.alias(name)? else {
        return None;
    };
    table.nominal_reference().map(Type::Table)
}

fn lua_doc_code_field_annotations(
    parsed: &ParsedSource,
) -> BTreeMap<String, Vec<&LuaDocAnnotation>> {
    let mut by_line = BTreeMap::new();

    for annotation in &parsed.lua_doc_annotations {
        by_line.insert(annotation.span.start.line, annotation);
    }

    let mut pending = Vec::new();
    let mut docs_by_field = BTreeMap::new();

    for (index, line) in parsed.source.lines().enumerate() {
        let line_number = index + 1;
        let trimmed = line.trim_start();

        if let Some(annotation) = by_line.get(&line_number) {
            pending.push(*annotation);
            continue;
        }

        if trimmed.is_empty() {
            continue;
        }

        if trimmed.starts_with("--") {
            pending.clear();
            continue;
        }

        if pending.is_empty() {
            continue;
        }

        if let Some(field_name) = field_name_from_code_line(trimmed) {
            docs_by_field
                .entry(field_name)
                .or_insert_with(|| pending.clone());
        }

        pending.clear();
    }

    docs_by_field
}

fn field_name_from_code_line(code: &str) -> Option<String> {
    let end = code
        .char_indices()
        .find_map(|(index, ch)| (!is_lua_name_char(ch)).then_some(index))
        .unwrap_or(code.len());

    if end == 0 {
        return None;
    }

    let rest = code[end..].trim_start();

    rest.starts_with('=').then(|| code[..end].to_owned())
}

fn is_lua_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn function_body_from_expression(expression: &Expression) -> Option<&ast::FunctionBody> {
    match expression {
        Expression::Function(function) => Some(function.body()),
        Expression::Parentheses { expression, .. } => function_body_from_expression(expression),
        _ => None,
    }
}

fn string_literal_expression(expression: &Expression) -> Option<String> {
    match expression {
        Expression::String(value) => Some(unquote_string(&value.to_string())),
        Expression::Parentheses { expression, .. } => string_literal_expression(expression),
        _ => None,
    }
}

fn expression_is_number(expression: &Expression) -> bool {
    match expression {
        Expression::Number(_) => true,
        Expression::Parentheses { expression, .. } => expression_is_number(expression),
        _ => false,
    }
}

fn table_or_array_type(fields: Vec<(String, TableField)>, array_items: Vec<Type>) -> Type {
    let table = (!fields.is_empty()).then(|| Type::table(fields));
    let array = (!array_items.is_empty()).then(|| Type::array(union_types(array_items)));

    match (table, array) {
        (Some(table), Some(array)) => Type::union([table, array]),
        (Some(table), None) => table,
        (None, Some(array)) => array,
        (None, None) => Type::empty_table(),
    }
}

fn union_types(types: Vec<Type>) -> Type {
    let unique = deduplicate_inferred_types(types);

    match unique.len() {
        0 => Type::Any,
        1 => unique.into_iter().next().unwrap_or(Type::Any),
        _ => Type::union(unique),
    }
}

fn lua_doc_param_annotations<'a>(
    docs: &[&'a LuaDocAnnotation],
) -> BTreeMap<String, (&'a crate::LuaDocParam, Option<String>)> {
    docs.iter()
        .filter_map(|annotation| match &annotation.kind {
            LuaDocAnnotationKind::Param(param) => Some((
                param.name.clone(),
                (param, annotation.documentation.clone()),
            )),
            _ => None,
        })
        .collect()
}

fn type_from_lua_doc_type(ty: &crate::TuaType) -> Type {
    match ty {
        crate::TuaType::Named(name) if name == "identifier" => Type::string(),
        crate::TuaType::Named(name) => Type::named(name),
        crate::TuaType::Parameter { name, .. } => Type::named(name),
        crate::TuaType::Applied {
            name, arguments, ..
        } if name == "Readonly" && arguments.len() == 1 => {
            Type::readonly(type_from_lua_doc_type(&arguments[0]))
        }
        crate::TuaType::Applied { name, .. } => Type::named(name),
        crate::TuaType::StringLiteral(value) => Type::string_literal(value),
        crate::TuaType::Union(types) => Type::union(types.iter().map(type_from_lua_doc_type)),
        crate::TuaType::Table(fields) => Type::table(fields.iter().map(|field| {
            (
                field.name.clone(),
                TableField {
                    ty: type_from_lua_doc_type(&field.ty),
                    optional: field.optional,
                },
            )
        })),
        crate::TuaType::Array(item) => Type::array(type_from_lua_doc_type(item)),
        crate::TuaType::Tuple(items) => Type::tuple(items.iter().map(type_from_lua_doc_type)),
        crate::TuaType::Dictionary { key, value } => {
            Type::dictionary(type_from_lua_doc_type(key), type_from_lua_doc_type(value))
        }
        crate::TuaType::Function {
            parameters,
            returns,
        } => Type::Function(function_type_from_tua_signature(
            parameters,
            returns,
            |ty| Some(type_from_lua_doc_type(ty)),
        )),
    }
}

fn leading_lua_doc_annotations(parsed: &ParsedSource, line: usize) -> Vec<&LuaDocAnnotation> {
    if line <= 1 {
        return Vec::new();
    }

    let lines = parsed.source.lines().collect::<Vec<_>>();
    let mut current = line - 1;
    let mut first_doc_line = None;

    while current > 0 {
        let text = lines.get(current - 1).copied().unwrap_or("").trim_start();

        if text.is_empty() {
            current -= 1;
            continue;
        }

        if text.starts_with("---") {
            first_doc_line = Some(current);
            current -= 1;
            continue;
        }

        break;
    }

    let first = first_doc_line.unwrap_or(line);

    parsed
        .lua_doc_annotations
        .iter()
        .filter(|annotation| annotation.span.start.line >= first && annotation.span.end.line < line)
        .collect()
}

fn node_span(node: &impl Node) -> Option<SourceSpan> {
    node.range()
        .map(|(start, end)| SourceSpan::from_range(start, end))
}

fn first_code_line_span(parsed: &ParsedSource, span: SourceSpan) -> Option<SourceSpan> {
    for line in span.start.line..=span.end.line.max(span.start.line) {
        let text = parsed.source.lines().nth(line.saturating_sub(1))?;
        let trimmed = text.trim_start();

        if trimmed.is_empty() || trimmed.starts_with("--") {
            continue;
        }

        let leading = text.len() - trimmed.len();

        return Some(SourceSpan {
            start: crate::SourcePosition {
                line,
                column: leading + 1,
            },
            end: crate::SourcePosition {
                line,
                column: text.len() + 1,
            },
        });
    }

    None
}

fn typed_function_type(function: &TypedFunction) -> Type {
    let parameters = if function.has_fully_annotated_parameters() {
        function
            .parameters
            .iter()
            .map(|parameter| FunctionParameter::named(&parameter.name, parameter.ty.clone()))
            .collect::<Vec<_>>()
    } else {
        (0..function.parameter_count)
            .map(|index| FunctionParameter::named(format!("arg{}", index + 1), Type::Any))
            .collect()
    };

    Type::Function(
        FunctionType::new_signature(
            parameters,
            function.required_parameter_count,
            function.vararg_type.clone(),
            function.return_types_or_any(),
        )
        .with_guarded_return_types(function.guarded_return_types.clone())
        .with_overloads(
            function
                .overloads
                .iter()
                .map(crate::types::TypedFunctionOverload::as_function_type),
        )
        .with_generic_parameters(function.generic_parameters.clone()),
    )
}

fn parameter_documentation(function: &TypedFunction) -> Vec<Option<String>> {
    function
        .parameters
        .iter()
        .map(|parameter| parameter.documentation.clone())
        .collect()
}

fn parameter_names(function: &TypedFunction) -> Vec<String> {
    function
        .parameters
        .iter()
        .map(|parameter| parameter.name.clone())
        .collect()
}

fn function_type_from_body(body: &ast::FunctionBody) -> Type {
    crate::types::function_type_from_body(body)
}

fn parameter_names_from_body(body: &ast::FunctionBody) -> Vec<String> {
    body.parameters()
        .iter()
        .filter_map(|parameter| {
            let ast::Parameter::Name(name) = parameter else {
                return None;
            };

            Some(token_text(name))
        })
        .collect()
}

fn token_text(token: &full_moon::tokenizer::TokenReference) -> String {
    token.token().to_string().trim().to_owned()
}

fn unquote_string(value: &str) -> String {
    value.trim().trim_matches('"').trim_matches('\'').to_owned()
}

#[cfg(test)]
mod tests;
