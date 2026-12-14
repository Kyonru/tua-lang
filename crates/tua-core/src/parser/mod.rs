//! Structural parsing for stock Lua and its LuaCATS comments.

mod doc;
mod limits;
mod model;

use std::path::Path;

use full_moon::ast::LuaVersion;
use full_moon::node::Node;

use crate::{Diagnostic, DiagnosticCode};
pub(crate) use doc::parse_type_text as parse_lua_doc_type_text;
pub(crate) use doc::{is_documentation_comment, retain_stock_lua_doc_comments};
pub use doc::{parse_lua_doc_annotations, parse_lua_doc_annotations_with_options};
pub use model::{
    FunctionTypeParameter, GenericDeclarationId, GenericDeclarationKind, GenericParameter,
    GenericProtocolBound, LuaDocAlias, LuaDocAnnotation, LuaDocAnnotationKind, LuaDocAs,
    LuaDocCast, LuaDocClass, LuaDocDeprecated, LuaDocDiagnostic, LuaDocEnum, LuaDocField,
    LuaDocGeneric, LuaDocGenericParameter, LuaDocMeta, LuaDocModule, LuaDocNoDiscard,
    LuaDocOverload, LuaDocParam, LuaDocParseOptions, LuaDocParseResult, LuaDocReturn,
    LuaDocReturnType, LuaDocTypeAnnotation, LuaDocVararg, LuaDocVersion, ParsedLanguage,
    ParsedSource, RawParsedSource, SourcePosition, SourceSpan, TableFieldType, TuaType,
    TypeAliasId, TypeParameterId,
};

pub fn parse_lua_source(
    path: impl AsRef<Path>,
    source: impl Into<String>,
) -> Result<ParsedSource, Vec<Diagnostic>> {
    let raw = parse_raw_lua_source(path, source)?;
    let docs = doc::collect_stock_lua_doc_annotations(&raw);
    Ok(ParsedSource::with_docs(raw, docs))
}

// LuaJIT supports hexadecimal fractions and exponents, which full_moon gates
// behind its Lua 5.2 syntax flag.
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
    let parsed = std::panic::catch_unwind(|| {
        full_moon::parse_fallible(&source, lua_source_version()).into_result()
    });
    match parsed {
        Ok(Ok(ast)) => {
            let span = ast
                .range()
                .map(|(start, end)| SourceSpan::from_range(start, end));
            Ok(RawParsedSource {
                path,
                source,
                ast,
                span,
            })
        }
        Ok(Err(errors)) => Err(errors
            .into_iter()
            .map(|error| parser_error_to_diagnostic(&path, error))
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

pub(crate) fn is_generated_lua_module(source: &str) -> bool {
    source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .lines()
        .take(8)
        .any(|line| line.trim() == "--!tua generated")
}

fn without_byte_order_mark(source: String) -> String {
    match source.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => source,
    }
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

#[cfg(test)]
mod tests;
