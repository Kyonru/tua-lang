use std::collections::BTreeMap;

use full_moon::ast::luau::TypeInfo;
use full_moon::ast::span::ContainedSpan;
use full_moon::node::Node;
use full_moon::tokenizer::TokenReference;
use full_moon::visitors::VisitorMut;

use crate::emit::lowering;
use crate::parser::{NativeArrayTypeSyntax, ParserLineProvenance, SourcePosition, SourceSpan};
use crate::runtime_type::IS_CHECK_HELPER;

pub(super) fn normalize_tua_source_for_luau_parser(
    source: &str,
) -> (
    String,
    Vec<ParserLineProvenance>,
    Vec<NativeArrayTypeSyntax>,
    Option<String>,
) {
    let (class_source, provenance) = lowering::lower_classes_for_parser(source);
    let parser_source = normalize_parser_syntax(&class_source);
    let (parser_source, native_array_types) = normalize_native_array_types(&parser_source);
    debug_assert_eq!(
        class_source.split_inclusive('\n').count(),
        parser_source.split_inclusive('\n').count(),
        "parser syntax normalization must preserve class-lowered line count"
    );

    let syntax_source = (class_source != source).then_some(class_source);
    (parser_source, provenance, native_array_types, syntax_source)
}

/// Validate a protocol return annotation without lowering declarations (which
/// would recursively parse protocols and could erase an unsupported body).
pub(crate) fn valid_protocol_return_type(annotation: &str) -> bool {
    let source = format!("local function __protocol_return(): {annotation}\nend");
    // Optional record keys are Tua syntax. For validation their required form
    // has the same grammar; erase only the marker, never statements or bodies.
    let mut chars = source.chars().collect::<Vec<_>>();
    let protected = protected_syntax_characters(&chars);
    for index in 0..chars.len() {
        if !protected[index] && is_optional_field_marker(&chars, index) {
            chars[index] = ' ';
        }
    }
    let source = chars.into_iter().collect::<String>();
    let (source, _) = normalize_native_array_types(&source);
    let Ok(ast) =
        full_moon::parse_fallible(&source, full_moon::ast::LuaVersion::luau()).into_result()
    else {
        return false;
    };
    let mut statements = ast.nodes().stmts();
    let Some(full_moon::ast::Stmt::LocalFunction(function)) = statements.next() else {
        return false;
    };
    statements.next().is_none()
        && ast.nodes().last_stmt().is_none()
        && function.body().block().stmts().next().is_none()
        && function.body().block().last_stmt().is_none()
}

/// Return whether source contains syntax that requires Tua's Luau-backed
/// parser. This deliberately prefers false positives: ordinary code can always
/// use the Tua parser, while plain generated data should reach Lua 5.1 without
/// first attempting and failing another grammar.
pub(super) fn requires_tua_grammar(source: &str) -> bool {
    let chars = source.chars().collect::<Vec<_>>();
    let protected = protected_syntax_characters(&chars);

    for index in 0..chars.len() {
        if protected[index] {
            continue;
        }

        let character = chars[index];
        if matches!(character, ':' | '?' | '`' | '@' | '&' | '|') {
            return true;
        }

        if matches!(character, '+' | '-' | '*' | '/' | '%' | '^')
            && chars.get(index + 1) == Some(&'=')
        {
            return true;
        }

        if (character == '/' && chars.get(index + 1) == Some(&'/'))
            || (character == '[' && chars.get(index + 1) == Some(&']'))
            || (character == '<' && chars.get(index + 1) == Some(&'<'))
            || (character == '>' && chars.get(index + 1) == Some(&'>'))
            || (character == '.'
                && chars.get(index + 1) == Some(&'.')
                && chars.get(index + 2) == Some(&'='))
            || (character == '-' && chars.get(index + 1) == Some(&'>'))
            || (character == '0' && matches!(chars.get(index + 1), Some('b' | 'B')))
        {
            return true;
        }

        if starts_keyword(&chars, index, "protocol") && starts_protocol_declaration(&chars, index) {
            return true;
        }

        // Functions can carry typed parameters, return annotations, and Tua
        // default arguments. Keeping all function-bearing modules on the Tua
        // grammar makes this classifier simple and correctness-first; large
        // generated data modules normally contain no executable declarations.
        if [
            "class", "const", "continue", "enum", "export", "final", "function", "if", "is",
            "open", "type",
        ]
        .iter()
        .any(|keyword| starts_keyword(&chars, index, keyword))
        {
            return true;
        }
    }

    false
}

fn starts_protocol_declaration(chars: &[char], index: usize) -> bool {
    let line_start = chars[..index]
        .iter()
        .rposition(|character| *character == '\n')
        .map_or(0, |newline| newline + 1);
    let prefix = chars[line_start..index].iter().collect::<String>();
    if !matches!(prefix.trim(), "" | "export") {
        return false;
    }

    let mut cursor = index + "protocol".chars().count();
    while chars
        .get(cursor)
        .is_some_and(|character| character.is_whitespace())
    {
        cursor += 1;
    }
    cursor = match consume_identifier_chars(chars, cursor) {
        Some(cursor) => cursor,
        None => return false,
    };
    while chars
        .get(cursor)
        .is_some_and(|character| character.is_whitespace())
    {
        cursor += 1;
    }
    chars.get(cursor) == Some(&'{')
}

pub(crate) fn is_generated_lua_module(source: &str) -> bool {
    source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .lines()
        .take(8)
        .map(str::trim)
        .any(|line| line == "--!tua generated")
}

pub(super) fn contains_unprotected_backtick(source: &str) -> bool {
    let chars = source.chars().collect::<Vec<_>>();
    let protected = protected_syntax_characters(&chars);

    chars
        .iter()
        .enumerate()
        .any(|(index, character)| *character == '`' && !protected[index])
}

pub(super) fn apply_native_array_types(
    ast: full_moon::ast::Ast,
    syntax: &[NativeArrayTypeSyntax],
) -> full_moon::ast::Ast {
    // The parser sees spaces where Tua wrote `[]`, so the item tokens retain
    // their original positions. Restore the semantic array nodes only after
    // dialect validation has distinguished native syntax from Luau `{ T }`.
    let mut lowerer = NativeArrayTypeLowerer {
        depths_by_item_end: syntax
            .iter()
            .map(|syntax| (position_key(syntax.item_end), syntax.depth))
            .collect(),
    };

    lowerer.visit_ast(ast)
}

struct NativeArrayTypeLowerer {
    depths_by_item_end: BTreeMap<(usize, usize), usize>,
}

impl VisitorMut for NativeArrayTypeLowerer {
    fn visit_type_info_end(&mut self, type_info: TypeInfo) -> TypeInfo {
        let Some(item_end) = native_array_item_end(&type_info) else {
            return type_info;
        };
        let Some(depth) = self.depths_by_item_end.remove(&position_key(item_end)) else {
            return type_info;
        };
        let type_text = type_info.to_string();
        let normalized_trailing =
            &type_text[type_text.trim_end_matches(char::is_whitespace).len()..];
        let erased_suffix = " ".repeat(depth * 2);
        let source_trailing = normalized_trailing
            .strip_prefix(&erased_suffix)
            .unwrap_or(normalized_trailing)
            .to_owned();

        (0..depth).fold(type_info, |item, _| TypeInfo::Array {
            braces: ContainedSpan::new(
                TokenReference::symbol("{").expect("array wrapper uses a valid opening brace"),
                TokenReference::symbol(&format!("}}{source_trailing}"))
                    .expect("array wrapper uses a valid closing brace"),
            ),
            access: None,
            type_info: Box::new(item),
        })
    }
}

pub(super) fn native_array_item_end(type_info: &TypeInfo) -> Option<SourcePosition> {
    let end = match type_info {
        TypeInfo::Table { braces, .. } => braces.tokens().1.end_position()?,
        TypeInfo::Tuple { parentheses, .. } => parentheses.tokens().1.end_position()?,
        _ => type_info.range()?.1,
    };

    Some(SourcePosition::from_full_moon(end))
}

fn normalize_native_array_types(source: &str) -> (String, Vec<NativeArrayTypeSyntax>) {
    // Full Moon has no postfix array grammar. Blanking the suffix keeps every
    // preceding token source-accurate; recorded suffixes are matched to parsed
    // type endings before the AST is wrapped by `apply_native_array_types`.
    let mut chars = source.chars().collect::<Vec<_>>();
    let protected = protected_syntax_characters(&chars);
    let mut syntax = Vec::new();
    let mut index = 0usize;

    while index + 1 < chars.len() {
        if protected[index]
            || chars[index] != '['
            || chars[index + 1] != ']'
            || protected[index + 1]
        {
            index += 1;
            continue;
        }

        let suffix_start = index;
        let mut depth = 0usize;
        while index + 1 < chars.len()
            && chars[index] == '['
            && chars[index + 1] == ']'
            && !protected[index]
            && !protected[index + 1]
        {
            chars[index] = ' ';
            chars[index + 1] = ' ';
            depth += 1;
            index += 2;
        }

        syntax.push(NativeArrayTypeSyntax {
            item_end: source_position_for_char_offset(&chars, suffix_start),
            suffix_span: SourceSpan {
                start: source_position_for_char_offset(&chars, suffix_start),
                end: source_position_for_char_offset(&chars, index),
            },
            depth,
        });
    }

    (chars.into_iter().collect(), syntax)
}

pub(super) fn protected_syntax_characters(chars: &[char]) -> Vec<bool> {
    let mut protected = vec![false; chars.len()];
    let mut index = 0usize;

    while index < chars.len() {
        if chars[index] == '-' && chars.get(index + 1) == Some(&'-') {
            let end = long_bracket_end(chars, index + 2).unwrap_or_else(|| {
                chars[index..]
                    .iter()
                    .position(|character| *character == '\n')
                    .map_or(chars.len(), |offset| index + offset)
            });
            protected[index..end].fill(true);
            index = end;
            continue;
        }

        if let Some(end) = long_bracket_end(chars, index) {
            protected[index..end].fill(true);
            index = end;
            continue;
        }

        if chars[index] == '"' || chars[index] == '\'' {
            let quote = chars[index];
            let start = index;
            index += 1;

            while index < chars.len() {
                if chars[index] == '\\' {
                    index = (index + 2).min(chars.len());
                    continue;
                }

                let character = chars[index];
                index += 1;
                if character == quote {
                    break;
                }
            }

            protected[start..index].fill(true);
            continue;
        }

        index += 1;
    }

    protected
}

pub(super) fn comment_end(chars: &[char], index: usize) -> Option<usize> {
    if chars.get(index) != Some(&'-') || chars.get(index + 1) != Some(&'-') {
        return None;
    }

    long_bracket_end(chars, index + 2).or_else(|| {
        chars[index..]
            .iter()
            .position(|character| *character == '\n')
            .map_or(chars.len(), |offset| index + offset)
            .into()
    })
}

pub(super) fn generic_header_end(source: &str, start_byte: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = start_byte;

    while index < bytes.len() {
        if bytes[index] == b'-' && bytes.get(index + 1) == Some(&b'-') {
            let after_comment = index + 2;
            if let Some((body_start, equals)) = long_bracket_open(bytes, after_comment) {
                index = long_bracket_close(bytes, body_start, equals)?;
            } else {
                index = bytes[after_comment..]
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(bytes.len(), |offset| after_comment + offset);
            }
            continue;
        }

        if let Some((body_start, equals)) = long_bracket_open(bytes, index) {
            index = long_bracket_close(bytes, body_start, equals)?;
            continue;
        }

        if matches!(bytes[index], b'\'' | b'"') {
            let quote = bytes[index];
            index += 1;
            while index < bytes.len() {
                if bytes[index] == b'\\' {
                    index = (index + 2).min(bytes.len());
                } else if bytes[index] == quote {
                    index += 1;
                    break;
                } else {
                    index += 1;
                }
            }
            continue;
        }

        if bytes[index] == b'>' {
            return Some(index + 1);
        }
        index += 1;
    }

    None
}

fn long_bracket_open(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut open_end = start + 1;
    while bytes.get(open_end) == Some(&b'=') {
        open_end += 1;
    }
    (bytes.get(open_end) == Some(&b'[')).then_some((open_end + 1, open_end - start - 1))
}

fn long_bracket_close(bytes: &[u8], mut index: usize, equals: usize) -> Option<usize> {
    while index < bytes.len() {
        if bytes[index] != b']' {
            index += 1;
            continue;
        }
        let mut cursor = index + 1;
        for _ in 0..equals {
            if bytes.get(cursor) != Some(&b'=') {
                break;
            }
            cursor += 1;
        }
        if cursor == index + equals + 1 && bytes.get(cursor) == Some(&b']') {
            return Some(cursor + 1);
        }
        index += 1;
    }
    None
}

fn long_bracket_end(chars: &[char], index: usize) -> Option<usize> {
    if chars.get(index) != Some(&'[') {
        return None;
    }

    let mut open_end = index + 1;
    while chars.get(open_end) == Some(&'=') {
        open_end += 1;
    }
    if chars.get(open_end) != Some(&'[') {
        return None;
    }

    let equals = open_end - index - 1;
    let mut cursor = open_end + 1;

    while cursor < chars.len() {
        if chars[cursor] != ']' {
            cursor += 1;
            continue;
        }

        let mut close_end = cursor + 1;
        for _ in 0..equals {
            if chars.get(close_end) != Some(&'=') {
                break;
            }
            close_end += 1;
        }

        if close_end == cursor + equals + 1 && chars.get(close_end) == Some(&']') {
            return Some(close_end + 1);
        }

        cursor += 1;
    }

    Some(chars.len())
}

fn source_position_for_char_offset(chars: &[char], offset: usize) -> SourcePosition {
    let mut position = SourcePosition { line: 1, column: 1 };

    for character in chars.iter().take(offset) {
        if *character == '\n' {
            position.line += 1;
            position.column = 1;
        } else {
            position.column += 1;
        }
    }

    position
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

fn normalize_parser_syntax(source: &str) -> String {
    let chars = erase_function_generic_protocol_bounds(source);
    let (type_imports, _) = super::scan_type_imports(std::path::Path::new(""), source);
    let erased_type_lines = type_imports
        .iter()
        .flat_map(|import| import.span.start.line..=import.span.end.line)
        .collect::<std::collections::BTreeSet<_>>();
    let mut current_line = 1;
    let erased_type_chars = chars
        .iter()
        .map(|character| {
            let erased = erased_type_lines.contains(&current_line);
            if *character == '\n' {
                current_line += 1;
            }
            erased
        })
        .collect::<Vec<_>>();
    let mut normalized = String::with_capacity(source.len());
    let mut index = 0;

    while index < chars.len() {
        if erased_type_chars[index] {
            if chars[index] == '\n' {
                normalized.push('\n');
            } else {
                normalized.push(' ');
            }
            index += 1;
            continue;
        }

        if starts_line_comment(&chars, index) {
            index = push_until_line_end(&chars, index, &mut normalized);
            continue;
        }

        if chars[index] == '"' || chars[index] == '\'' {
            index = push_short_string(&chars, index, &mut normalized);
            continue;
        }

        if long_bracket_end(&chars, index).is_some() {
            index = push_long_bracket(&chars, index, &mut normalized);
            continue;
        }

        if starts_enum_declaration(&chars, index) {
            index = push_erased_enum_block(&chars, index, &mut normalized);
            continue;
        }

        if starts_keyword(&chars, index, "if") {
            index =
                push_condition_header_with_is_checks(&chars, index, "if", "then", &mut normalized);
            continue;
        }

        if starts_keyword(&chars, index, "elseif") {
            index = push_condition_header_with_is_checks(
                &chars,
                index,
                "elseif",
                "then",
                &mut normalized,
            );
            continue;
        }

        if starts_keyword(&chars, index, "while") {
            index =
                push_condition_header_with_is_checks(&chars, index, "while", "do", &mut normalized);
            continue;
        }

        if starts_function_keyword(&chars, index) {
            index =
                push_function_header_with_erased_parameter_defaults(&chars, index, &mut normalized);
            continue;
        }

        if is_optional_field_marker(&chars, index) {
            normalized.push(':');
            index += 2;
            index = push_type_with_trailing_optional(&chars, index, &mut normalized);
            continue;
        }

        normalized.push(chars[index]);
        index += 1;
    }

    normalized
}

/// Luau's parser accepts generic binders but not Tua's nominal protocol bound
/// syntax. Erase just `: Protocol` from function generic lists before parsing;
/// the source-positioned binder model recovers it from the unmodified syntax.
fn erase_function_generic_protocol_bounds(source: &str) -> Vec<char> {
    let mut chars = source.chars().collect::<Vec<_>>();
    let protected = protected_syntax_characters(&chars);
    let mut index = 0;

    while index < chars.len() {
        if chars[index] != '<'
            || protected[index]
            || !function_generic_open(&chars, &protected, index)
        {
            index += 1;
            continue;
        }

        let Some(close) = (index + 1..chars.len())
            .find(|candidate| chars[*candidate] == '>' && !protected[*candidate])
        else {
            index += 1;
            continue;
        };

        let mut cursor = index + 1;
        while cursor < close {
            if chars[cursor] != ':' || protected[cursor] {
                cursor += 1;
                continue;
            }
            chars[cursor] = ' ';
            cursor += 1;
            while cursor < close && (chars[cursor] != ',' || protected[cursor]) {
                if !protected[cursor] && chars[cursor] != '\n' && chars[cursor] != '\r' {
                    chars[cursor] = ' ';
                }
                cursor += 1;
            }
        }
        index = close + 1;
    }

    chars
}

fn function_generic_open(chars: &[char], protected: &[bool], open: usize) -> bool {
    // A generic list follows the function keyword or its declaration name,
    // never parameters, a return annotation, or an expression in its body.
    // Scan tokens rather than a line: headers may contain comments/newlines,
    // and one-line function bodies can contain ordinary comparisons.
    let mut cursor = open;
    let mut expect_name = true;
    let mut saw_name = false;
    while cursor > 0 {
        while cursor > 0 && (chars[cursor - 1].is_whitespace() || protected[cursor - 1]) {
            cursor -= 1;
        }
        if cursor == 0 {
            return false;
        }
        if !expect_name && matches!(chars[cursor - 1], '.' | ':') {
            cursor -= 1;
            expect_name = true;
            continue;
        }
        // Only the keyword may precede the declaration's first name.
        let end = cursor;
        while cursor > 0 && (chars[cursor - 1].is_ascii_alphanumeric() || chars[cursor - 1] == '_')
        {
            cursor -= 1;
        }
        if cursor == end || chars[cursor].is_ascii_digit() {
            return false;
        }
        let token = chars[cursor..end].iter().collect::<String>();
        if token == "function" {
            return !saw_name || !expect_name;
        }
        if !expect_name {
            return false;
        }
        saw_name = true;
        expect_name = false;
    }
    false
}

fn is_optional_field_marker(chars: &[char], index: usize) -> bool {
    chars[index] == '?'
        && chars.get(index + 1) == Some(&':')
        && index > 0
        && is_identifier_char(chars[index - 1])
}

fn is_identifier_char(character: char) -> bool {
    character == '_' || character.is_ascii_alphanumeric()
}

fn starts_function_keyword(chars: &[char], index: usize) -> bool {
    if !starts_keyword(chars, index, "function") {
        return false;
    }

    !index
        .checked_sub(1)
        .and_then(|previous| chars.get(previous))
        .is_some_and(|character| {
            is_identifier_char(*character) || *character == '.' || *character == ':'
        })
}

fn starts_enum_declaration(chars: &[char], index: usize) -> bool {
    if !starts_keyword(chars, index, "enum") {
        return false;
    }

    let line_start = chars[..index]
        .iter()
        .rposition(|character| *character == '\n')
        .map(|position| position + 1)
        .unwrap_or(0);

    chars[line_start..index]
        .iter()
        .all(|character| character.is_whitespace())
}

fn starts_keyword(chars: &[char], index: usize, keyword: &str) -> bool {
    if index
        .checked_sub(1)
        .and_then(|previous| chars.get(previous))
        .is_some_and(|character| is_identifier_char(*character))
    {
        return false;
    }

    for (offset, expected) in keyword.chars().enumerate() {
        if chars.get(index + offset) != Some(&expected) {
            return false;
        }
    }

    !chars
        .get(index + keyword.chars().count())
        .is_some_and(|character| is_identifier_char(*character))
}

fn push_condition_header_with_is_checks(
    chars: &[char],
    mut index: usize,
    keyword: &str,
    terminator: &str,
    output: &mut String,
) -> usize {
    for character in keyword.chars() {
        output.push(character);
        index += 1;
    }

    let mut depth = 0usize;

    while index < chars.len() {
        if starts_line_comment(chars, index) {
            return push_until_line_end(chars, index, output);
        }

        if chars[index] == '"' || chars[index] == '\'' {
            index = push_short_string(chars, index, output);
            continue;
        }

        if long_bracket_end(chars, index).is_some() {
            index = push_long_bracket(chars, index, output);
            continue;
        }

        if depth == 0 && starts_keyword(chars, index, terminator) {
            for character in terminator.chars() {
                output.push(character);
                index += 1;
            }

            return index;
        }

        if let Some((replacement, end)) = runtime_is_check_replacement(chars, index, terminator) {
            output.push_str(&replacement);
            index = end;
            continue;
        }

        let character = chars[index];

        match character {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }

        output.push(character);
        index += 1;
    }

    index
}

fn runtime_is_check_replacement(
    chars: &[char],
    index: usize,
    terminator: &str,
) -> Option<(String, usize)> {
    if !can_start_runtime_is_lhs(chars, index) {
        return None;
    }

    let lhs_end = consume_identifier_chars(chars, index)?;
    let is_start = skip_inline_whitespace(chars, lhs_end);

    if is_start == lhs_end || !starts_keyword(chars, is_start, "is") {
        return None;
    }

    let target_start = skip_inline_whitespace(chars, is_start + "is".len());

    if target_start == is_start + "is".len() {
        return None;
    }

    let target_end = consume_runtime_is_target(chars, target_start, terminator)?;
    let target_text = chars[target_start..target_end]
        .iter()
        .collect::<String>()
        .trim()
        .to_owned();

    if target_text.is_empty() {
        return None;
    }

    let lhs = chars[index..lhs_end].iter().collect::<String>();
    let replacement = format!(
        "{IS_CHECK_HELPER}({lhs}, \"{}\")",
        lua_short_string_inner(&target_text)
    );

    Some((replacement, target_end))
}

fn can_start_runtime_is_lhs(chars: &[char], index: usize) -> bool {
    if !chars
        .get(index)
        .is_some_and(|character| is_identifier_start(*character))
    {
        return false;
    }

    !index
        .checked_sub(1)
        .and_then(|previous| chars.get(previous))
        .is_some_and(|character| {
            is_identifier_char(*character) || *character == '.' || *character == ':'
        })
}

fn consume_identifier_chars(chars: &[char], mut index: usize) -> Option<usize> {
    if !chars
        .get(index)
        .is_some_and(|character| is_identifier_start(*character))
    {
        return None;
    }

    index += 1;

    while chars
        .get(index)
        .is_some_and(|character| is_identifier_char(*character))
    {
        index += 1;
    }

    Some(index)
}

fn skip_inline_whitespace(chars: &[char], mut index: usize) -> usize {
    while chars
        .get(index)
        .is_some_and(|character| *character == ' ' || *character == '\t')
    {
        index += 1;
    }

    index
}

fn consume_runtime_is_target(chars: &[char], mut index: usize, terminator: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut end = index;

    while index < chars.len() {
        if depth == 0
            && (starts_keyword(chars, index, terminator)
                || starts_keyword(chars, index, "and")
                || starts_keyword(chars, index, "or"))
        {
            break;
        }

        let character = chars[index];

        if depth == 0 && (character == ')' || character == ',') {
            break;
        }

        if character == '\n' {
            break;
        }

        match character {
            '(' | '{' | '[' | '<' => depth += 1,
            ')' | '}' | ']' | '>' => depth = depth.saturating_sub(1),
            _ => {}
        }

        if !character.is_whitespace() {
            end = index + 1;
        }

        index += 1;
    }

    (end > 0).then_some(end)
}

fn is_identifier_start(character: char) -> bool {
    character == '_' || character.is_ascii_alphabetic()
}

fn lua_short_string_inner(input: &str) -> String {
    let mut output = String::new();

    for character in input.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            _ => output.push(character),
        }
    }

    output
}

fn push_function_header_with_erased_parameter_defaults(
    chars: &[char],
    mut index: usize,
    output: &mut String,
) -> usize {
    for character in "function".chars() {
        output.push(character);
        index += 1;
    }

    while index < chars.len() {
        if starts_line_comment(chars, index) {
            return push_until_line_end(chars, index, output);
        }

        if chars[index] == '"' || chars[index] == '\'' {
            index = push_short_string(chars, index, output);
            continue;
        }

        if long_bracket_end(chars, index).is_some() {
            index = push_long_bracket(chars, index, output);
            continue;
        }

        let character = chars[index];
        output.push(character);
        index += 1;

        if character == '(' {
            return push_parameter_list_with_erased_defaults(chars, index, output);
        }

        if character == '\n' {
            return index;
        }
    }

    index
}

/// While a parameter default is being erased, every character becomes a space
/// except newlines. A default can run to the end of the file when the
/// parameter list is still unclosed while typing, and keeping its newlines
/// preserves the line count that source mappings rely on.
fn erased_unless_newline(erasing: bool, character: char) -> char {
    if erasing && character != '\n' {
        ' '
    } else {
        character
    }
}

fn push_parameter_list_with_erased_defaults(
    chars: &[char],
    mut index: usize,
    output: &mut String,
) -> usize {
    let mut depth = 0usize;
    let mut erasing_default = false;
    let mut string_quote = None;
    let mut escaped = false;

    while index < chars.len() {
        let character = chars[index];

        if let Some(quote) = string_quote {
            output.push(erased_unless_newline(erasing_default, character));
            index += 1;

            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == quote {
                string_quote = None;
            }

            continue;
        }

        if character == '"' || character == '\'' {
            string_quote = Some(character);
            output.push(erased_unless_newline(erasing_default, character));
            index += 1;
            continue;
        }

        if let Some(end) = long_bracket_end(chars, index) {
            output.extend(
                chars[index..end]
                    .iter()
                    .map(|character| erased_unless_newline(erasing_default, *character)),
            );
            index = end;
            continue;
        }

        if !erasing_default && is_optional_field_marker(chars, index) {
            output.push(':');
            index += 2;
            index = push_parameter_type_with_trailing_optional(chars, index, output);
            continue;
        }

        match character {
            '(' | '{' | '[' => {
                depth += 1;
                output.push(erased_unless_newline(erasing_default, character));
                index += 1;
            }
            ')' if depth == 0 => {
                output.push(')');
                return index + 1;
            }
            ')' | '}' | ']' => {
                depth = depth.saturating_sub(1);
                output.push(erased_unless_newline(erasing_default, character));
                index += 1;
            }
            ',' if depth == 0 => {
                erasing_default = false;
                output.push(',');
                index += 1;
            }
            '=' if depth == 0 => {
                erasing_default = true;
                output.push(' ');
                index += 1;
            }
            _ => {
                output.push(erased_unless_newline(erasing_default, character));
                index += 1;
            }
        }
    }

    index
}

fn push_parameter_type_with_trailing_optional(
    chars: &[char],
    mut index: usize,
    output: &mut String,
) -> usize {
    let mut depth = 0usize;

    while index < chars.len() {
        if starts_line_comment(chars, index) {
            insert_optional_before_trailing_whitespace(output);
            return index;
        }

        if chars[index] == '"' || chars[index] == '\'' {
            index = push_short_string(chars, index, output);
            continue;
        }

        if long_bracket_end(chars, index).is_some() {
            index = push_long_bracket(chars, index, output);
            continue;
        }

        let character = chars[index];

        match character {
            '{' | '(' | '[' => {
                depth += 1;
                output.push(character);
                index += 1;
            }
            ',' | ')' | '=' if depth == 0 => {
                insert_optional_before_trailing_whitespace(output);
                return index;
            }
            '}' | ')' | ']' => {
                depth = depth.saturating_sub(1);
                output.push(character);
                index += 1;
            }
            _ => {
                output.push(character);
                index += 1;
            }
        }
    }

    insert_optional_before_trailing_whitespace(output);
    index
}

fn push_erased_enum_block(chars: &[char], mut index: usize, output: &mut String) -> usize {
    while index < chars.len() {
        let line_start = index;

        while index < chars.len() && chars[index] != '\n' {
            index += 1;
        }

        let line = chars[line_start..index].iter().collect::<String>();
        let closes_enum = line.trim() == "end";

        for _ in line_start..index {
            output.push(' ');
        }

        if index < chars.len() && chars[index] == '\n' {
            output.push('\n');
            index += 1;
        }

        if closes_enum {
            break;
        }
    }

    index
}

fn starts_line_comment(chars: &[char], index: usize) -> bool {
    chars[index] == '-' && chars.get(index + 1) == Some(&'-')
}

fn push_until_line_end(chars: &[char], mut index: usize, output: &mut String) -> usize {
    if starts_line_comment(chars, index) {
        if let Some(end) = long_bracket_end(chars, index + 2) {
            output.extend(chars[index..end].iter());
            return end;
        }
    }
    while index < chars.len() {
        let character = chars[index];
        output.push(character);
        index += 1;

        if character == '\n' {
            break;
        }
    }

    index
}

fn push_short_string(chars: &[char], mut index: usize, output: &mut String) -> usize {
    let quote = chars[index];
    output.push(quote);
    index += 1;

    while index < chars.len() {
        let character = chars[index];
        output.push(character);
        index += 1;

        if character == '\\' && index < chars.len() {
            output.push(chars[index]);
            index += 1;
            continue;
        }

        if character == quote {
            break;
        }
    }

    index
}

fn push_long_bracket(chars: &[char], index: usize, output: &mut String) -> usize {
    let end = long_bracket_end(chars, index).unwrap_or(chars.len());
    output.extend(chars[index..end].iter());
    end
}

fn push_type_with_trailing_optional(
    chars: &[char],
    mut index: usize,
    output: &mut String,
) -> usize {
    let mut depth = 0usize;

    while index < chars.len() {
        if starts_line_comment(chars, index) {
            index = push_until_line_end(chars, index, output);
            continue;
        }

        if chars[index] == '"' || chars[index] == '\'' {
            index = push_short_string(chars, index, output);
            continue;
        }

        if long_bracket_end(chars, index).is_some() {
            index = push_long_bracket(chars, index, output);
            continue;
        }

        let character = chars[index];

        match character {
            '{' | '(' | '[' => {
                depth += 1;
                output.push(character);
                index += 1;
            }
            '}' if depth == 0 => {
                insert_optional_before_trailing_whitespace(output);
                output.push(character);
                return index + 1;
            }
            ',' if depth == 0 => {
                insert_optional_before_trailing_whitespace(output);
                output.push(character);
                return index + 1;
            }
            '}' | ')' | ']' => {
                depth = depth.saturating_sub(1);
                output.push(character);
                index += 1;
            }
            _ => {
                output.push(character);
                index += 1;
            }
        }
    }

    insert_optional_before_trailing_whitespace(output);
    index
}

fn insert_optional_before_trailing_whitespace(output: &mut String) {
    let insert_at = output.trim_end_matches(char::is_whitespace).len();
    output.insert(insert_at, '?');
}
