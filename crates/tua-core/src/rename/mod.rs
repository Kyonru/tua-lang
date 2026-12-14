use crate::source_text::is_identifier_continue_char;
use crate::SourceSpan;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenameTarget {
    pub path: PathBuf,
    pub span: SourceSpan,
    pub placeholder: String,
    pub kind: RenameKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenameKind {
    SignalEvent,
    TypeAlias,
    TypeParameter,
    Local,
    Function,
    Parameter,
    TableField,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenameEdit {
    pub edits: Vec<TextEdit>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextEdit {
    pub path: PathBuf,
    pub span: SourceSpan,
    pub new_text: String,
}

/// Conservatively refuse an occupied name in an affected file. This includes
/// free/global uses: introducing a local can capture those uses even when no
/// declaration with that name exists. Disjoint-scope reuse can be relaxed later
/// only with a proof that every binding is preserved after applying the edits.
pub(crate) fn rename_name_conflicts(source: &str, name: &str, fields: bool) -> bool {
    use full_moon::ast::LuaVersion;
    use full_moon::tokenizer::{Lexer, LexerResult, TokenType};
    let tokens = match Lexer::new(source, LuaVersion::luau().with_luajit()).collect() {
        LexerResult::Ok(tokens) | LexerResult::Recovered(tokens, _) => tokens,
        LexerResult::Fatal(_) => return true,
    };
    tokens.iter().any(|token| match token.token_type() {
        TokenType::Identifier { identifier } => identifier.as_str() == name,
        // Escaped field keys are ambiguous to the semantic index; fail closed.
        TokenType::StringLiteral { literal, .. } if fields => {
            literal.as_str() == name || literal.contains('\\')
        }
        _ => false,
    })
}

pub fn is_valid_rename_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };

    is_identifier_start_char(first)
        && chars.all(is_identifier_continue_char)
        && !is_reserved_word(name)
}

fn is_identifier_start_char(character: char) -> bool {
    character == '_' || character.is_ascii_alphabetic()
}

fn is_reserved_word(name: &str) -> bool {
    matches!(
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
            | "type"
            | "until"
            | "while"
    )
}
