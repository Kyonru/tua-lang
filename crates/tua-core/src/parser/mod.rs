mod dialect;
mod doc;
mod limits;
mod model;
mod normalize;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use full_moon::ast::luau::{
    IndexedTypeInfo, TypeArgument, TypeDeclaration, TypeField, TypeFieldKey, TypeInfo,
};
use full_moon::ast::{self, LuaVersion, Suffix, Var};
use full_moon::node::Node;
use full_moon::visitors::Visitor;

use crate::ast_utils::plain_field_chain_from_var;
use crate::classes;
use crate::source_text::{byte_for_column, column_for_byte, SourcePositionIndex};
use crate::{Diagnostic, DiagnosticCode};
pub(crate) use doc::parse_type_text as parse_tua_type_text;
pub(crate) use doc::{is_documentation_comment, retain_stock_lua_doc_comments};
pub use doc::{parse_lua_doc_annotations, parse_lua_doc_annotations_with_options};
pub use model::{
    CompoundAssignment, CompoundAssignmentTarget, CompoundOperator, FunctionAnnotation,
    FunctionSignatureParameter, FunctionTypeParameter, GenericDeclarationId,
    GenericDeclarationKind, GenericParameter, GenericProtocolBound, LocalAnnotation, LuaDocAlias,
    LuaDocAnnotation, LuaDocAnnotationKind, LuaDocAs, LuaDocCast, LuaDocClass, LuaDocDeprecated,
    LuaDocDiagnostic, LuaDocEnum, LuaDocField, LuaDocGeneric, LuaDocGenericParameter, LuaDocMeta,
    LuaDocModule, LuaDocNoDiscard, LuaDocOverload, LuaDocParam, LuaDocParseOptions,
    LuaDocParseResult, LuaDocReturn, LuaDocReturnType, LuaDocTypeAnnotation, LuaDocVararg,
    LuaDocVersion, NormalizedSource, ParameterAnnotation, ParameterDefault, ParameterOptional,
    ParsedLanguage, ParsedSource, RawParsedSource, SourcePosition, SourceSpan, TableFieldType,
    TuaType, TypeAlias, TypeAliasId, TypeAliasKind, TypeImport, TypeImportBinding, TypeParameterId,
    TypedSourceModel,
};
pub(crate) use model::{NativeArrayTypeSyntax, ParserLineProvenance, ParserSourceFragment};
use normalize::normalize_tua_source_for_luau_parser;
pub(crate) use normalize::{is_generated_lua_module, valid_protocol_return_type};

pub fn parse_lua_source(
    path: impl AsRef<Path>,
    source: impl Into<String>,
) -> Result<ParsedSource, Vec<Diagnostic>> {
    let raw = parse_raw_lua_source(path, source)?;
    let typed = extract_lua_source_model(&raw);

    Ok(ParsedSource::from_raw_and_typed(raw, typed))
}

pub fn parse_tua_source(
    path: impl AsRef<Path>,
    source: impl Into<String>,
) -> Result<ParsedSource, Vec<Diagnostic>> {
    let raw = parse_raw_tua_source(path, source)?;
    let typed = extract_tua_source_model(&raw)?;

    Ok(ParsedSource::from_raw_and_typed(raw, typed))
}

/// Build a partial typed model for editor recovery while leaving model
/// diagnostics on the original strict parse result. This lets project-aware
/// queries use imports and class ancestry to enrich those diagnostics without
/// weakening `parse_tua_source` or reparsing feature-specific source fragments.
pub(crate) fn parse_tua_source_for_analysis_recovery(
    path: impl AsRef<Path>,
    source: impl Into<String>,
) -> Result<ParsedSource, Vec<Diagnostic>> {
    let raw = parse_raw_tua_source(path, source)?;
    let (typed, _) = extract_tua_source_model_with_diagnostics(&raw);
    Ok(ParsedSource::from_raw_and_typed(raw, typed))
}

pub fn normalize_tua_source(source: impl Into<String>) -> NormalizedSource {
    let original = source.into();
    let (parser_source, parser_provenance, native_array_types, syntax_source) =
        normalize_tua_source_for_luau_parser(&original);

    NormalizedSource {
        original,
        parser_source,
        syntax_source,
        parser_provenance,
        native_array_types,
    }
}

// LuaJIT supports hexadecimal fractions and exponents, which full_moon gates
// behind its Lua 5.2 syntax flag. Keep this dialect separate from Tua parsing.
pub(crate) fn lua_source_version() -> LuaVersion {
    LuaVersion::lua52().with_luajit()
}

pub fn parse_raw_lua_source(
    path: impl AsRef<Path>,
    source: impl Into<String>,
) -> Result<RawParsedSource, Vec<Diagnostic>> {
    let path = path.as_ref().to_path_buf();
    let source = without_byte_order_mark(source.into());
    limits::validate(&path, &source)?;
    let parser_source = source.clone();
    let parser_provenance = source_line_provenance(&source);

    // Plain Lua files run on LuaJIT, so accept its `goto`, labels, and number
    // suffixes. Tua source keeps the Lua 5.1 and Luau grammars below.
    parse_raw_source(
        path,
        source,
        parser_source,
        parser_provenance,
        Vec::new(),
        lua_source_version(),
        ParsedLanguage::Lua,
    )
}

pub fn parse_raw_tua_source(
    path: impl AsRef<Path>,
    source: impl Into<String>,
) -> Result<RawParsedSource, Vec<Diagnostic>> {
    let path = path.as_ref().to_path_buf();
    let source = without_byte_order_mark(source.into());
    limits::validate(&path, &source)?;

    // Large generated modules are commonly plain Lua with a `.tua` extension.
    // Select their linear Lua 5.1 grammar with a syntax-aware lexical pass,
    // rather than using a failed parse (or a caught parser panic) as feature
    // detection. Ambiguous executable or typed source stays on the Tua grammar.
    let generated_lua = normalize::is_generated_lua_module(&source)
        && !normalize::contains_unprotected_backtick(&source);
    if generated_lua || !normalize::requires_tua_grammar(&source) {
        let raw = parse_raw_source(
            path.clone(),
            source.clone(),
            source.clone(),
            source_line_provenance(&source),
            Vec::new(),
            LuaVersion::lua51(),
            ParsedLanguage::Tua,
        )?;
        let diagnostics = dialect::validate_tua_dialect(&raw);

        if diagnostics.is_empty() {
            return Ok(raw);
        }

        return Err(diagnostics);
    }

    if let Some(diagnostic) = crate::classes::unclosed_class_diagnostic(&path, &source) {
        return Err(vec![diagnostic]);
    }
    if let Some(diagnostic) = crate::classes::declaration_syntax_diagnostic(&path, &source) {
        return Err(vec![diagnostic]);
    }

    let normalized = normalize_tua_source(source);

    let mut raw = parse_raw_source(
        path,
        normalized.original,
        normalized.parser_source,
        normalized.parser_provenance,
        normalized.native_array_types,
        LuaVersion::luau(),
        ParsedLanguage::Tua,
    )?;
    raw.syntax_source = normalized.syntax_source;
    let diagnostics = dialect::validate_tua_dialect(&raw);

    if diagnostics.is_empty() {
        let mut raw = raw;
        raw.ast = normalize::apply_native_array_types(raw.ast, &raw.native_array_types);
        Ok(raw)
    } else {
        Err(diagnostics)
    }
}

/// Editors on Windows may save UTF-8 with a byte-order mark. LuaJIT skips it,
/// so Tua accepts it too; positions then match what editors display.
fn without_byte_order_mark(source: String) -> String {
    match source.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => source,
    }
}

pub fn extract_lua_source_model(raw: &RawParsedSource) -> TypedSourceModel {
    let doc_result = doc::collect_stock_lua_doc_annotations(raw);

    TypedSourceModel {
        lua_doc_annotations: doc_result.annotations,
        lua_doc_diagnostics: doc_result.diagnostics,
        ..TypedSourceModel::default()
    }
}

pub fn extract_tua_source_model(
    raw: &RawParsedSource,
) -> Result<TypedSourceModel, Vec<Diagnostic>> {
    let (typed, diagnostics) = extract_tua_source_model_with_diagnostics(raw);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    Ok(typed)
}

fn extract_tua_source_model_with_diagnostics(
    raw: &RawParsedSource,
) -> (TypedSourceModel, Vec<Diagnostic>) {
    let doc_result = {
        let _profile = crate::profile::span("parse.tua.doc_model");
        doc::collect_lua_doc_annotations(&raw.path, &raw.source)
    };
    let (protocol_declarations, protocol_diagnostics) =
        classes::parse_protocol_declarations(&raw.path, &raw.source);
    let (class_declarations, class_diagnostics) = {
        let _profile = crate::profile::span("parse.tua.class_model");
        classes::parse_class_declarations_with_protocols(
            &raw.path,
            &raw.source,
            &protocol_declarations,
        )
    };
    let (sprite_declarations, sprite_diagnostics) = {
        let _profile = crate::profile::span("parse.tua.sprite_model");
        crate::sprite::parse_sprite_declarations(&raw.ast)
    };
    let syntax = {
        let _profile = crate::profile::span("parse.tua.syntax_model");
        collect_tua_syntax(
            &raw.path,
            raw.syntax_source.as_deref().unwrap_or(&raw.source),
            &raw.ast,
        )
    };

    let mut diagnostics = class_diagnostics;
    diagnostics.extend(protocol_diagnostics);
    diagnostics.extend(sprite_diagnostics);
    diagnostics.extend(syntax.diagnostics);
    diagnostics.extend(declaration_file_diagnostics(raw));

    (
        TypedSourceModel {
            lua_doc_annotations: doc_result.annotations,
            lua_doc_diagnostics: doc_result.diagnostics,
            type_aliases: syntax.type_aliases,
            type_imports: syntax.type_imports,
            local_annotations: syntax.local_annotations,
            function_annotations: syntax.function_annotations,
            compound_assignments: syntax.compound_assignments,
            parameter_default_references: syntax.parameter_default_references,
            sprite_declarations,
            class_declarations,
            protocol_declarations,
        },
        diagnostics,
    )
}

fn declaration_file_diagnostics(raw: &RawParsedSource) -> Vec<Diagnostic> {
    let is_declaration = raw
        .path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.ends_with(".d"));
    if !is_declaration {
        return Vec::new();
    }

    let runtime_statement = raw.ast.nodes().stmts().find(|statement| {
        !matches!(
            statement,
            ast::Stmt::TypeDeclaration(_) | ast::Stmt::ExportedTypeDeclaration(_)
        )
    });
    let span = runtime_statement
        .and_then(node_span)
        .or_else(|| raw.ast.nodes().last_stmt().and_then(node_span));

    span.into_iter()
        .map(|span| {
            Diagnostic::error(
                &raw.path,
                span.start.line,
                span.start.column,
                "declaration files (`.d.tua`) may only contain type declarations, type imports, enums, and type re-exports",
            )
            .with_code(DiagnosticCode::SYNTAX_UNSUPPORTED_DIALECT)
        })
        .collect()
}

fn parse_raw_source(
    path: PathBuf,
    source: String,
    parser_source: String,
    parser_provenance: Vec<ParserLineProvenance>,
    native_array_types: Vec<NativeArrayTypeSyntax>,
    lua_version: LuaVersion,
    language: ParsedLanguage,
) -> Result<RawParsedSource, Vec<Diagnostic>> {
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        full_moon::parse_fallible(&parser_source, lua_version).into_result()
    }));

    match parsed {
        Ok(Ok(ast)) => {
            let span = ast
                .range()
                .map(|(start, end)| SourceSpan::from_range(start, end));

            Ok(RawParsedSource {
                path,
                source,
                parser_source,
                syntax_source: None,
                parser_provenance,
                native_array_types,
                ast,
                span,
                language,
            })
        }
        Ok(Err(errors)) => Err(errors
            .into_iter()
            .map(|error| {
                let mut diagnostic = parser_error_to_diagnostic(&path, error);
                model::remap_parser_diagnostic_with_provenance(&parser_provenance, &mut diagnostic);
                diagnostic
            })
            .collect()),
        Err(_) => Err(vec![Diagnostic::error(
            &path,
            1,
            1,
            "parser rejected an unsupported token sequence",
        )
        .with_code(DiagnosticCode::SYNTAX_PARSE)]),
    }
}

fn source_line_provenance(source: &str) -> Vec<ParserLineProvenance> {
    let lines = if source.is_empty() {
        Vec::new()
    } else {
        source.split_inclusive('\n').collect::<Vec<_>>()
    };

    lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            let line_number = index + 1;
            let text = line.trim_end_matches(['\r', '\n']);
            ParserLineProvenance {
                source_fragment: None,
                parser_start_column: 1,
                source_span: SourceSpan {
                    start: SourcePosition {
                        line: line_number,
                        column: 1,
                    },
                    end: SourcePosition {
                        line: line_number,
                        column: text.chars().count() + 1,
                    },
                },
                class_generated: false,
            }
        })
        .collect()
}

struct TuaSyntax {
    source_positions: SourcePositionIndex,
    default_analysis_depth: usize,
    type_aliases: Vec<TypeAlias>,
    type_imports: Vec<TypeImport>,
    local_annotations: Vec<LocalAnnotation>,
    function_annotations: Vec<FunctionAnnotation>,
    compound_assignments: Vec<CompoundAssignment>,
    parameter_default_references: Vec<model::ParameterDefaultReference>,
    diagnostics: Vec<Diagnostic>,
}

fn collect_tua_syntax(path: &Path, source: &str, ast: &ast::Ast) -> TuaSyntax {
    collect_tua_syntax_at_depth(path, source, ast, 0)
}

fn collect_tua_syntax_at_depth(
    path: &Path,
    source: &str,
    ast: &ast::Ast,
    default_analysis_depth: usize,
) -> TuaSyntax {
    let mut syntax = TuaSyntax {
        source_positions: SourcePositionIndex::new(source),
        default_analysis_depth,
        type_aliases: Vec::new(),
        type_imports: Vec::new(),
        local_annotations: Vec::new(),
        function_annotations: Vec::new(),
        compound_assignments: Vec::new(),
        parameter_default_references: Vec::new(),
        diagnostics: Vec::new(),
    };

    collect_block_tua_syntax(path, source, ast.nodes(), &mut syntax);
    struct AnonymousSyntax<'a> {
        path: &'a Path,
        source: &'a str,
        syntax: &'a mut TuaSyntax,
    }
    impl Visitor for AnonymousSyntax<'_> {
        fn visit_anonymous_function(&mut self, function: &ast::AnonymousFunction) {
            let annotation = function_annotation(
                self.path,
                self.source,
                &self.syntax.source_positions,
                None,
                None,
                function.body(),
                &mut self.syntax.diagnostics,
            );
            collect_parameter_default_references(self.source, &annotation, self.syntax);
            self.syntax.function_annotations.push(annotation);
            collect_block_tua_syntax(self.path, self.source, function.body().block(), self.syntax);
        }
    }
    AnonymousSyntax {
        path,
        source,
        syntax: &mut syntax,
    }
    .visit_ast(ast);
    syntax.function_annotations.sort_by_key(|function| {
        function
            .span
            .map(|span| (span.start.line, span.start.column))
    });
    collect_type_imports(path, source, &mut syntax);
    collect_enum_declarations(path, source, &mut syntax);

    syntax
}

fn collect_type_imports(path: &Path, source: &str, syntax: &mut TuaSyntax) {
    let (imports, mut diagnostics) = scan_type_imports(path, source);
    let mut exported_names = syntax
        .type_aliases
        .iter()
        .filter(|alias| alias.exported)
        .map(|alias| alias.name.clone())
        .collect::<BTreeSet<_>>();
    for import in imports.iter().filter(|import| import.reexport) {
        for binding in &import.bindings {
            if !exported_names.insert(binding.local.clone()) {
                diagnostics.push(
                    Diagnostic::error(
                        path,
                        binding.local_span.start.line,
                        binding.local_span.start.column,
                        format!("duplicate exported type name `{}`", binding.local),
                    )
                    .with_code(DiagnosticCode::TYPE_IMPORT_COLLISION),
                );
            }
        }
    }
    syntax.type_imports = imports;
    syntax.diagnostics.extend(diagnostics);
}

pub(crate) fn scan_type_imports(path: &Path, source: &str) -> (Vec<TypeImport>, Vec<Diagnostic>) {
    let mut imports = Vec::new();
    let mut diagnostics = Vec::new();
    let mut local_names = BTreeSet::new();
    let lines = source.lines().collect::<Vec<_>>();
    let mut consumed_lines = BTreeSet::new();

    for start in 0..lines.len() {
        let first = strip_type_module_comment(lines[start].trim()).trim();
        if !is_type_module_statement_line(first)
            || !first.contains('{')
            || split_from_clause(first).is_some()
        {
            continue;
        }
        let mut combined = first.to_owned();
        let mut end = start;
        while end + 1 < lines.len() {
            end += 1;
            combined.push(' ');
            combined.push_str(strip_type_module_comment(lines[end].trim()).trim());
            if split_from_clause(&combined)
                .is_some_and(|(_, module)| quoted_module(module.trim()).is_some())
            {
                break;
            }
        }
        match parse_multiline_type_import(&lines, start, end, &combined) {
            Ok(import) => {
                let mut duplicate = None;
                if !import.reexport {
                    for binding in &import.bindings {
                        if !local_names.insert(binding.local.clone()) {
                            duplicate = Some((binding.local.clone(), binding.local_span));
                            break;
                        }
                    }
                }
                if let Some((name, span)) = duplicate {
                    diagnostics.push(
                        Diagnostic::error(
                            path,
                            span.start.line,
                            span.start.column,
                            format!("duplicate imported type name `{name}`"),
                        )
                        .with_code(DiagnosticCode::SYNTAX_PARSE),
                    );
                } else {
                    imports.push(import);
                }
            }
            Err(message) => diagnostics.push(type_import_diagnostic(path, start + 1, 1, message)),
        }
        consumed_lines.extend(start..=end);
    }

    for (line_index, line) in source.lines().enumerate() {
        if consumed_lines.contains(&line_index) {
            continue;
        }
        let line_number = line_index + 1;
        let leading = line.len() - line.trim_start().len();
        let statement = strip_type_module_comment(line.trim())
            .trim_end_matches(';')
            .trim();
        if !is_type_module_statement_line(statement) {
            continue;
        }
        let (reexport, rest) = if let Some(rest) = strip_keywords(statement, &["import", "type"]) {
            (false, rest)
        } else if let Some(rest) = strip_keywords(statement, &["export", "type"])
            .filter(|rest| rest.trim_start().starts_with('{'))
        {
            (true, rest)
        } else {
            continue;
        };
        let Some((binding_text, module_text)) = split_from_clause(rest) else {
            diagnostics.push(type_import_diagnostic(
                path,
                line_number,
                leading + 1,
                "type import must end with `from \"module\"`",
            ));
            continue;
        };
        let Some(module) = quoted_module(module_text.trim()) else {
            diagnostics.push(type_import_diagnostic(
                path,
                line_number,
                leading + 1,
                "type import module must be a non-empty quoted string",
            ));
            continue;
        };

        let binding_text = binding_text.trim();
        let (namespace, bindings) = if binding_text.starts_with('{') && binding_text.ends_with('}')
        {
            let mut bindings = Vec::new();
            let body = &binding_text[1..binding_text.len() - 1];
            let mut search_from = line.find('{').unwrap_or(leading) + 1;

            for item in body
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
            {
                let words = item.split_whitespace().collect::<Vec<_>>();
                let (imported, local) = match words.as_slice() {
                    [name] if is_type_import_identifier(name) => (*name, *name),
                    [imported, "as", local]
                        if is_type_import_identifier(imported)
                            && is_type_import_identifier(local) =>
                    {
                        (*imported, *local)
                    }
                    _ => {
                        diagnostics.push(type_import_diagnostic(
                            path,
                            line_number,
                            leading + 1,
                            "named type imports use `Name` or `Name as LocalName`",
                        ));
                        bindings.clear();
                        break;
                    }
                };
                if !reexport && !local_names.insert(local.to_owned()) {
                    diagnostics.push(type_import_diagnostic(
                        path,
                        line_number,
                        leading + 1,
                        format!("duplicate imported type name `{local}`"),
                    ));
                    bindings.clear();
                    break;
                }
                let imported_byte = line[search_from..]
                    .find(imported)
                    .map_or(search_from, |offset| search_from + offset);
                let local_byte = if local == imported {
                    imported_byte
                } else {
                    line[imported_byte + imported.len()..]
                        .find(local)
                        .map_or(imported_byte, |offset| {
                            imported_byte + imported.len() + offset
                        })
                };
                search_from = local_byte + local.len();
                bindings.push(TypeImportBinding {
                    imported: imported.to_owned(),
                    local: local.to_owned(),
                    imported_span: span_on_line(line, line_number, imported_byte, imported.len()),
                    local_span: span_on_line(line, line_number, local_byte, local.len()),
                });
            }
            if bindings.is_empty() {
                if body.trim().is_empty() {
                    diagnostics.push(type_import_diagnostic(
                        path,
                        line_number,
                        leading + 1,
                        "named type import list cannot be empty",
                    ));
                }
                continue;
            }
            (String::new(), bindings)
        } else if !reexport && is_type_import_identifier(binding_text) {
            if !local_names.insert(binding_text.to_owned()) {
                diagnostics.push(type_import_diagnostic(
                    path,
                    line_number,
                    leading + 1,
                    format!("duplicate type import namespace `{binding_text}`"),
                ));
                continue;
            }
            (binding_text.to_owned(), Vec::new())
        } else {
            diagnostics.push(type_import_diagnostic(
                path,
                line_number,
                leading + 1,
                "type import must use a namespace or `{ Name, Name as LocalName }`",
            ));
            continue;
        };

        let namespace_byte = line.find(&namespace).unwrap_or(leading);
        let module_byte = line
            .find(&module)
            .unwrap_or(namespace_byte + namespace.len());
        imports.push(TypeImport {
            namespace,
            bindings,
            reexport,
            module: module.clone(),
            namespace_span: span_on_line(line, line_number, namespace_byte, binding_text.len()),
            module_span: span_on_line(line, line_number, module_byte, module.len()),
            span: SourceSpan {
                start: SourcePosition {
                    line: line_number,
                    column: leading + 1,
                },
                end: SourcePosition {
                    line: line_number,
                    column: line.chars().count() + 1,
                },
            },
        });
    }

    imports.sort_by_key(|import| (import.span.start.line, import.span.start.column));
    diagnostics.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.column));
    (imports, diagnostics)
}

fn parse_multiline_type_import(
    lines: &[&str],
    start: usize,
    end: usize,
    statement: &str,
) -> Result<TypeImport, String> {
    let (reexport, rest) = if let Some(rest) = strip_keywords(statement, &["import", "type"]) {
        (false, rest)
    } else if let Some(rest) = strip_keywords(statement, &["export", "type"])
        .filter(|rest| rest.trim_start().starts_with('{'))
    {
        (true, rest)
    } else {
        return Err("invalid multiline type import".to_owned());
    };
    let (binding_text, module_text) = split_from_clause(rest)
        .ok_or_else(|| "type import must end with `from \"module\"`".to_owned())?;
    let module = quoted_module(module_text.trim())
        .ok_or_else(|| "type import module must be a non-empty quoted string".to_owned())?;
    let binding_text = binding_text.trim();
    if !binding_text.starts_with('{') || !binding_text.ends_with('}') {
        return Err("multiline type imports require a named `{ ... }` list".to_owned());
    }
    let body = &binding_text[1..binding_text.len() - 1];
    let pairs = body
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(
            |item| match item.split_whitespace().collect::<Vec<_>>().as_slice() {
                [name] if is_type_import_identifier(name) => {
                    Ok(((*name).to_owned(), (*name).to_owned()))
                }
                [imported, "as", local]
                    if is_type_import_identifier(imported) && is_type_import_identifier(local) =>
                {
                    Ok(((*imported).to_owned(), (*local).to_owned()))
                }
                _ => Err("named type imports use `Name` or `Name as LocalName`".to_owned()),
            },
        )
        .collect::<Result<Vec<_>, _>>()?;
    if pairs.is_empty() {
        return Err("named type import list cannot be empty".to_owned());
    }

    let mut cursor = (start, lines[start].find('{').unwrap_or(0) + 1);
    let mut bindings = Vec::new();
    for (imported, local) in pairs {
        let (imported_line, imported_byte) = find_text_in_lines(lines, cursor, end, &imported)
            .ok_or_else(|| "could not locate imported type name".to_owned())?;
        let (local_line, local_byte) = if local == imported {
            (imported_line, imported_byte)
        } else {
            find_text_in_lines(
                lines,
                (imported_line, imported_byte + imported.len()),
                end,
                &local,
            )
            .ok_or_else(|| "could not locate local type name".to_owned())?
        };
        cursor = (local_line, local_byte + local.len());
        bindings.push(TypeImportBinding {
            imported: imported.clone(),
            local: local.clone(),
            imported_span: span_on_line(
                lines[imported_line],
                imported_line + 1,
                imported_byte,
                imported.len(),
            ),
            local_span: span_on_line(lines[local_line], local_line + 1, local_byte, local.len()),
        });
    }
    let module_line = (start..=end)
        .rev()
        .find(|line| lines[*line].contains(&module))
        .ok_or_else(|| "could not locate type import module".to_owned())?;
    let module_byte = lines[module_line].find(&module).unwrap_or(0);

    Ok(TypeImport {
        namespace: String::new(),
        namespace_span: bindings[0].local_span,
        bindings,
        reexport,
        module: module.clone(),
        module_span: span_on_line(
            lines[module_line],
            module_line + 1,
            module_byte,
            module.len(),
        ),
        span: SourceSpan {
            start: SourcePosition {
                line: start + 1,
                column: lines[start].len() - lines[start].trim_start().len() + 1,
            },
            end: SourcePosition {
                line: end + 1,
                column: lines[end].chars().count() + 1,
            },
        },
    })
}

fn find_text_in_lines(
    lines: &[&str],
    cursor: (usize, usize),
    end: usize,
    text: &str,
) -> Option<(usize, usize)> {
    for (line_index, line) in lines.iter().enumerate().take(end + 1).skip(cursor.0) {
        let start = if line_index == cursor.0 { cursor.1 } else { 0 };
        if let Some(offset) = line.get(start..)?.find(text) {
            return Some((line_index, start + offset));
        }
    }
    None
}

pub(crate) fn is_type_module_statement_line(line: &str) -> bool {
    let statement = strip_type_module_comment(line.trim())
        .trim_end_matches(';')
        .trim();
    strip_keywords(statement, &["import", "type"]).is_some()
        || strip_keywords(statement, &["export", "type"])
            .is_some_and(|rest| rest.trim_start().starts_with('{'))
}

fn strip_keywords<'a>(mut text: &'a str, keywords: &[&str]) -> Option<&'a str> {
    for keyword in keywords {
        text = text.trim_start();
        text = text.strip_prefix(keyword)?;
        if text
            .chars()
            .next()
            .is_some_and(|character| character == '_' || character.is_ascii_alphanumeric())
        {
            return None;
        }
    }
    Some(text)
}

fn split_from_clause(text: &str) -> Option<(&str, &str)> {
    let mut result = None;
    for (index, _) in text.match_indices("from") {
        let before = text[..index].chars().next_back();
        let after = text[index + 4..].chars().next();
        if before.is_some_and(char::is_whitespace) && after.is_some_and(char::is_whitespace) {
            result = Some((&text[..index], &text[index + 4..]));
        }
    }
    result
}

fn quoted_module(text: &str) -> Option<String> {
    let quote = text.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let end = text[1..].find(quote)? + 1;
    if !text[end + 1..].trim().is_empty() || end == 1 {
        return None;
    }
    Some(text[1..end].to_owned())
}

fn strip_type_module_comment(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut quote = None;
    let mut escaped = false;
    let mut index = 0;
    while index + 1 < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == active {
                quote = None;
            }
        } else if matches!(byte, b'\'' | b'"') {
            quote = Some(byte);
        } else if byte == b'-' && bytes[index + 1] == b'-' {
            return &text[..index];
        }
        index += 1;
    }
    text
}

fn is_type_import_identifier(text: &str) -> bool {
    !text.is_empty()
        && text.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_ascii_alphabetic()
                || (index > 0 && character.is_ascii_digit())
        })
}

fn span_on_line(line: &str, line_number: usize, byte: usize, len: usize) -> SourceSpan {
    SourceSpan {
        start: SourcePosition {
            line: line_number,
            column: column_for_byte(line, byte),
        },
        end: SourcePosition {
            line: line_number,
            column: column_for_byte(line, byte + len),
        },
    }
}

fn type_import_diagnostic(
    path: &Path,
    line: usize,
    column: usize,
    message: impl Into<String>,
) -> Diagnostic {
    Diagnostic::error(path, line, column, message).with_code(DiagnosticCode::SYNTAX_PARSE)
}

fn collect_block_tua_syntax(path: &Path, source: &str, block: &ast::Block, syntax: &mut TuaSyntax) {
    for stmt in block.stmts() {
        collect_stmt_tua_syntax(path, source, stmt, syntax);
    }
}

fn collect_stmt_tua_syntax(path: &Path, source: &str, stmt: &ast::Stmt, syntax: &mut TuaSyntax) {
    match stmt {
        ast::Stmt::TypeDeclaration(declaration) => {
            syntax
                .type_aliases
                .push(type_alias_from_declaration(path, declaration, source));
        }
        ast::Stmt::ExportedTypeDeclaration(declaration) => {
            let mut alias =
                type_alias_from_declaration(path, declaration.type_declaration(), source);
            alias.exported = true;
            alias.span = node_span(declaration);
            syntax.type_aliases.push(alias);
        }
        ast::Stmt::LocalAssignment(local) => {
            for (name, specifier) in local.names().iter().zip(local.type_specifiers()) {
                let Some(specifier) = specifier else {
                    continue;
                };

                syntax.local_annotations.push(LocalAnnotation {
                    name: token_text(name),
                    ty: tua_type_from_type_info_with_source(specifier.type_info(), source),
                    name_span: node_span(name),
                    span: node_span(specifier),
                    type_span: node_span(specifier.type_info()),
                });
            }
        }
        ast::Stmt::LocalFunction(function) => {
            let annotation = function_annotation(
                path,
                source,
                &syntax.source_positions,
                Some(token_text(function.name())),
                node_span(function.name()),
                function.body(),
                &mut syntax.diagnostics,
            );
            collect_parameter_default_references(source, &annotation, syntax);
            syntax.function_annotations.push(annotation);
            collect_block_tua_syntax(path, source, function.body().block(), syntax);
        }
        ast::Stmt::FunctionDeclaration(function) => {
            let annotation = function_annotation(
                path,
                source,
                &syntax.source_positions,
                Some(function.name().to_string()),
                node_span(function.name()),
                function.body(),
                &mut syntax.diagnostics,
            );
            collect_parameter_default_references(source, &annotation, syntax);
            syntax.function_annotations.push(annotation);
            collect_block_tua_syntax(path, source, function.body().block(), syntax);
        }
        ast::Stmt::CompoundAssignment(assignment) => {
            match compound_assignment_from_ast(path, assignment) {
                Ok(assignment) => syntax.compound_assignments.push(assignment),
                Err(diagnostic) => syntax.diagnostics.push(diagnostic),
            }
        }
        ast::Stmt::Do(block) => collect_block_tua_syntax(path, source, block.block(), syntax),
        ast::Stmt::If(if_stmt) => {
            collect_block_tua_syntax(path, source, if_stmt.block(), syntax);
            if let Some(else_ifs) = if_stmt.else_if() {
                for else_if in else_ifs {
                    collect_block_tua_syntax(path, source, else_if.block(), syntax);
                }
            }
            if let Some(else_block) = if_stmt.else_block() {
                collect_block_tua_syntax(path, source, else_block, syntax);
            }
        }
        ast::Stmt::GenericFor(for_stmt) => {
            collect_block_tua_syntax(path, source, for_stmt.block(), syntax);
        }
        ast::Stmt::NumericFor(for_stmt) => {
            collect_block_tua_syntax(path, source, for_stmt.block(), syntax);
        }
        ast::Stmt::Repeat(repeat) => collect_block_tua_syntax(path, source, repeat.block(), syntax),
        ast::Stmt::While(while_stmt) => {
            collect_block_tua_syntax(path, source, while_stmt.block(), syntax);
        }
        _ => {}
    }
}

fn type_alias_from_declaration(
    path: &Path,
    declaration: &TypeDeclaration,
    source: &str,
) -> TypeAlias {
    let mut ty = tua_type_from_type_info_with_source(declaration.type_definition(), source);
    let mut span = node_span(declaration);
    if matches!(ty, TuaType::Table(_)) {
        span = span.map(|span| complete_table_alias_span(source, span));
    }

    let name = token_text(declaration.type_name());
    let identity_span = node_span(declaration.type_name())
        .or(span)
        .expect("type alias declarations have a source span");
    let identity = TypeAliasId {
        module: crate::vfs::normalize_path(path),
        name: name.clone(),
        declaration: identity_span,
    };
    let generic_parameters = declaration
        .generics()
        .into_iter()
        .flat_map(|generics| generics.generics())
        .enumerate()
        .filter_map(|(ordinal, parameter)| {
            let full_moon::ast::luau::GenericParameterInfo::Name(token) = parameter.parameter()
            else {
                return None;
            };
            let name_span = node_span(token)?;
            Some(GenericParameter {
                id: TypeParameterId {
                    declaration: GenericDeclarationId::from(&identity),
                    ordinal,
                },
                name: token_text(token),
                name_span,
                protocol_bound: None,
                protocol_bound_error: None,
            })
        })
        .collect::<Vec<_>>();
    ty = bind_generic_parameter_references(&ty, &generic_parameters);

    TypeAlias {
        id: identity,
        name,
        ty,
        generic_parameters,
        kind: TypeAliasKind::Alias,
        name_span: node_span(declaration.type_name()),
        span,
        exported: false,
    }
}

pub(crate) fn bind_generic_parameter_references(
    ty: &TuaType,
    parameters: &[GenericParameter],
) -> TuaType {
    match ty {
        TuaType::Named(name) => parameters
            .iter()
            .find(|parameter| parameter.name == *name)
            .map(|parameter| TuaType::Parameter {
                id: parameter.id.clone(),
                name: parameter.name.clone(),
            })
            .unwrap_or_else(|| ty.clone()),
        TuaType::Applied {
            name,
            arguments,
            name_span,
            span,
        } => TuaType::Applied {
            name: name.clone(),
            arguments: arguments
                .iter()
                .map(|argument| bind_generic_parameter_references(argument, parameters))
                .collect(),
            name_span: *name_span,
            span: *span,
        },
        TuaType::Union(types) => TuaType::Union(
            types
                .iter()
                .map(|ty| bind_generic_parameter_references(ty, parameters))
                .collect(),
        ),
        TuaType::Table(fields) => TuaType::Table(
            fields
                .iter()
                .map(|field| TableFieldType {
                    name: field.name.clone(),
                    optional: field.optional,
                    ty: bind_generic_parameter_references(&field.ty, parameters),
                    name_span: field.name_span,
                    span: field.span,
                })
                .collect(),
        ),
        TuaType::Array(item) => TuaType::Array(Box::new(bind_generic_parameter_references(
            item, parameters,
        ))),
        TuaType::Tuple(items) => TuaType::Tuple(
            items
                .iter()
                .map(|ty| bind_generic_parameter_references(ty, parameters))
                .collect(),
        ),
        TuaType::Dictionary { key, value } => TuaType::Dictionary {
            key: Box::new(bind_generic_parameter_references(key, parameters)),
            value: Box::new(bind_generic_parameter_references(value, parameters)),
        },
        TuaType::Function {
            parameters: function_parameters,
            returns,
        } => TuaType::Function {
            parameters: function_parameters
                .iter()
                .map(|parameter| FunctionTypeParameter {
                    name: parameter.name.clone(),
                    ty: bind_generic_parameter_references(&parameter.ty, parameters),
                    optional: parameter.optional,
                    variadic: parameter.variadic,
                })
                .collect(),
            returns: returns
                .iter()
                .map(|ty| bind_generic_parameter_references(ty, parameters))
                .collect(),
        },
        TuaType::Parameter { .. } | TuaType::StringLiteral(_) => ty.clone(),
    }
}

fn complete_table_alias_span(source: &str, span: SourceSpan) -> SourceSpan {
    let mut depth = 0usize;
    let mut saw_open = false;

    for (index, line) in source.lines().enumerate().skip(span.start.line - 1) {
        let start_column = if index + 1 == span.start.line {
            span.start.column.saturating_sub(1)
        } else {
            0
        };
        let mut chars = line.chars().enumerate().skip(start_column).peekable();
        let mut quote = None;
        let mut escaped = false;

        while let Some((column, character)) = chars.next() {
            if let Some(active_quote) = quote {
                if escaped {
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == active_quote {
                    quote = None;
                }
                continue;
            }

            if matches!(character, '\'' | '"') {
                quote = Some(character);
                continue;
            }
            if character == '-'
                && chars
                    .peek()
                    .is_some_and(|(_, next_character)| *next_character == '-')
            {
                break;
            }

            match character {
                '{' => {
                    saw_open = true;
                    depth += 1;
                }
                '}' if saw_open => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return SourceSpan {
                            start: span.start,
                            end: SourcePosition {
                                line: index + 1,
                                column: column + 2,
                            },
                        };
                    }
                }
                _ => {}
            }
        }
    }

    span
}

fn collect_enum_declarations(path: &Path, source: &str, syntax: &mut TuaSyntax) {
    let lines = source.lines().collect::<Vec<_>>();
    let mut index = 0usize;

    while index < lines.len() {
        let line = lines[index];
        let Some((name, name_column, enum_column)) = enum_declaration(line) else {
            index += 1;
            continue;
        };

        let start_line = index + 1;
        let mut members = Vec::new();
        let mut seen_members = BTreeSet::new();
        let mut end_line = start_line;
        let mut found_end = false;
        index += 1;

        while index < lines.len() {
            let member_line = lines[index];
            end_line = index + 1;

            if member_line.trim() == "end" {
                found_end = true;
                index += 1;
                break;
            }

            match enum_member(member_line) {
                Ok(Some((member, column))) => {
                    if !seen_members.insert(member.clone()) {
                        syntax.diagnostics.push(enum_diagnostic(
                            path,
                            end_line,
                            column,
                            format!("duplicate enum member `{member}`"),
                        ));
                    }

                    members.push(TuaType::StringLiteral(member));
                }
                Ok(None) => {}
                Err((column, message)) => {
                    syntax
                        .diagnostics
                        .push(enum_diagnostic(path, end_line, column, message));
                }
            }

            index += 1;
        }

        if !found_end {
            syntax.diagnostics.push(enum_diagnostic(
                path,
                start_line,
                enum_column,
                format!("unterminated enum `{name}`: expected `end`"),
            ));
        }

        let name_len = name.chars().count();

        let declaration_span = SourceSpan {
            start: SourcePosition {
                line: start_line,
                column: name_column,
            },
            end: SourcePosition {
                line: start_line,
                column: name_column + name_len,
            },
        };
        syntax.type_aliases.push(TypeAlias {
            id: TypeAliasId {
                module: path.to_path_buf(),
                name: name.clone(),
                declaration: declaration_span,
            },
            name,
            ty: TuaType::Union(members),
            generic_parameters: Vec::new(),
            kind: TypeAliasKind::Enum,
            name_span: Some(declaration_span),
            span: Some(SourceSpan {
                start: SourcePosition {
                    line: start_line,
                    column: enum_column,
                },
                end: SourcePosition {
                    line: end_line,
                    column: lines
                        .get(end_line.saturating_sub(1))
                        .map(|line| line.chars().count() + 1)
                        .unwrap_or(1),
                },
            }),
            exported: false,
        });
    }
}

fn enum_declaration(line: &str) -> Option<(String, usize, usize)> {
    let enum_column = line
        .chars()
        .take_while(|character| character.is_whitespace())
        .count()
        + 1;
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("enum")?;

    if !rest
        .chars()
        .next()
        .is_some_and(|character| character.is_whitespace())
    {
        return None;
    }

    let name_start = line.len() - rest.len() + rest.len() - rest.trim_start().len();
    let rest = rest.trim_start();
    let name = rest
        .chars()
        .take_while(|character| *character == '_' || character.is_ascii_alphanumeric())
        .collect::<String>();

    if name.is_empty() {
        return None;
    }

    Some((name, line[..name_start].chars().count() + 1, enum_column))
}

fn enum_member(line: &str) -> Result<Option<(String, usize)>, (usize, String)> {
    let trimmed = line.trim_start();

    if trimmed.is_empty() || trimmed.starts_with("--") {
        return Ok(None);
    }

    let column = line.chars().count() - trimmed.chars().count() + 1;
    let Some((member, rest)) = parse_short_string_literal(trimmed) else {
        return Err((
            column,
            "invalid enum member: expected a string literal".to_owned(),
        ));
    };

    let rest = rest.trim_start();
    let rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();

    if rest.is_empty() || rest.starts_with("--") {
        Ok(Some((member, column)))
    } else {
        Err((
            column + trimmed.len() - rest.len(),
            "invalid enum member: expected line end, comma, or comment after string literal"
                .to_owned(),
        ))
    }
}

fn parse_short_string_literal(text: &str) -> Option<(String, &str)> {
    let mut chars = text.char_indices();
    let (_, quote) = chars.next()?;

    if quote != '"' && quote != '\'' {
        return None;
    }

    let mut value = String::new();
    let mut escaped = false;

    for (index, character) in chars {
        if escaped {
            value.push(character);
            escaped = false;
            continue;
        }

        if character == '\\' {
            escaped = true;
            continue;
        }

        if character == quote {
            return Some((value, &text[index + character.len_utf8()..]));
        }

        value.push(character);
    }

    None
}

fn enum_diagnostic(
    path: &Path,
    line: usize,
    column: usize,
    message: impl Into<String>,
) -> Diagnostic {
    Diagnostic::error(path, line, column, message).with_code(DiagnosticCode::SYNTAX_PARSE)
}

fn function_annotation(
    path: &Path,
    source: &str,
    positions: &SourcePositionIndex,
    name: Option<String>,
    name_span: Option<SourceSpan>,
    body: &ast::FunctionBody,
    diagnostics: &mut Vec<Diagnostic>,
) -> FunctionAnnotation {
    let generic_header = body
        .generics()
        .and_then(|generics| GenericHeaderSource::new(source, generics));
    let generic_parameters = body
        .generics()
        .into_iter()
        .flat_map(|generics| generics.generics())
        .enumerate()
        .filter_map(|(ordinal, parameter)| {
            let full_moon::ast::luau::GenericParameterInfo::Name(token) = parameter.parameter()
            else {
                return None;
            };
            let name_span = node_span(token)?;
            let declaration = GenericDeclarationId {
                module: crate::vfs::normalize_path(path),
                kind: GenericDeclarationKind::Function,
                name: name
                    .clone()
                    .unwrap_or_else(|| "<anonymous-function>".to_owned()),
                declaration: body.generics().and_then(node_span).unwrap_or(name_span),
            };
            let protocol_bound = generic_header.as_ref().and_then(|header| {
                parse_generic_protocol_bound(path, source, header, name_span, diagnostics)
            });
            Some(GenericParameter {
                id: TypeParameterId {
                    declaration,
                    ordinal,
                },
                name: token_text(token),
                name_span,
                protocol_bound,
                protocol_bound_error: None,
            })
        })
        .collect::<Vec<_>>();
    let parameter_names = body
        .parameters()
        .iter()
        .filter_map(|parameter| {
            let ast::Parameter::Name(name) = parameter else {
                return None;
            };

            Some(token_text(name))
        })
        .collect::<Vec<_>>();
    let parameter_count = parameter_names.len();
    let has_varargs = body
        .parameters()
        .iter()
        .any(|parameter| matches!(parameter, ast::Parameter::Ellipsis(_)));
    let default_parameters = parameter_defaults_from_body(source, positions, body);
    let optional_parameters = parameter_optionals_from_body(source, positions, body);
    let required_parameter_count = required_parameter_count_for_optional_parameters(
        path,
        &parameter_names,
        &default_parameters,
        &optional_parameters,
        diagnostics,
    );
    let parameters = body
        .parameters()
        .iter()
        .zip(body.type_specifiers())
        .filter_map(|(parameter, specifier)| {
            let specifier = specifier?;
            let ast::Parameter::Name(name) = parameter else {
                return None;
            };

            Some(ParameterAnnotation {
                name: token_text(name),
                ty: bind_generic_parameter_references(
                    &tua_type_from_type_info_with_source(specifier.type_info(), source),
                    &generic_parameters,
                ),
                name_span: node_span(name),
                span: node_span(specifier),
            })
        })
        .collect();
    let signature_parameters = body
        .parameters()
        .iter()
        .zip(body.type_specifiers())
        .filter_map(|(parameter, specifier)| {
            let ast::Parameter::Name(name) = parameter else {
                return None;
            };
            Some(FunctionSignatureParameter {
                name: token_text(name),
                ty: specifier.map(|specifier| {
                    bind_generic_parameter_references(
                        &tua_type_from_type_info_with_source(specifier.type_info(), source),
                        &generic_parameters,
                    )
                }),
                name_span: node_span(name),
            })
        })
        .collect();

    FunctionAnnotation {
        name,
        name_span,
        parameters,
        signature_parameters,
        parameter_count,
        required_parameter_count,
        has_varargs,
        vararg_type: body
            .parameters()
            .iter()
            .zip(body.type_specifiers())
            .find_map(|(parameter, specifier)| {
                matches!(parameter, ast::Parameter::Ellipsis(_))
                    .then(|| {
                        specifier.map(|s| {
                            bind_generic_parameter_references(
                                &tua_type_from_type_info_with_source(s.type_info(), source),
                                &generic_parameters,
                            )
                        })
                    })
                    .flatten()
            }),
        default_parameters,
        optional_parameters,
        return_type: body.return_type().map(|specifier| {
            bind_generic_parameter_references(
                &tua_type_from_type_info_with_source(specifier.type_info(), source),
                &generic_parameters,
            )
        }),
        generic_parameters,
        span: node_span(body),
    }
}

struct GenericHeaderSource<'a> {
    base_byte: usize,
    text: &'a str,
    chars: Vec<char>,
    protected: Vec<bool>,
}

impl<'a> GenericHeaderSource<'a> {
    fn new(source: &'a str, generics: &ast::luau::GenericDeclaration) -> Option<Self> {
        let span = node_span(generics)?;
        let base_byte = byte_for_source_position(source, span.start)?;
        let end_byte = normalize::generic_header_end(source, base_byte)?;
        let text = source.get(base_byte..end_byte)?;
        let chars = text.chars().collect::<Vec<_>>();
        let protected = normalize::protected_syntax_characters(&chars);
        Some(Self {
            base_byte,
            text,
            chars,
            protected,
        })
    }
}

fn parse_generic_protocol_bound(
    path: &Path,
    source: &str,
    header: &GenericHeaderSource<'_>,
    name_span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<GenericProtocolBound> {
    let name_end = crate::source_text::byte_for_position(source, name_span.end)?;
    let name_end_in_header = name_end.checked_sub(header.base_byte)?;
    let name_end_char = header.text[..name_end_in_header].chars().count();
    let colon = skip_generic_trivia(&header.chars, &header.protected, name_end_char);
    if header.chars.get(colon) != Some(&':') || header.protected[colon] {
        return None;
    }

    let bound_start = skip_generic_trivia(&header.chars, &header.protected, colon + 1);
    let bound_limit = (bound_start..header.chars.len())
        .find(|index| matches!(header.chars[*index], ',' | '>') && !header.protected[*index])
        .unwrap_or(header.chars.len());
    let bound_end = scan_qualified_protocol_name(&header.chars, bound_start, bound_limit);
    let start = header.base_byte + char_offset_to_byte(header.text, bound_start);
    let finish = header.base_byte + char_offset_to_byte(header.text, bound_end);
    let bound = &source[start..finish];
    let trailing = skip_generic_trivia(&header.chars, &header.protected, bound_end);
    if !is_qualified_protocol_name(bound) || trailing != bound_limit {
        let (message, start, finish) = if bound_start == bound_limit {
            (
                "expected a protocol name after generic bound `:`",
                header.base_byte + char_offset_to_byte(header.text, colon),
                header.base_byte + char_offset_to_byte(header.text, colon + 1),
            )
        } else {
            (
                "generic bounds support one protocol name; multiple or non-protocol bounds are unsupported",
                start,
                finish.max(start + 1),
            )
        };
        let position = SourcePositionIndex::new(source).position(start);
        let mut diagnostic = Diagnostic::error(path, position.line, position.column, message)
            .with_code(DiagnosticCode::SYNTAX_PARSE);
        let end_position = SourcePositionIndex::new(source).position(finish);
        diagnostic.end_line = end_position.line;
        diagnostic.end_column = end_position.column.max(position.column + 1);
        diagnostics.push(diagnostic);
        return None;
    }

    let span = SourceSpan {
        start: SourcePositionIndex::new(source).position(start),
        end: SourcePositionIndex::new(source).position(finish),
    };
    Some(GenericProtocolBound {
        name: bound.to_owned(),
        span,
        identity: None,
    })
}

fn skip_generic_trivia(chars: &[char], protected: &[bool], mut index: usize) -> usize {
    while index < chars.len() {
        if chars[index].is_whitespace() {
            index += 1;
        } else if protected[index] && chars[index] == '-' && chars.get(index + 1) == Some(&'-') {
            index = normalize::comment_end(chars, index).unwrap_or(index + 2);
        } else {
            break;
        }
    }
    index
}

fn scan_qualified_protocol_name(chars: &[char], start: usize, limit: usize) -> usize {
    let is_identifier_start = |character: char| character == '_' || character.is_ascii_alphabetic();
    let is_identifier_continue =
        |character: char| character == '_' || character.is_ascii_alphanumeric();
    let mut index = start;

    if index >= limit || !is_identifier_start(chars[index]) {
        return index;
    }
    index += 1;
    while index < limit && is_identifier_continue(chars[index]) {
        index += 1;
    }
    while index < limit && chars[index] == '.' {
        let segment_start = index + 1;
        if segment_start >= limit || !is_identifier_start(chars[segment_start]) {
            break;
        }
        index = segment_start + 1;
        while index < limit && is_identifier_continue(chars[index]) {
            index += 1;
        }
    }
    index
}

fn char_offset_to_byte(source: &str, char_offset: usize) -> usize {
    source
        .char_indices()
        .nth(char_offset)
        .map_or(source.len(), |(byte, _)| byte)
}

pub(crate) fn is_qualified_protocol_name(value: &str) -> bool {
    !value.is_empty()
        && value.split('.').all(|segment| {
            let mut characters = segment.chars();
            characters
                .next()
                .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
                && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
        })
}

fn parameter_optionals_from_body(
    source: &str,
    positions: &SourcePositionIndex,
    body: &ast::FunctionBody,
) -> Vec<ParameterOptional> {
    let Some((inner, inner_start)) =
        parameter_list_inner(source, positions, body.parameters_parentheses())
    else {
        return Vec::new();
    };

    split_parameter_parts(inner, inner_start)
        .into_iter()
        .filter_map(|part| parameter_optional_from_part(source, part))
        .collect()
}

fn parameter_defaults_from_body(
    source: &str,
    positions: &SourcePositionIndex,
    body: &ast::FunctionBody,
) -> Vec<ParameterDefault> {
    let Some((inner, inner_start)) =
        parameter_list_inner(source, positions, body.parameters_parentheses())
    else {
        return Vec::new();
    };

    split_parameter_parts(inner, inner_start)
        .into_iter()
        .filter_map(|part| parameter_default_from_part(source, part))
        .collect()
}

fn collect_parameter_default_references(
    source: &str,
    function: &FunctionAnnotation,
    syntax: &mut TuaSyntax,
) {
    let Some(function_span) = function.span else {
        return;
    };

    for default in &function.default_parameters {
        let Some(default_span) = default.span else {
            continue;
        };
        let Some(expression_end) = byte_for_source_position(source, default_span.end) else {
            continue;
        };
        let Some(expression_start) = expression_end.checked_sub(default.expression.len()) else {
            continue;
        };

        syntax.parameter_default_references.extend(
            parameter_default_references(
                source,
                &default.expression,
                expression_start,
                syntax.default_analysis_depth + 1,
            )
            .into_iter()
            .map(|(name, position)| model::ParameterDefaultReference {
                function_span,
                name,
                position,
            }),
        );
    }
}

fn parameter_default_references(
    source: &str,
    expression: &str,
    expression_start: usize,
    depth: usize,
) -> Vec<(String, SourcePosition)> {
    // Nested defaults are strictly smaller expressions, with the same bounded
    // depth as default lowering. Reuse their parsed facts rather than scanning text.
    if depth > 64 {
        return Vec::new();
    }
    const RETURN_PREFIX: &str = "return ";

    let wrapper = format!("{RETURN_PREFIX}{expression}");
    let normalized = normalize_tua_source(wrapper);
    let Ok(raw) = parse_raw_source(
        PathBuf::from("<parameter-default>"),
        normalized.original,
        normalized.parser_source,
        normalized.parser_provenance,
        normalized.native_array_types,
        LuaVersion::luau(),
        ParsedLanguage::Tua,
    ) else {
        return Vec::new();
    };
    let syntax = collect_tua_syntax_at_depth(&raw.path, &raw.source, &raw.ast, depth);
    let parsed = ParsedSource::from_raw_and_typed(
        raw,
        TypedSourceModel {
            parameter_default_references: syntax.parameter_default_references,
            ..TypedSourceModel::default()
        },
    );
    let scope_map = crate::scope::scope_map_parsed_source(&parsed);
    let mut seen = BTreeSet::new();
    let mut references = Vec::new();

    for reference in scope_map.references() {
        if matches!(
            reference.resolution,
            crate::scope::ScopeResolution::Symbol(_)
        ) {
            continue;
        }

        let Some(wrapper_byte) = byte_for_source_position(&parsed.source, reference.span.start)
        else {
            continue;
        };
        let Some(relative_byte) = wrapper_byte.checked_sub(RETURN_PREFIX.len()) else {
            continue;
        };
        let position = source_position_for_byte(source, expression_start + relative_byte);
        let key = (reference.name.clone(), position.line, position.column);

        if seen.insert(key) {
            references.push((reference.name.clone(), position));
        }
    }

    references
}

fn required_parameter_count_for_optional_parameters(
    path: &Path,
    parameter_names: &[String],
    defaults: &[ParameterDefault],
    optionals: &[ParameterOptional],
    diagnostics: &mut Vec<Diagnostic>,
) -> usize {
    let mut required = 0usize;
    let mut seen_optional = false;
    let mut reported_non_trailing = false;
    let mut first_optional_span = None;
    let mut first_optional_is_default = false;

    for name in parameter_names {
        let default = defaults.iter().find(|default| default.name == *name);
        let optional = optionals.iter().find(|optional| optional.name == *name);
        let has_optional = default.is_some() || optional.is_some();

        if has_optional {
            if !seen_optional {
                first_optional_span = optional
                    .and_then(|optional| optional.span)
                    .or_else(|| default.and_then(|default| default.span));
                first_optional_is_default = optional.is_none() && default.is_some();
            }
            seen_optional = true;
            continue;
        }

        if seen_optional && !reported_non_trailing {
            reported_non_trailing = true;
            let message = if first_optional_is_default {
                "default parameters must be trailing"
            } else {
                "optional parameters must be trailing"
            };
            diagnostics.push(
                Diagnostic::error(
                    path,
                    first_optional_span.map(|span| span.start.line).unwrap_or(1),
                    first_optional_span
                        .map(|span| span.start.column)
                        .unwrap_or(1),
                    message,
                )
                .with_code(DiagnosticCode::SYNTAX_PARSE),
            );
        } else {
            required += 1;
        }
    }

    required
}

fn parameter_list_inner<'a>(
    source: &'a str,
    positions: &SourcePositionIndex,
    parentheses: &ast::span::ContainedSpan,
) -> Option<(&'a str, usize)> {
    let span = node_span(parentheses)?;
    let start = positions.byte(source, span.start)?;
    let end = positions.byte(source, span.end).unwrap_or(source.len());
    let range = source.get(start..end)?;
    let open = range.find('(')?;
    let close = range.rfind(')')?;

    if close <= open {
        return None;
    }

    let inner_start = start + open + 1;
    let inner_end = start + close;

    Some((source.get(inner_start..inner_end)?, inner_start))
}

#[derive(Clone, Copy)]
struct ParameterPart<'a> {
    text: &'a str,
    start: usize,
}

fn split_parameter_parts(input: &str, base: usize) -> Vec<ParameterPart<'_>> {
    let bytes = input.as_bytes();
    let mut parts = Vec::new();
    let mut state = ParameterScanState::Code;
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut index = 0usize;

    while index < bytes.len() {
        match &mut state {
            ParameterScanState::Code => {
                if bytes[index] == b'\'' || bytes[index] == b'"' {
                    state = ParameterScanState::ShortString {
                        quote: bytes[index],
                        escaped: false,
                    };
                    index += 1;
                    continue;
                }

                if bytes[index..].starts_with(b"[[") {
                    state = ParameterScanState::LongString;
                    index += 2;
                    continue;
                }

                match bytes[index] {
                    b'(' | b'{' | b'[' => depth += 1,
                    b')' | b'}' | b']' => depth = depth.saturating_sub(1),
                    b',' if depth == 0 => {
                        parts.push(ParameterPart {
                            text: &input[start..index],
                            start: base + start,
                        });
                        start = index + 1;
                    }
                    _ => {}
                }

                index += 1;
            }
            ParameterScanState::ShortString { quote, escaped } => {
                if *escaped {
                    *escaped = false;
                } else if bytes[index] == b'\\' {
                    *escaped = true;
                } else if bytes[index] == *quote {
                    state = ParameterScanState::Code;
                }

                index += 1;
            }
            ParameterScanState::LongString => {
                if bytes[index..].starts_with(b"]]") {
                    index += 2;
                    state = ParameterScanState::Code;
                } else {
                    index += 1;
                }
            }
        }
    }

    parts.push(ParameterPart {
        text: &input[start..],
        start: base + start,
    });
    parts
}

fn parameter_optional_from_part(
    source: &str,
    part: ParameterPart<'_>,
) -> Option<ParameterOptional> {
    let trimmed_start = leading_ascii_whitespace(part.text);
    let trimmed = &part.text[trimmed_start..];
    let name_end_relative = identifier_end(trimmed)?;
    let after_name_untrimmed = &trimmed[name_end_relative..];
    let after_name = after_name_untrimmed.trim_start();

    if !after_name.starts_with("?:") {
        return None;
    }

    let name = trimmed[..name_end_relative].to_owned();
    let name_start = part.start + trimmed_start;
    let name_end = name_start + name.len();
    let whitespace_after_name = after_name_untrimmed.len() - after_name.len();
    let marker_end_relative = name_end_relative + whitespace_after_name + 2;
    let span_end = part.start + trimmed_start + marker_end_relative;

    Some(ParameterOptional {
        name,
        name_span: Some(SourceSpan {
            start: source_position_for_byte(source, name_start),
            end: source_position_for_byte(source, name_end),
        }),
        span: Some(SourceSpan {
            start: source_position_for_byte(source, name_start),
            end: source_position_for_byte(source, span_end),
        }),
    })
}

fn parameter_default_from_part(source: &str, part: ParameterPart<'_>) -> Option<ParameterDefault> {
    let trimmed_start = leading_ascii_whitespace(part.text);
    let trimmed = &part.text[trimmed_start..];
    let name_end = identifier_end(trimmed)?;
    let name = trimmed[..name_end].to_owned();
    let equal = top_level_equal(trimmed)?;
    let expression = trimmed[equal + 1..].trim();

    if expression.is_empty() {
        return None;
    }

    let name_start = part.start + trimmed_start;
    let name_end = name_start + name.len();
    let span_start = name_start;
    let span_end = part.start + trimmed_start + trimmed.trim_end().len();

    Some(ParameterDefault {
        name,
        expression: expression.to_owned(),
        name_span: Some(SourceSpan {
            start: source_position_for_byte(source, name_start),
            end: source_position_for_byte(source, name_end),
        }),
        span: Some(SourceSpan {
            start: source_position_for_byte(source, span_start),
            end: source_position_for_byte(source, span_end),
        }),
    })
}

fn leading_ascii_whitespace(input: &str) -> usize {
    input
        .bytes()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(input.len())
}

fn identifier_end(input: &str) -> Option<usize> {
    let bytes = input.as_bytes();

    if !bytes
        .first()
        .is_some_and(|byte| *byte == b'_' || byte.is_ascii_alphabetic())
    {
        return None;
    }

    Some(
        bytes
            .iter()
            .position(|byte| !(*byte == b'_' || byte.is_ascii_alphanumeric()))
            .unwrap_or(bytes.len()),
    )
}

fn top_level_equal(input: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut state = ParameterScanState::Code;
    let mut depth = 0usize;
    let mut index = 0usize;

    while index < bytes.len() {
        match &mut state {
            ParameterScanState::Code => {
                if bytes[index] == b'\'' || bytes[index] == b'"' {
                    state = ParameterScanState::ShortString {
                        quote: bytes[index],
                        escaped: false,
                    };
                    index += 1;
                    continue;
                }

                if bytes[index..].starts_with(b"[[") {
                    state = ParameterScanState::LongString;
                    index += 2;
                    continue;
                }

                match bytes[index] {
                    b'(' | b'{' | b'[' => depth += 1,
                    b')' | b'}' | b']' => depth = depth.saturating_sub(1),
                    b'=' if depth == 0 => return Some(index),
                    _ => {}
                }

                index += 1;
            }
            ParameterScanState::ShortString { quote, escaped } => {
                if *escaped {
                    *escaped = false;
                } else if bytes[index] == b'\\' {
                    *escaped = true;
                } else if bytes[index] == *quote {
                    state = ParameterScanState::Code;
                }

                index += 1;
            }
            ParameterScanState::LongString => {
                if bytes[index..].starts_with(b"]]") {
                    index += 2;
                    state = ParameterScanState::Code;
                } else {
                    index += 1;
                }
            }
        }
    }

    None
}

#[derive(Clone, Copy)]
enum ParameterScanState {
    Code,
    ShortString { quote: u8, escaped: bool },
    LongString,
}

fn byte_for_source_position(source: &str, position: SourcePosition) -> Option<usize> {
    let mut offset = 0usize;

    for (line_index, line) in source.split_inclusive('\n').enumerate() {
        if line_index + 1 == position.line {
            let line = line.trim_end_matches(['\n', '\r']);
            return Some(offset + byte_for_column(line, position.column));
        }

        offset += line.len();
    }

    (position.line == source.lines().count() + 1).then_some(source.len())
}

fn source_position_for_byte(source: &str, byte: usize) -> SourcePosition {
    let byte = byte.min(source.len());
    let before = &source[..byte];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = before.rfind('\n').map(|index| index + 1).unwrap_or(0);
    let column = column_for_byte(&source[line_start..byte], byte - line_start);

    SourcePosition { line, column }
}

fn compound_assignment_from_ast(
    path: &Path,
    assignment: &ast::CompoundAssignment,
) -> Result<CompoundAssignment, Diagnostic> {
    let operator = compound_operator_from_ast(assignment.compound_operator()).ok_or_else(|| {
        diagnostic_for_node(
            path,
            assignment.compound_operator(),
            "unsupported compound assignment operator: expected one of +=, -=, *=, /=, %=",
        )
    })?;

    let lhs = if let Some(parts) = plain_field_chain_from_var(assignment.lhs()) {
        CompoundAssignmentTarget::FieldChain(parts)
    } else if matches!(assignment.lhs(), Var::Expression(expression)
        if matches!(expression.suffixes().last(), Some(Suffix::Index(_))))
    {
        CompoundAssignmentTarget::Indexed(assignment.lhs().to_string().trim().to_owned())
    } else {
        return Err(diagnostic_for_node(
            path,
            assignment.lhs(),
            "invalid compound assignment left-hand side: expected an assignable variable or index",
        ));
    };

    Ok(CompoundAssignment {
        lhs,
        operator,
        rhs: assignment.rhs().to_string().trim().to_owned(),
        span: node_span(assignment),
    })
}

fn compound_operator_from_ast(operator: &ast::CompoundOp) -> Option<CompoundOperator> {
    match operator {
        ast::CompoundOp::PlusEqual(_) => Some(CompoundOperator::Add),
        ast::CompoundOp::MinusEqual(_) => Some(CompoundOperator::Subtract),
        ast::CompoundOp::StarEqual(_) => Some(CompoundOperator::Multiply),
        ast::CompoundOp::SlashEqual(_) => Some(CompoundOperator::Divide),
        ast::CompoundOp::PercentEqual(_) => Some(CompoundOperator::Modulo),
        _ => None,
    }
}

fn tua_type_from_type_info_with_source(type_info: &TypeInfo, source: &str) -> TuaType {
    let mut ty = tua_type_from_type_info(type_info);
    complete_generic_type_spans(&mut ty, source);
    ty
}

fn complete_generic_type_spans(ty: &mut TuaType, source: &str) {
    match ty {
        TuaType::Applied {
            arguments,
            name_span,
            span,
            ..
        } => {
            if let Some(name_span) = name_span {
                if let Some(start_byte) = byte_for_source_position(source, name_span.end) {
                    let bytes = source.as_bytes();
                    if let Some(open_relative) =
                        bytes[start_byte..].iter().position(|byte| *byte == b'<')
                    {
                        let open = start_byte + open_relative;
                        let mut depth = 0usize;
                        let mut close = None;
                        for (offset, byte) in bytes[open..].iter().enumerate() {
                            match byte {
                                b'<' => depth += 1,
                                b'>' => {
                                    depth = depth.saturating_sub(1);
                                    if depth == 0 {
                                        close = Some(open + offset + 1);
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(close) = close {
                            let end = source_position_for_byte(source, close);
                            *span = Some(SourceSpan {
                                start: name_span.start,
                                end,
                            });
                        }
                    }
                }
            }
            for argument in arguments {
                complete_generic_type_spans(argument, source);
            }
        }
        TuaType::Union(items) | TuaType::Tuple(items) => {
            for item in items {
                complete_generic_type_spans(item, source);
            }
        }
        TuaType::Table(fields) => {
            for field in fields {
                complete_generic_type_spans(&mut field.ty, source);
            }
        }
        TuaType::Array(item) => complete_generic_type_spans(item, source),
        TuaType::Dictionary { key, value } => {
            complete_generic_type_spans(key, source);
            complete_generic_type_spans(value, source);
        }
        TuaType::Function {
            parameters,
            returns,
        } => {
            for parameter in parameters {
                complete_generic_type_spans(&mut parameter.ty, source);
            }
            for result in returns {
                complete_generic_type_spans(result, source);
            }
        }
        TuaType::Named(_) | TuaType::Parameter { .. } | TuaType::StringLiteral(_) => {}
    }
}

pub(crate) fn tua_type_from_type_info(type_info: &TypeInfo) -> TuaType {
    match type_info {
        TypeInfo::Basic(token) => TuaType::Named(token_text(token)),
        TypeInfo::Generic { base, generics, .. } => TuaType::Applied {
            name: token_text(base),
            arguments: generics.iter().map(tua_type_from_type_info).collect(),
            name_span: node_span(base),
            span: node_span(type_info),
        },
        TypeInfo::String(token) => {
            TuaType::StringLiteral(unquote_short_string_token(&token_text(token)))
        }
        TypeInfo::Array { type_info, .. } => {
            let item = tua_type_from_type_info(type_info);
            let item = match item {
                TuaType::Tuple(mut items) if items.len() == 1 => items.remove(0),
                other => other,
            };

            TuaType::Array(Box::new(item))
        }
        TypeInfo::Optional { base, .. } => TuaType::Union(vec![
            tua_type_from_type_info(base),
            TuaType::Named("nil".to_owned()),
        ]),
        TypeInfo::Union(union) => {
            TuaType::Union(union.types().iter().map(tua_type_from_type_info).collect())
        }
        TypeInfo::Tuple { types, .. } => {
            TuaType::Tuple(types.iter().map(tua_type_from_type_info).collect())
        }
        TypeInfo::Callback {
            generics: None,
            arguments,
            return_type,
            ..
        } => TuaType::Function {
            parameters: arguments
                .iter()
                .map(function_type_parameter_from_type_argument)
                .collect(),
            returns: function_return_types_from_type_info(return_type),
        },
        TypeInfo::Table { fields, .. } => {
            let fields = fields.iter().collect::<Vec<_>>();

            if let [field] = fields.as_slice() {
                if let TypeFieldKey::IndexSignature { inner, .. } = field.key() {
                    return TuaType::Dictionary {
                        key: Box::new(tua_type_from_type_info(inner)),
                        value: Box::new(tua_type_from_type_info(field.value())),
                    };
                }
            }

            TuaType::Table(
                fields
                    .into_iter()
                    .filter_map(table_field_type_from_type_field)
                    .collect(),
            )
        }
        TypeInfo::Module {
            module, type_info, ..
        } => match type_info.as_ref() {
            IndexedTypeInfo::Basic(name) => {
                TuaType::Named(format!("{}.{}", token_text(module), token_text(name)))
            }
            IndexedTypeInfo::Generic { base, generics, .. } => TuaType::Applied {
                name: format!("{}.{}", token_text(module), token_text(base)),
                arguments: generics.iter().map(tua_type_from_type_info).collect(),
                name_span: node_span(base),
                span: node_span(type_info.as_ref()),
            },
            _ => TuaType::Named(type_info.to_string()),
        },
        other => TuaType::Named(other.to_string()),
    }
}

fn function_type_parameter_from_type_argument(argument: &TypeArgument) -> FunctionTypeParameter {
    let (variadic, type_info) = match argument.type_info() {
        TypeInfo::Variadic { type_info, .. } => (true, type_info.as_ref()),
        type_info => (false, type_info),
    };
    let (optional, ty) = match type_info {
        TypeInfo::Optional { base, .. } => (true, tua_type_from_type_info(base)),
        _ => (false, tua_type_from_type_info(type_info)),
    };

    FunctionTypeParameter {
        name: argument.name().map(|(name, _)| token_text(name)),
        ty,
        optional,
        variadic,
    }
}

fn function_return_types_from_type_info(type_info: &TypeInfo) -> Vec<TuaType> {
    match type_info {
        TypeInfo::Tuple { types, .. } => types.iter().map(tua_type_from_type_info).collect(),
        _ => vec![tua_type_from_type_info(type_info)],
    }
}

fn unquote_short_string_token(value: &str) -> String {
    parse_short_string_literal(value)
        .map(|(literal, _)| literal)
        .unwrap_or_else(|| value.to_owned())
}

fn table_field_type_from_type_field(field: &TypeField) -> Option<TableFieldType> {
    let key = match field.key() {
        TypeFieldKey::Name(key) => key,
        _ => return None,
    };

    let mut name = token_text(key);
    let key_optional = name.ends_with('?');

    if key_optional {
        name.pop();
    }

    let (value_optional, ty) = table_field_value_type(field.value());

    Some(TableFieldType {
        name,
        optional: key_optional || value_optional,
        ty,
        name_span: node_span(key),
        span: node_span(field),
    })
}

fn table_field_value_type(type_info: &TypeInfo) -> (bool, TuaType) {
    match type_info {
        TypeInfo::Optional { base, .. } => (true, tua_type_from_type_info(base)),
        TypeInfo::Union(union) => {
            // Normalized `field?: A | B` ends in `A | B?`. Recover the
            // field optionality without discarding any union alternatives.
            let fields = union
                .types()
                .iter()
                .map(table_field_value_type)
                .collect::<Vec<_>>();
            let optional = fields.iter().any(|(optional, _)| *optional);
            (
                optional,
                TuaType::Union(fields.into_iter().map(|(_, ty)| ty).collect()),
            )
        }
        _ => (false, tua_type_from_type_info(type_info)),
    }
}

fn node_span(node: &impl Node) -> Option<SourceSpan> {
    node.range()
        .map(|(start, end)| SourceSpan::from_range(start, end))
}

fn token_text(token: &full_moon::tokenizer::TokenReference) -> String {
    token.token().to_string().trim().to_owned()
}

fn parser_error_to_diagnostic(path: &Path, error: full_moon::Error) -> Diagnostic {
    let (start, end) = error.range();
    let position = SourcePosition::from_full_moon(start);
    let reserved_name = reserved_name_error(&error);
    let underline_keyword = reserved_name.is_some();
    let mut diagnostic = Diagnostic::error(
        path,
        position.line,
        position.column,
        reserved_name.unwrap_or_else(|| error.error_message().into_owned()),
    )
    .with_code(DiagnosticCode::SYNTAX_PARSE);
    if underline_keyword {
        let end = SourcePosition::from_full_moon(end);
        diagnostic = diagnostic.with_range(position.line, position.column, end.line, end.column);
    }
    diagnostic
}

// Refine identifier errors from the parser rather than maintaining another
// keyword list or rejecting valid shadowing of built-in names.
fn reserved_name_error(error: &full_moon::Error) -> Option<String> {
    let full_moon::Error::AstError(error) = error else {
        return None;
    };
    let full_moon::tokenizer::TokenType::Symbol { symbol } = error.token().token_type() else {
        return None;
    };
    let keyword = symbol.to_string();
    if !keyword
        .chars()
        .all(|character| character.is_ascii_alphabetic())
    {
        return None;
    }
    let kind = match error.error_message() {
        "expected either a variable name or `function`" => "variable",
        "expected function name"
        | "expected a function name"
        | "expected name after `.`"
        | "expected name after `:`" => "function",
        "expected a parameter name or `)`" => "parameter",
        _ => return None,
    };
    Some(format!(
        "reserved keyword `{keyword}` cannot be used as a {kind} name"
    ))
}

fn diagnostic_for_node(path: &Path, node: &impl Node, message: impl Into<String>) -> Diagnostic {
    let position = node
        .range()
        .map(|(start, _)| SourcePosition::from_full_moon(start))
        .unwrap_or(SourcePosition { line: 1, column: 1 });

    Diagnostic::error(path, position.line, position.column, message)
        .with_code(DiagnosticCode::SYNTAX_COMPOUND_ASSIGNMENT)
}

#[cfg(test)]
mod tests;
