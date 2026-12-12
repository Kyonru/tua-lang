//! Read-only baseline inventory. Link against the recorded legacy core; do not
//! reuse this as a migration parser or runtime dependency after retirement.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead};
use std::path::Path;

use full_moon::ast::{FunctionCall, LuaVersion, Prefix};
use full_moon::tokenizer::{Lexer, LexerResult, TokenKind};
use full_moon::visitors::Visitor;
use serde_json::{json, Value};
use tua_core::{
    dialogue_asset::parse_dialogue_source, lower_parsed_source, normalize_path, parse_lua_source,
    parse_tua_source, scope_map_parsed_source, AnalysisSourceKind, HirSymbolKind,
    LuaDocAnnotationKind, ModuleGraph, ModuleGraphInput, ModuleGraphOptions, ParsedSource,
    ProjectModel, RequireResolution, ScopeResolution, SourceSpan, TuaType, TypeAliasKind,
    VfsSourceKind, BUNDLED_RUNTIMES,
};

#[derive(Default)]
struct Facts {
    counts: BTreeMap<String, usize>,
    sites: Vec<Value>,
}

impl Facts {
    fn increment(&mut self, kind: &str, amount: usize) {
        if amount != 0 {
            *self.counts.entry(kind.to_owned()).or_default() += amount;
        }
    }

    fn site(&mut self, kind: &str, span: Option<SourceSpan>, detail: &str) {
        self.increment(kind, 1);
        self.sites.push(json!({
            "kind": kind,
            "span": span.map(|s| [s.start.line, s.start.column, s.end.line, s.end.column]),
            "detail": detail,
        }));
    }

    fn ty(&mut self, ty: &TuaType) {
        match ty {
            TuaType::Named(name) if name == "Self" => self.increment("self_type", 1),
            TuaType::Applied {
                name, arguments, ..
            } => {
                self.increment("generic_application", 1);
                if name == "Readonly" {
                    self.increment("readonly_application", 1);
                }
                for ty in arguments {
                    self.ty(ty);
                }
            }
            TuaType::StringLiteral(_) => self.increment("literal_type", 1),
            TuaType::Union(items) => {
                self.increment("union_type", 1);
                for ty in items {
                    self.ty(ty);
                }
            }
            TuaType::Table(fields) => {
                self.increment("record_type", 1);
                for field in fields {
                    if field.optional {
                        self.site("optional_field", field.name_span, &field.name);
                    }
                    self.ty(&field.ty);
                }
            }
            TuaType::Array(item) => {
                self.increment("array_type", 1);
                self.ty(item);
            }
            TuaType::Tuple(items) => {
                self.increment("tuple_type", 1);
                for ty in items {
                    self.ty(ty);
                }
            }
            TuaType::Dictionary { key, value } => {
                self.increment("dictionary_type", 1);
                self.ty(key);
                self.ty(value);
            }
            TuaType::Function {
                parameters,
                returns,
            } => {
                self.increment("function_type", 1);
                if returns.len() > 1 {
                    self.increment("function_type_return_pack", 1);
                }
                for parameter in parameters {
                    self.increment(
                        "optional_function_type_parameter",
                        usize::from(parameter.optional),
                    );
                    self.increment(
                        "variadic_function_type_parameter",
                        usize::from(parameter.variadic),
                    );
                    self.ty(&parameter.ty);
                }
                for ty in returns {
                    self.ty(ty);
                }
            }
            _ => {}
        }
    }
}

// `protocol`, class modifiers, and `is` are partly represented by private legacy
// parser metadata. Original lexer coordinates identify review candidates; they
// are not counted as declarations merely because an identifier has that name.
fn original_markers(source: &str, hir: &tua_core::HirModule, facts: &mut Facts) -> Value {
    let (tokens, errors) = match Lexer::new(source, LuaVersion::luau().with_luajit()).collect() {
        LexerResult::Ok(tokens) => (tokens, Vec::new()),
        LexerResult::Recovered(tokens, errors) => (tokens, errors),
        LexerResult::Fatal(errors) => {
            return json!({"lexer_errors": errors.iter().map(ToString::to_string).collect::<Vec<_>>()})
        }
    };
    let tokens = tokens
        .iter()
        .filter(|token| !token.token_type().is_trivia())
        .collect::<Vec<_>>();
    for symbol in hir.symbols() {
        let is_class_member = symbol.parent.is_some_and(|parent| {
            hir.symbol(parent)
                .is_some_and(|symbol| symbol.kind == HirSymbolKind::Class)
        });
        if symbol.kind != HirSymbolKind::Class && !is_class_member {
            continue;
        }
        let source_tokens = tokens
            .iter()
            .filter(|token| {
                let start = token.start_position();
                let span = symbol.origin_span;
                (span.start.line, span.start.column) <= (start.line(), start.character())
                    && (start.line(), start.character()) < (span.end.line, span.end.column)
            })
            .map(ToString::to_string);
        let (prefix_end, markers) = match symbol.kind {
            HirSymbolKind::Class => (
                "{",
                &[
                    ("open", "open_class"),
                    ("final", "final_class"),
                    ("extends", "class_inheritance"),
                    ("implements", "class_protocol_implementation"),
                    ("<", "generic_class"),
                ][..],
            ),
            HirSymbolKind::Function => (
                "(",
                &[("override", "override_method"), ("final", "final_method")][..],
            ),
            HirSymbolKind::TableField => ("", &[("=", "default_class_field")][..]),
            _ => continue,
        };
        let prefix = source_tokens
            .take_while(|token| token != prefix_end)
            .collect::<Vec<_>>();
        for (marker, kind) in markers {
            if prefix.iter().any(|token| token == marker) {
                facts.site(kind, Some(symbol.origin_span), &symbol.name);
            }
        }
    }
    let mut markers = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.token_kind() != TokenKind::Identifier {
            continue;
        }
        let name = token.to_string();
        if matches!(
            name.as_str(),
            "class"
                | "protocol"
                | "open"
                | "final"
                | "extends"
                | "implements"
                | "override"
                | "super"
                | "is"
                | "Self"
                | "enum"
                | "import"
                | "Readonly"
        ) {
            let start = token.start_position();
            markers.push(json!({"name": name, "line": start.line(), "column": start.character()}));
            // A validated source cannot use two adjacent identifiers followed
            // by an opening brace except as this legacy declaration header.
            if name == "protocol"
                && tokens
                    .get(index + 1)
                    .is_some_and(|token| token.token_kind() == TokenKind::Identifier)
                && tokens
                    .get(index + 2)
                    .is_some_and(|token| token.to_string() == "{")
            {
                let end = token.end_position();
                facts.site(
                    "protocol_header",
                    Some(SourceSpan {
                        start: tua_core::SourcePosition {
                            line: start.line(),
                            column: start.character(),
                        },
                        end: tua_core::SourcePosition {
                            line: end.line(),
                            column: end.character(),
                        },
                    }),
                    &tokens[index + 1].to_string(),
                );
            }
        }
    }
    json!({"markers": markers, "lexer_errors": errors.iter().map(ToString::to_string).collect::<Vec<_>>()})
}

#[derive(Default)]
struct CallFacts {
    runtime_is: usize,
    named_calls: BTreeMap<String, usize>,
}

impl Visitor for CallFacts {
    fn visit_function_call(&mut self, call: &FunctionCall) {
        let Prefix::Name(name) = call.prefix() else {
            return;
        };
        let name = name.token().to_string();
        if name == "__tua_is" {
            self.runtime_is += 1;
        }
        if matches!(name.as_str(), "require" | "import") {
            *self.named_calls.entry(name).or_default() += 1;
        }
    }
}

fn annotation_tag(kind: &LuaDocAnnotationKind) -> &'static str {
    match kind {
        LuaDocAnnotationKind::Class(_) => "class",
        LuaDocAnnotationKind::Field(_) => "field",
        LuaDocAnnotationKind::Alias(_) => "alias",
        LuaDocAnnotationKind::Type(_) => "type",
        LuaDocAnnotationKind::Param(_) => "param",
        LuaDocAnnotationKind::Return(_) => "return",
        LuaDocAnnotationKind::Generic(_) => "generic",
        LuaDocAnnotationKind::Version(_) => "version",
        LuaDocAnnotationKind::Enum(_) => "enum",
        LuaDocAnnotationKind::Meta(_) => "meta",
        LuaDocAnnotationKind::Module(_) => "module",
        LuaDocAnnotationKind::Diagnostic(_) => "diagnostic",
        LuaDocAnnotationKind::Cast(_) => "cast",
        LuaDocAnnotationKind::As(_) => "as",
        LuaDocAnnotationKind::Overload(_) => "overload",
        LuaDocAnnotationKind::Vararg(_) => "vararg",
        LuaDocAnnotationKind::Deprecated(_) => "deprecated",
        LuaDocAnnotationKind::NoDiscard(_) => "nodiscard",
    }
}

fn inventory(parsed: &ParsedSource, typed: bool) -> Value {
    let mut facts = Facts::default();
    for alias in &parsed.type_aliases {
        let kind = match alias.kind {
            TypeAliasKind::Alias => "type_alias",
            TypeAliasKind::Enum => "erased_enum",
        };
        facts.site(kind, alias.span, &alias.name);
        facts.increment("exported_type_alias", usize::from(alias.exported));
        facts.increment(
            "generic_alias",
            usize::from(!alias.generic_parameters.is_empty()),
        );
        for parameter in &alias.generic_parameters {
            facts.increment(
                "generic_bound",
                usize::from(parameter.protocol_bound.is_some()),
            );
        }
        facts.ty(&alias.ty);
    }
    for import in &parsed.type_imports {
        facts.site(
            if import.reexport {
                "type_reexport"
            } else {
                "type_import"
            },
            Some(import.span),
            &import.module,
        );
        facts.increment("selected_type_binding", import.bindings.len());
    }
    for local in &parsed.local_annotations {
        facts.site("local_annotation", local.name_span, &local.name);
        facts.ty(&local.ty);
    }
    for function in &parsed.function_annotations {
        facts.increment("function_annotation_record", 1);
        let name = function.name.as_deref().unwrap_or("<anonymous>");
        if !function.generic_parameters.is_empty() {
            facts.site("generic_function", function.name_span, name);
        }
        for parameter in &function.generic_parameters {
            facts.increment(
                "generic_bound",
                usize::from(parameter.protocol_bound.is_some()),
            );
        }
        for parameter in &function.parameters {
            facts.site("annotated_parameter", parameter.name_span, &parameter.name);
            facts.ty(&parameter.ty);
        }
        for parameter in &function.default_parameters {
            facts.site("default_parameter", parameter.span, &parameter.name);
        }
        for parameter in &function.optional_parameters {
            facts.site("optional_parameter", parameter.span, &parameter.name);
        }
        if let Some(ty) = &function.vararg_type {
            facts.site("typed_varargs", function.span, name);
            facts.ty(ty);
        }
        if let Some(ty) = &function.return_type {
            facts.site("annotated_return", function.span, name);
            facts.ty(ty);
        }
    }
    for assignment in &parsed.compound_assignments {
        facts.site(
            "compound_assignment",
            assignment.span,
            assignment.operator.as_sugar(),
        );
    }
    for annotation in &parsed.lua_doc_annotations {
        facts.site(
            &format!("luadoc_{}", annotation_tag(&annotation.kind)),
            Some(annotation.span),
            annotation_tag(&annotation.kind),
        );
    }
    let hir = lower_parsed_source(parsed);
    for symbol in hir.symbols() {
        if symbol.kind == HirSymbolKind::Class {
            facts.site("class", Some(symbol.origin_span), &symbol.name);
        } else if symbol.parent.is_some_and(|parent| {
            hir.symbol(parent)
                .is_some_and(|parent| parent.kind == HirSymbolKind::Class)
        }) {
            facts.site(
                if symbol.kind == HirSymbolKind::TableField {
                    "class_field"
                } else if symbol.name == "init" {
                    "class_constructor"
                } else {
                    "class_method"
                },
                Some(symbol.origin_span),
                &symbol.name,
            );
            if symbol.kind == HirSymbolKind::TableField {
                if let Some(ty) = &symbol.ty {
                    facts.ty(ty);
                }
            }
        }
    }
    for binding in &hir.require_bindings {
        facts.site(
            &format!("{}_binding", binding.kind.label()),
            binding.module_span,
            &binding.module,
        );
    }
    for export in &hir.exports {
        facts.site("hir_runtime_export", Some(export.name_span), &export.name);
    }
    let mut call_facts = CallFacts::default();
    call_facts.visit_ast(&parsed.ast);
    facts.increment("normalized_is_calls", call_facts.runtime_is);
    let scope = scope_map_parsed_source(parsed);
    let mut global_refs = BTreeMap::<String, usize>::new();
    for reference in scope.references() {
        if let ScopeResolution::Global(global) = &reference.resolution {
            *global_refs
                .entry(format!("{:?}:{}", global.kind, global.name))
                .or_default() += 1;
        }
    }
    let authored_markers = if typed {
        original_markers(&parsed.source, &hir, &mut facts)
    } else {
        json!({"markers": [], "lexer_errors": []})
    };
    json!({
        "counts": facts.counts,
        "sites": facts.sites,
        "named_call_prefixes": call_facts.named_calls,
        "global_refs": global_refs,
        "original_identifier_candidates": authored_markers,
        "normalized": parsed.raw.uses_normalized_parser_source(),
        "statement_count": parsed.statement_count(),
        "luadoc_diagnostics": parsed.lua_doc_diagnostics.iter().map(diagnostic).collect::<Vec<_>>(),
        "parse_diagnostics": [],
    })
}

fn diagnostic(item: &tua_core::Diagnostic) -> Value {
    json!({
        "severity": item.severity.to_string(),
        "code": item.code.map(|code| code.to_string()),
        "span": [item.line, item.column, item.end_line, item.end_column],
        "message": item.message,
    })
}

fn dialogue_inventory(path: &Path, source: &str) -> Value {
    match parse_dialogue_source(path, source) {
        Ok(document) => {
            let mut facts = Facts::default();
            facts.increment("dialogue_rich_document", usize::from(document.rich_text));
            facts.increment("dialogue_binding", document.bindings.len());
            facts.increment("dialogue_speaker", document.speakers.len());
            for import in document
                .imports
                .iter()
                .chain(document.context.iter())
                .chain(document.events.iter())
                .chain(document.actions.iter())
            {
                facts.site(
                    "dialogue_contract_import",
                    Some(import.module.span),
                    &import.module.value,
                );
            }
            for section in &document.sections {
                facts.site(
                    "dialogue_section",
                    Some(section.label.span),
                    &section.label.value,
                );
                facts.increment("dialogue_action", usize::from(section.action.is_some()));
                facts.increment("dialogue_branch", usize::from(section.branch.is_some()));
                facts.increment("dialogue_wait", usize::from(section.wait.is_some()));
                facts.increment("dialogue_line", section.lines.len());
                for line in &section.lines {
                    facts.increment("dialogue_event", line.events.len());
                    facts.increment("dialogue_choice", line.choices.len());
                }
            }
            json!({"counts": facts.counts, "sites": facts.sites, "parse_diagnostics": []})
        }
        Err(items) => {
            json!({"parse_diagnostics": items.iter().map(diagnostic).collect::<Vec<_>>()})
        }
    }
}

fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

// Use the baseline module graph's resolver over an isolated, tracked-source
// snapshot. Do not include build products or undiscovered dependency copies.
// Deliberately omit export inference; this report is authored dependency edges
// and graph diagnostics, not a full project check or type checker invocation.
fn module_graph(paths: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let root = normalize_path(std::env::current_dir()?);
    let model = ProjectModel::load(
        paths
            .iter()
            .filter(|name| name.ends_with("/tua.toml") || *name == "tua.toml")
            .filter_map(|name| Path::new(name).parent().map(|path| root.join(path)))
            .collect::<Vec<_>>(),
    )?;
    for workspace in model.workspaces() {
        let mut sources = Vec::new();
        for name in paths {
            let path = root.join(name);
            if !workspace
                .source_roots()
                .iter()
                .any(|source| path.starts_with(source))
                && !workspace.is_type_library_path(&path)
            {
                continue;
            }
            if model
                .workspace_for_path(&path)
                .is_none_or(|owner| owner.root() != workspace.root())
                || (!workspace
                    .source_roots()
                    .iter()
                    .any(|source| workspace.primary_output_root() == source)
                    && path.starts_with(workspace.primary_output_root()))
            {
                continue;
            }
            let kind = match workspace.source_kind_for_path(&path) {
                Some(VfsSourceKind::Tua) => AnalysisSourceKind::Tua,
                Some(VfsSourceKind::Lua) => AnalysisSourceKind::Lua,
                _ => continue,
            };
            let source = fs::read_to_string(&path)?;
            let parsed = match kind {
                AnalysisSourceKind::Tua => parse_tua_source(&path, source),
                _ => parse_lua_source(&path, source),
            }
            .ok();
            sources.push((path, parsed, kind));
        }
        let graph = ModuleGraph::build_with_workspaces(
            sources.iter().map(|(path, parsed, kind)| ModuleGraphInput {
                path,
                parsed: parsed.as_ref(),
                hir: None,
                exports: None,
                environment: None,
                source_kind: *kind,
            }),
            ModuleGraphOptions {
                source_roots: workspace.source_roots().to_vec(),
                output_roots: workspace.output_roots().to_vec(),
                extension: workspace.config().extension.clone(),
                require_path_separator: workspace.require_path_separator(),
                declaration_modules: BTreeMap::new(),
            },
            &[workspace.module_path_workspace()],
        );
        let edges = graph.modules().flat_map(|module| &module.require_edges).map(|edge| {
            let resolution = match &edge.resolution {
                RequireResolution::Resolved {path} => json!({"resolved": relative(path, &root)}),
                RequireResolution::Missing {search_roots} => json!({"missing": search_roots.iter().map(|path| relative(path, &root)).collect::<Vec<_>>()}),
                RequireResolution::Invalid {reason} => json!({"invalid": reason}),
                RequireResolution::Duplicate {candidates, selected} => json!({
                    "selected": relative(selected, &root),
                    "duplicate": candidates.iter().map(|path| relative(path, &root)).collect::<Vec<_>>(),
                }),
            };
            json!({
                "source": relative(&edge.source, &root),
                "module": edge.module,
                "runtime_key": edge.runtime_module_key,
                "kind": edge.kind.label(),
                "type_only": edge.type_only,
                "span": [edge.span.start.line, edge.span.start.column, edge.span.end.line, edge.span.end.column],
                "resolution": resolution,
            })
        }).collect::<Vec<_>>();
        let diagnostics = graph
            .all_diagnostics()
            .map(|item| {
                let mut record = diagnostic(item);
                record["path"] = json!(relative(&item.file, &root));
                // Preserve code, severity, and location; messages may contain the
                // temporary root, which is not a portable source identity.
                record["message"] = json!(item
                    .message
                    .replace(root.to_string_lossy().as_ref(), "<snapshot>"));
                record
            })
            .collect::<Vec<_>>();
        println!(
            "{}",
            json!({
                "project": relative(workspace.root(), &root),
                "modules": sources.len(),
                "edges": edges,
                "cycles": graph.cycles().iter().map(|cycle| cycle.iter().map(|path| relative(path, &root)).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "diagnostics": diagnostics,
            })
        );
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--runtime-manifest") {
        println!(
            "{}",
            json!(BUNDLED_RUNTIMES
                .iter()
                .map(|runtime| json!({
                    "module": runtime.module,
                    "file_name": runtime.file_name,
                    "dependencies": runtime.dependencies,
                    "explicit_import": runtime.explicit_import,
                }))
                .collect::<Vec<_>>())
        );
        return Ok(());
    }
    let paths = io::stdin().lock().lines().collect::<Result<Vec<_>, _>>()?;
    if mode.as_deref() == Some("--graph") {
        return module_graph(&paths);
    }
    // The caller controls the manifest; read exactly those tracked paths. Never
    // run source or discover modules/targets outside these authored inputs.
    for name in paths {
        let path = Path::new(&name);
        let source = fs::read_to_string(path)?;
        let extension = path.extension().and_then(|value| value.to_str());
        let typed = extension == Some("tua");
        let mut record = if extension == Some("tdialogue") {
            dialogue_inventory(path, &source)
        } else {
            let result = if typed {
                parse_tua_source(path, source.clone())
            } else {
                parse_lua_source(path, source.clone())
            };
            match result {
                Ok(parsed) => inventory(&parsed, typed),
                Err(items) => {
                    json!({"parse_diagnostics": items.iter().map(diagnostic).collect::<Vec<_>>()})
                }
            }
        };
        record["path"] = json!(name);
        record["extension"] = json!(extension);
        record["bytes"] = json!(source.len());
        record["lines"] = json!(source.lines().count());
        println!("{record}");
    }
    Ok(())
}
