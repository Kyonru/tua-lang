//! Bound stock Lua parser work before constructing its syntax tree.
use std::path::Path;

use full_moon::ast::LuaVersion;
use full_moon::tokenizer::{Lexer, LexerResult, TokenType};

use crate::{Diagnostic, DiagnosticCode};

const MAX_NESTING: usize = 64;
const MAX_OPERATORS: usize = 128;

pub(super) fn validate(path: &Path, source: &str) -> Result<(), Vec<Diagnostic>> {
    if source.len() > crate::input_limits::MAX_SOURCE_BYTES {
        return Err(vec![Diagnostic::error(
            path,
            1,
            1,
            "source exceeds 8 MiB input limit",
        )
        .with_code(DiagnosticCode::SYNTAX_PARSE)]);
    }
    // Recognize a backtick token before the stock parser sends it to the
    // quoted-string reader. The LuaJIT grammar rejects interpolation.
    let tokens = match Lexer::new(source, LuaVersion::luau().with_luajit()).collect() {
        LexerResult::Ok(tokens) | LexerResult::Recovered(tokens, _) => tokens,
        LexerResult::Fatal(errors) => {
            if let Some(error) = errors
                .into_iter()
                .find(|error| source.as_bytes().get(error.range().0.bytes()) == Some(&b'`'))
            {
                return Err(vec![interpolation_diagnostic(path, error.range().0)]);
            }
            // The stock parser reports ordinary lexical errors.
            return Ok(());
        }
    };
    let mut nesting = 0usize;
    let mut operators = 0usize;
    let mut previous_line = 0;
    let mut previous_operator = false;
    for token in tokens {
        if matches!(token.token_type(), TokenType::InterpolatedString { .. }) {
            return Err(vec![interpolation_diagnostic(path, token.start_position())]);
        }
        if !matches!(
            token.token_type(),
            TokenType::Symbol { .. }
                | TokenType::Identifier { .. }
                | TokenType::Number { .. }
                | TokenType::StringLiteral { .. }
        ) {
            continue;
        }
        let text = token.to_string();
        let operator = matches!(
            text.as_str(),
            "+" | "-"
                | "*"
                | "/"
                | "%"
                | "^"
                | ".."
                | "and"
                | "or"
                | "not"
                | "#"
                | "."
                | ":"
                | "|"
                | "&"
                | "->"
                | "=="
                | "~="
                | "<"
                | ">"
                | "<="
                | ">="
        );
        let position = token.start_position();
        if position.line() != previous_line && !operator && !previous_operator {
            operators = 0;
        }
        match text.as_str() {
            "(" | "[" | "{" | "function" | "if" | "do" | "repeat" => nesting += 1,
            ")" | "]" | "}" | "end" | "until" => nesting = nesting.saturating_sub(1),
            _ => {}
        }
        if matches!(
            text.as_str(),
            "," | ";" | "=" | "local" | "return" | "then" | "do" | "end"
        ) {
            operators = 0;
        } else if operator {
            operators += 1;
        }
        if nesting > MAX_NESTING || operators > MAX_OPERATORS {
            return Err(vec![complexity_diagnostic(
                path,
                position.line(),
                position.character(),
            )]);
        }
        previous_line = position.line();
        previous_operator = operator;
    }
    Ok(())
}

fn interpolation_diagnostic(path: &Path, position: full_moon::tokenizer::Position) -> Diagnostic {
    Diagnostic::error(
        path,
        position.line(),
        position.character(),
        "backtick interpolation requires Luau source",
    )
    .with_code(DiagnosticCode::SYNTAX_PARSE)
}

fn complexity_diagnostic(path: &Path, line: usize, column: usize) -> Diagnostic {
    Diagnostic::error(
        path,
        line,
        column,
        "source exceeds analysis complexity limit (64 nested constructs or 128 operators per expression segment); split the expression or function",
    )
    .with_code(DiagnosticCode::SYNTAX_PARSE)
}
