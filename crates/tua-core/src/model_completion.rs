use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

use crate::source_text::{byte_for_column, line_at};
use crate::{AnalysisHost, Diagnostic, DiagnosticSeverity, SourcePosition, SourceSpan};

pub const DEFAULT_MODEL_CONTEXT_BYTES: usize = 12 * 1024;
pub const MAX_MODEL_CONTEXT_BYTES: usize = 32 * 1024;
pub const MAX_MODEL_COMPLETION_BYTES: usize = 8 * 1024;
pub const MAX_MODEL_COMPLETION_LINES: usize = 64;
const LOCAL_MODEL_COMPLETION_BYTES: usize = 1024;
const LOCAL_MODEL_COMPLETION_LINES: usize = 8;
pub const LANGUAGE_CONTRACT: &str = include_str!("../../../llms.txt");
mod adopted;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelCompletionContext {
    pub context_id: String,
    pub analysis_revision: u64,
    pub context_bytes: usize,
    pub source_fingerprint: String,
    pub position: SourcePosition,
    pub prompt: String,
    pub suffix: String,
    pub insertion_span: SourceSpan,
    pub completion_scope: ModelCompletionScope,
    pub max_completion_bytes: usize,
    pub max_completion_lines: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelCompletionScope {
    Local,
    Function,
}

impl ModelCompletionScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Function => "function",
        }
    }

    fn max_bytes(self) -> usize {
        match self {
            Self::Local => LOCAL_MODEL_COMPLETION_BYTES,
            Self::Function => MAX_MODEL_COMPLETION_BYTES,
        }
    }

    fn max_lines(self) -> usize {
        match self {
            Self::Local => LOCAL_MODEL_COMPLETION_LINES,
            Self::Function => MAX_MODEL_COMPLETION_LINES,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelCompletionStatus {
    Accepted,
    Rejected,
}

impl ModelCompletionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelCompletionRejectionReason {
    Stale,
    Empty,
    MarkdownFence,
    ForeignSyntax,
    TooManyLines,
    TooLarge,
    NewError,
}

impl ModelCompletionRejectionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stale => "stale",
            Self::Empty => "empty",
            Self::MarkdownFence => "markdown_fence",
            Self::ForeignSyntax => "foreign_syntax",
            Self::TooManyLines => "too_many_lines",
            Self::TooLarge => "too_large",
            Self::NewError => "new_error",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelCompletionValidation {
    pub status: ModelCompletionStatus,
    pub reason: Option<ModelCompletionRejectionReason>,
    pub normalized_insertion: Option<String>,
    pub insertion_span: SourceSpan,
}

#[derive(Clone, Copy, Debug)]
pub struct ModelCompletionValidationRequest<'a> {
    pub context_id: &'a str,
    pub analysis_revision: u64,
    pub context_bytes: usize,
    pub source_fingerprint: &'a str,
    pub position: SourcePosition,
    pub candidate: &'a str,
}

impl ModelCompletionValidation {
    fn accepted(insertion: String, insertion_span: SourceSpan) -> Self {
        Self {
            status: ModelCompletionStatus::Accepted,
            reason: None,
            normalized_insertion: Some(insertion),
            insertion_span,
        }
    }

    pub(crate) fn rejected(
        reason: ModelCompletionRejectionReason,
        insertion_span: SourceSpan,
    ) -> Self {
        Self {
            status: ModelCompletionStatus::Rejected,
            reason: Some(reason),
            normalized_insertion: None,
            insertion_span,
        }
    }
}

pub fn language_contract() -> &'static str {
    LANGUAGE_CONTRACT
}

fn normalize_candidate(candidate: &str, suffix: &str) -> String {
    let mut normalized = candidate
        .replace("<|fim_prefix|>", "")
        .replace("<|fim_suffix|>", "")
        .replace("<|fim_middle|>", "")
        .replace("<|endoftext|>", "")
        .replace("<|im_end|>", "");

    let max_overlap = normalized.len().min(suffix.len());
    let overlap = (1..=max_overlap)
        .rev()
        .find(|length| {
            normalized.is_char_boundary(normalized.len() - length)
                && suffix.is_char_boundary(*length)
                && normalized[normalized.len() - length..] == suffix[..*length]
        })
        .unwrap_or(0);
    normalized.truncate(normalized.len() - overlap);
    normalized.trim_end().to_owned()
}

fn code_without_strings_and_comments(value: &str) -> String {
    #[derive(Clone, Copy)]
    enum State {
        Code,
        SingleQuote(bool),
        DoubleQuote(bool),
        LineComment,
        LongString(usize),
        LongComment(usize),
    }

    let bytes = value.as_bytes();
    let mut output = String::with_capacity(value.len());
    let mut state = State::Code;
    let mut index = 0;
    while index < bytes.len() {
        let current = bytes[index];
        let next = bytes.get(index + 1).copied();
        match state {
            State::Code if current == b'-' && next == Some(b'-') => {
                output.push_str("  ");
                index += 2;
                if let Some((depth, width)) = long_bracket_open(bytes, index) {
                    output.extend(std::iter::repeat_n(' ', width));
                    index += width;
                    state = State::LongComment(depth);
                } else {
                    state = State::LineComment;
                }
            }
            State::Code if current == b'[' => {
                if let Some((depth, width)) = long_bracket_open(bytes, index) {
                    output.extend(std::iter::repeat_n(' ', width));
                    index += width;
                    state = State::LongString(depth);
                } else {
                    output.push('[');
                    index += 1;
                }
            }
            State::Code if current == b'\'' => {
                output.push(' ');
                index += 1;
                state = State::SingleQuote(false);
            }
            State::Code if current == b'"' => {
                output.push(' ');
                index += 1;
                state = State::DoubleQuote(false);
            }
            State::SingleQuote(escaped) => {
                output.push(if current == b'\n' { '\n' } else { ' ' });
                index += 1;
                state = if current == b'\'' && !escaped {
                    State::Code
                } else if escaped {
                    State::SingleQuote(false)
                } else {
                    State::SingleQuote(current == b'\\')
                };
            }
            State::DoubleQuote(escaped) => {
                output.push(if current == b'\n' { '\n' } else { ' ' });
                index += 1;
                state = if current == b'"' && !escaped {
                    State::Code
                } else if escaped {
                    State::DoubleQuote(false)
                } else {
                    State::DoubleQuote(current == b'\\')
                };
            }
            State::LineComment => {
                output.push(if current == b'\n' { '\n' } else { ' ' });
                index += 1;
                if current == b'\n' {
                    state = State::Code;
                }
            }
            State::LongString(depth) | State::LongComment(depth) => {
                if long_bracket_close(bytes, index, depth) {
                    let width = depth + 2;
                    output.extend(std::iter::repeat_n(' ', width));
                    index += width;
                    state = State::Code;
                } else if current.is_ascii() {
                    output.push(if current == b'\n' { '\n' } else { ' ' });
                    index += 1;
                } else {
                    let character = value[index..].chars().next().expect("valid UTF-8");
                    output.push(' ');
                    index += character.len_utf8();
                }
            }
            State::Code if current.is_ascii() => {
                output.push(current as char);
                index += 1;
            }
            State::Code => {
                let character = value[index..].chars().next().expect("valid UTF-8");
                output.push(character);
                index += character.len_utf8();
            }
        }
    }
    output
}

pub(crate) type DiagnosticSignature = (Option<u16>, String, bool, usize, usize, usize, usize);

pub(crate) fn baseline_error_multiset(
    diagnostics: Vec<Diagnostic>,
) -> BTreeMap<DiagnosticSignature, usize> {
    let mut errors = BTreeMap::new();
    for diagnostic in diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    {
        *errors
            .entry((
                diagnostic.code.map(|code| code.as_u16()),
                diagnostic.message,
                false,
                diagnostic.line,
                diagnostic.column,
                diagnostic.end_line,
                diagnostic.end_column,
            ))
            .or_insert(0) += 1;
    }
    errors
}

pub(crate) fn candidate_error_multiset(
    diagnostics: Vec<Diagnostic>,
    insertion_start: SourcePosition,
    insertion: &str,
) -> BTreeMap<DiagnosticSignature, usize> {
    let insertion_end = insertion_end_position(insertion_start, insertion);
    let mut errors = BTreeMap::new();
    for diagnostic in diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    {
        let start = SourcePosition {
            line: diagnostic.line,
            column: diagnostic.column,
        };
        let end = SourcePosition {
            line: diagnostic.end_line,
            column: diagnostic.end_column,
        };
        let intersects_insertion = position_key(start) < position_key(insertion_end)
            && position_key(insertion_start) < position_key(end);
        let mapped_start =
            map_position_before_insertion(start, insertion_start, insertion_end).unwrap_or(start);
        let mapped_end =
            map_position_before_insertion(end, insertion_start, insertion_end).unwrap_or(end);
        *errors
            .entry((
                diagnostic.code.map(|code| code.as_u16()),
                diagnostic.message,
                intersects_insertion,
                mapped_start.line,
                mapped_start.column,
                mapped_end.line,
                mapped_end.column,
            ))
            .or_insert(0) += 1;
    }
    errors
}

fn insertion_end_position(start: SourcePosition, insertion: &str) -> SourcePosition {
    let line_count = insertion.bytes().filter(|byte| *byte == b'\n').count();
    if line_count == 0 {
        SourcePosition {
            line: start.line,
            column: start.column + insertion.chars().count(),
        }
    } else {
        SourcePosition {
            line: start.line + line_count,
            column: insertion
                .rsplit('\n')
                .next()
                .unwrap_or_default()
                .chars()
                .count()
                + 1,
        }
    }
}

fn map_position_before_insertion(
    position: SourcePosition,
    insertion_start: SourcePosition,
    insertion_end: SourcePosition,
) -> Option<SourcePosition> {
    if position_key(position) < position_key(insertion_start) {
        return Some(position);
    }
    if position_key(position) < position_key(insertion_end) {
        return None;
    }

    if insertion_start.line == insertion_end.line {
        return Some(if position.line == insertion_end.line {
            SourcePosition {
                line: position.line,
                column: insertion_start.column
                    + position.column.saturating_sub(insertion_end.column),
            }
        } else {
            position
        });
    }

    Some(if position.line == insertion_end.line {
        SourcePosition {
            line: insertion_start.line,
            column: insertion_start.column + position.column.saturating_sub(insertion_end.column),
        }
    } else {
        SourcePosition {
            line: position
                .line
                .saturating_sub(insertion_end.line - insertion_start.line),
            column: position.column,
        }
    })
}

fn byte_offset_for_position(source: &str, position: SourcePosition) -> Option<usize> {
    let mut offset = 0;
    for (index, line_with_newline) in source.split_inclusive('\n').enumerate() {
        let line_number = index + 1;
        let line = line_with_newline
            .strip_suffix('\n')
            .unwrap_or(line_with_newline)
            .strip_suffix('\r')
            .unwrap_or_else(|| {
                line_with_newline
                    .strip_suffix('\n')
                    .unwrap_or(line_with_newline)
            });
        if line_number == position.line {
            return Some(offset + byte_for_column(line, position.column).min(line.len()));
        }
        offset += line_with_newline.len();
    }

    if position.line == source.lines().count().saturating_add(1) && source.ends_with('\n') {
        return Some(source.len());
    }
    if position.line == 1 && source.is_empty() {
        return Some(0);
    }
    line_at(source, position.line).map(|line| {
        source.len().saturating_sub(line.len()) + byte_for_column(line, position.column)
    })
}

fn cursor_is_in_comment_or_string(source: &str, cursor: usize) -> bool {
    #[derive(Clone, Copy)]
    enum State {
        Code,
        SingleQuote(bool),
        DoubleQuote(bool),
        LineComment,
        LongString(usize),
        LongComment(usize),
    }

    let bytes = source.as_bytes();
    let mut state = State::Code;
    let mut index = 0;
    while index < cursor {
        let current = bytes[index];
        let next = bytes.get(index + 1).copied();
        state = match state {
            State::Code if current == b'-' && next == Some(b'-') => {
                if let Some((depth, width)) = long_bracket_open(bytes, index + 2) {
                    index += width + 1;
                    State::LongComment(depth)
                } else {
                    index += 1;
                    State::LineComment
                }
            }
            State::Code if current == b'[' => {
                if let Some((depth, width)) = long_bracket_open(bytes, index) {
                    index += width - 1;
                    State::LongString(depth)
                } else {
                    State::Code
                }
            }
            State::Code if current == b'\'' => State::SingleQuote(false),
            State::Code if current == b'"' => State::DoubleQuote(false),
            State::SingleQuote(escaped) if current == b'\'' && !escaped => State::Code,
            State::SingleQuote(true) => State::SingleQuote(false),
            State::SingleQuote(false) => State::SingleQuote(current == b'\\'),
            State::DoubleQuote(escaped) if current == b'"' && !escaped => State::Code,
            State::DoubleQuote(true) => State::DoubleQuote(false),
            State::DoubleQuote(false) => State::DoubleQuote(current == b'\\'),
            State::LineComment if current == b'\n' => State::Code,
            State::LongString(depth) if long_bracket_close(bytes, index, depth) => {
                index += depth + 1;
                State::Code
            }
            State::LongComment(depth) if long_bracket_close(bytes, index, depth) => {
                index += depth + 1;
                State::Code
            }
            other => other,
        };
        index += 1;
    }

    !matches!(state, State::Code)
}

fn long_bracket_open(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut index = start + 1;
    while bytes.get(index) == Some(&b'=') {
        index += 1;
    }
    (bytes.get(index) == Some(&b'[')).then_some((index - start - 1, index - start + 1))
}

fn long_bracket_close(bytes: &[u8], start: usize, depth: usize) -> bool {
    bytes.get(start) == Some(&b']')
        && bytes
            .get(start + 1..start + 1 + depth)
            .is_some_and(|middle| middle.iter().all(|byte| *byte == b'='))
        && bytes.get(start + depth + 1) == Some(&b']')
}

fn utf8_prefix(value: &str, max_bytes: usize) -> &str {
    let mut end = value.len().min(max_bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

fn comment_preamble_prefix(value: &str, max_bytes: usize) -> &str {
    let prefix = utf8_prefix(value, max_bytes);
    prefix
        .rfind('\n')
        .map(|last_newline| &prefix[..=last_newline])
        .unwrap_or_default()
}

fn utf8_suffix(value: &str, max_bytes: usize) -> &str {
    let mut start = value.len().saturating_sub(max_bytes);
    while !value.is_char_boundary(start) {
        start += 1;
    }
    &value[start..]
}

fn stable_hash(value: &impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::luau_standalone::StandaloneLuauDocument;

    fn document(source: &str) -> StandaloneLuauDocument {
        StandaloneLuauDocument::new(
            Path::new("tua:/untitled/main.luau"),
            source.to_owned(),
            None,
        )
        .expect("open native model fixture")
    }

    fn context(
        document: &StandaloneLuauDocument,
        position: SourcePosition,
        budget: usize,
    ) -> ModelCompletionContext {
        document
            .model_completion_context(position, budget, 1, None)
            .expect("query the current native context")
            .expect("qualified model context")
    }

    fn validate(
        document: &StandaloneLuauDocument,
        context: &ModelCompletionContext,
        candidate: &str,
    ) -> ModelCompletionValidation {
        document
            .validate_model_completion(
                ModelCompletionValidationRequest {
                    context_id: &context.context_id,
                    analysis_revision: context.analysis_revision,
                    context_bytes: context.context_bytes,
                    source_fingerprint: &context.source_fingerprint,
                    position: context.position,
                    candidate,
                },
                1,
                None,
            )
            .expect("validate with an isolated native session")
    }

    #[test]
    fn native_context_is_deterministic_and_includes_inferred_types() {
        let document = document("local speed = 10\nlocal x = 0\nx += ");
        let position = SourcePosition { line: 3, column: 6 };
        let first = context(&document, position, DEFAULT_MODEL_CONTEXT_BYTES);
        let next = context(&document, position, DEFAULT_MODEL_CONTEXT_BYTES);
        assert_eq!(first, next);
        assert_eq!(first.completion_scope, ModelCompletionScope::Local);
        assert_eq!(first.max_completion_lines, LOCAL_MODEL_COMPLETION_LINES);
        assert!(first.prompt.contains("Standard Luau syntax"));
        assert!(first.prompt.contains("speed: number"));
        assert!(first.prompt.ends_with("x += "));
    }

    #[test]
    fn native_context_respects_the_budget_and_utf8_boundaries() {
        let source = format!(
            "local label = {:?}\nx = \n{}",
            "é".repeat(4_000),
            "-- suffix\n".repeat(200)
        );
        let document = document(&source);
        let position = SourcePosition { line: 2, column: 5 };
        let result = context(&document, position, 1024);
        assert!(result.prompt.len() + result.suffix.len() <= 1024);
        assert!(result.prompt.ends_with("x = "));
        assert!(result.suffix.starts_with("\n-- suffix"));
        assert!(comment_preamble_prefix("-- first\n-- truncated", 14).ends_with('\n'));
    }

    #[test]
    fn native_model_context_omits_strings_and_comments() {
        let document = document("-- comment\nlocal value = \"text\"\nlocal long = [=[long value]=]\n--[=[long comment]=]");
        for (line, column) in [(1, 5), (2, 18), (3, 20), (4, 12)] {
            assert!(document
                .model_completion_context(SourcePosition { line, column }, 4096, 1, None)
                .expect("bounded context query")
                .is_none());
        }
    }

    #[test]
    fn native_validation_normalizes_model_markers_and_existing_suffix() {
        let document = document("local value = \nprint(value)");
        let position = SourcePosition {
            line: 1,
            column: 15,
        };
        let context = context(&document, position, DEFAULT_MODEL_CONTEXT_BYTES);
        let result = validate(
            &document,
            &context,
            "<|fim_middle|>1\nprint(value)<|endoftext|>",
        );
        assert_eq!(result.status, ModelCompletionStatus::Accepted);
        assert_eq!(result.normalized_insertion.as_deref(), Some("1"));
        assert_eq!(document.source(), Some("local value = \nprint(value)"));
    }

    #[test]
    fn native_validation_keeps_scoped_budgets_and_checks_the_inserted_span() {
        let document = document("local value = ");
        let position = SourcePosition {
            line: 1,
            column: 15,
        };
        let context = context(&document, position, DEFAULT_MODEL_CONTEXT_BYTES);
        let result = validate(&document, &context, "{");
        assert_eq!(
            result.reason,
            Some(ModelCompletionRejectionReason::NewError)
        );

        let lines = "1\nprint(1)".to_owned() + &"\nprint(1)".repeat(LOCAL_MODEL_COMPLETION_LINES);
        let result = validate(&document, &context, &lines);
        assert_eq!(
            result.reason,
            Some(ModelCompletionRejectionReason::TooManyLines)
        );

        let foreign = validate(&document, &context, "(x: number) => x");
        assert_eq!(
            foreign.reason,
            Some(ModelCompletionRejectionReason::ForeignSyntax)
        );
        for expression in [
            "\"const null => console.log\"",
            "[=[const null => console.log]=]",
            "1 -- const null => console.log",
        ] {
            assert_eq!(
                validate(&document, &context, expression).status,
                ModelCompletionStatus::Accepted
            );
        }
    }

    #[test]
    fn native_validation_keeps_a_prior_error_after_a_new_line() {
        let document = document("local value = 0\nlocal bad: number = \"text\"");
        let position = SourcePosition {
            line: 1,
            column: 16,
        };
        let context = context(&document, position, DEFAULT_MODEL_CONTEXT_BYTES);
        let result = validate(&document, &context, "\nlocal other = 2");
        assert_eq!(result.status, ModelCompletionStatus::Accepted);
    }

    #[test]
    fn language_contract_lists_lua_tua_and_love_features() {
        let contract = language_contract();

        for expected in [
            "standard Luau syntax",
            "Upstream Luau infers ordinary local types",
            "LuaDoc/LuaCATS",
            "LOVE 11.x foundation",
            "Standard Luau types and syntax",
            "spriteSheet({...})",
            "stateMachine({...})",
            "objectPool({...})",
            "Built-in `ECS`",
            "generic aliases and generic",
            "BehaviorTree.new(...)` supplies",
            "Camera.new(...)` follows",
            "AudioDesign.render({...})",
            "Never emit",
        ] {
            assert!(
                contract.contains(expected),
                "language contract should describe {expected:?}"
            );
        }
    }
}
