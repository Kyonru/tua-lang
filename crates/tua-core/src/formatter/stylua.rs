//! Authored-source formatting. The isolated parser fork never supplies compiler
//! semantics: the matching compiler parser validates both sides of every edit.
use super::{FormatOptions, IndentStyle, LineEnding, QuoteStyle};
use crate::{Diagnostic, DiagnosticCode, ParsedLanguage, ParsedSource};
use std::path::Path;
use stylua_lib::{CallParenType, Config, IndentType, OutputVerification};

pub(super) fn format(
    parsed: &ParsedSource,
    options: &FormatOptions,
    range: Option<stylua_lib::Range>,
) -> Result<String, Vec<Diagnostic>> {
    let output = format_layout(
        &parsed.path,
        &parsed.source,
        options,
        syntax(parsed.raw.language),
        range,
    )?;
    super::parse_source(&parsed.path, &output, parsed.raw.language).map_err(|_| {
        vec![Diagnostic::error(
            &parsed.path,
            1,
            1,
            "formatter output failed source syntax validation; source was left unchanged",
        )
        .with_code(DiagnosticCode::SYNTAX_PARSE)]
    })?;
    if !preserves_payloads(
        &parsed.source,
        &output,
        payload_version(parsed.raw.language),
    ) {
        return Err(vec![Diagnostic::error(
            &parsed.path,
            1,
            1,
            "formatter changed a string value or comment; source was left unchanged",
        )
        .with_code(DiagnosticCode::SYNTAX_PARSE)]);
    }
    Ok(output)
}

/// One layout profile for both the legacy and the adopted project grammar.
/// The caller owns authoritative input/output syntax validation.
pub(super) fn format_layout(
    path: &Path,
    source: &str,
    options: &FormatOptions,
    syntax: stylua_lib::LuaVersion,
    range: Option<stylua_lib::Range>,
) -> Result<String, Vec<Diagnostic>> {
    let line_endings = match options.line_ending {
        LineEnding::Crlf => stylua_lib::LineEndings::Windows,
        LineEnding::Preserve if source.contains("\r\n") => stylua_lib::LineEndings::Windows,
        _ => stylua_lib::LineEndings::Unix,
    };
    let config = Config {
        syntax,
        indent_type: match options.indent_style {
            IndentStyle::Spaces => IndentType::Spaces,
            IndentStyle::Tabs => IndentType::Tabs,
        },
        indent_width: options.indent_width,
        column_width: options.line_width,
        quote_style: match options.quote_style {
            QuoteStyle::Preserve => stylua_lib::QuoteStyle::Preserve,
            QuoteStyle::AutoDouble => stylua_lib::QuoteStyle::AutoPreferDouble,
            QuoteStyle::Double => stylua_lib::QuoteStyle::ForceDouble,
            QuoteStyle::Single => stylua_lib::QuoteStyle::ForceSingle,
        },
        line_endings,
        call_parentheses: CallParenType::Input,
        ..Config::default()
    };
    // A layout dependency rejecting a syntax recovery case must never
    // terminate an editor or write a partial result. Upstream Luau still
    // owns syntax; this boundary only converts unexpected layout failures
    // into an explicit formatter diagnostic.
    let formatted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        stylua_lib::format_code(source, config, range, OutputVerification::Full)
    }))
    .map_err(|_| {
        vec![
            Diagnostic::error(path, 1, 1, "Formatter could not safely lay out this source")
                .with_code(DiagnosticCode::SYNTAX_PARSE),
        ]
    })?;
    let mut output = formatted.map_err(|error| {
        vec![
            Diagnostic::error(path, 1, 1, format!("cannot safely format source: {error}"))
                .with_code(DiagnosticCode::SYNTAX_PARSE),
        ]
    })?;
    if !options.final_newline {
        output.truncate(output.trim_end_matches(['\r', '\n']).len());
    }
    Ok(output)
}

/// Partial editor edits must preserve the same program and payloads as a full
/// format, even when line wrapping elsewhere happens to keep the line count.
pub(super) fn equivalent_sources(source: &str, edited: &str, language: ParsedLanguage) -> bool {
    preserves_payloads(source, edited, payload_version(language))
        && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            stylua_lib::verify_code(source, edited, syntax(language)).is_ok()
        }))
        .unwrap_or(false)
}

fn syntax(language: ParsedLanguage) -> stylua_lib::LuaVersion {
    match language {
        ParsedLanguage::Lua => stylua_lib::LuaVersion::LuaJIT,
        ParsedLanguage::Tua => stylua_lib::LuaVersion::Tua,
    }
}

fn payload_version(language: ParsedLanguage) -> full_moon::ast::LuaVersion {
    use full_moon::ast::LuaVersion;
    match language {
        ParsedLanguage::Lua => crate::parser::lua_source_version(),
        ParsedLanguage::Tua => LuaVersion::luau(),
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Payload {
    String(Vec<u8>),
    UnhandledString(Vec<u8>),
    Interpolation(Vec<u8>),
    Comment(Vec<u8>),
    Unlexable(Vec<u8>),
}

pub(super) fn preserves_payloads(
    source: &str,
    edited: &str,
    version: full_moon::ast::LuaVersion,
) -> bool {
    preserved_payloads(source, version, false) == preserved_payloads(edited, version, false)
}

#[cfg(feature = "luau-migration-spike")]
pub(super) fn preserves_luau_payloads(source: &str, edited: &str) -> bool {
    let version = full_moon::ast::LuaVersion::luau();
    preserved_payloads(source, version, true) == preserved_payloads(edited, version, true)
}

fn preserved_payloads(
    source: &str,
    version: full_moon::ast::LuaVersion,
    native_luau: bool,
) -> Vec<Payload> {
    use full_moon::tokenizer::{
        Lexer, LexerResult, StringLiteralQuoteType, TokenReference, TokenType,
    };
    let LexerResult::Ok(tokens) = Lexer::new(source, version).collect() else {
        return vec![Payload::Unlexable(source.as_bytes().to_vec())];
    };
    tokens
        .into_iter()
        .filter_map(|token| match token.token_type() {
            TokenType::StringLiteral {
                literal,
                quote_type,
                ..
            } => {
                if native_luau && *quote_type == StringLiteralQuoteType::Brackets {
                    return Some(Payload::String(luau_raw_payload(literal.as_bytes())));
                }
                let reference = TokenReference::new(Vec::new(), token.clone(), Vec::new());
                Some(
                    crate::ast_utils::string_literal_runtime_bytes(&reference)
                        .map(Payload::String)
                        .unwrap_or_else(|| {
                            Payload::UnhandledString(normalize_quote_escapes(literal.as_bytes()))
                        }),
                )
            }
            // Keep the authored chunk bytes and delimiter kind. The formatter
            // may change expression layout, never the interpolated payload.
            TokenType::InterpolatedString { .. } => {
                Some(Payload::Interpolation(token.to_string().into_bytes()))
            }
            TokenType::SingleLineComment { comment }
            | TokenType::MultiLineComment { comment, .. } => Some(Payload::Comment(
                comment
                    .lines()
                    .map(str::trim_end)
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into_bytes(),
            )),
            _ => None,
        })
        .collect()
}

/// The pinned native Luau lexer differs from Lua 5.1/JIT for raw strings:
/// only LF and CRLF line breaks normalize, and a lone CR (including the
/// first byte or LFCR) is literal data. Don't accept a layout edit that
/// changes that byte under the ordinary Lua raw-string comparison.
fn luau_raw_payload(literal: &[u8]) -> Vec<u8> {
    let literal = literal
        .strip_prefix(b"\r\n")
        .or_else(|| literal.strip_prefix(b"\n"))
        .unwrap_or(literal);
    literal
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(index, byte)| {
            (byte != b'\r' || literal.get(index + 1) != Some(&b'\n')).then_some(byte)
        })
        .collect()
}

/// Unknown escapes stay opaque. Ignore only delimiters' quote escapes
/// (both single and double quotes represent the same byte); preserve every
/// other authored byte, including paired backslashes and Unicode escapes.
fn normalize_quote_escapes(literal: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(literal.len());
    let mut input = literal.iter().copied();
    while let Some(byte) = input.next() {
        if byte == b'\\' {
            if let Some(next) = input.next() {
                if !matches!(next, b'\'' | b'"') {
                    result.push(byte);
                }
                result.push(next);
                continue;
            }
        }
        result.push(byte);
    }
    result
}
