//! Source-owned rich dialogue editing. No language resolver or game runtime.
use super::rich_text::{self, FieldKind};
use crate::{
    Assist, AssistKind, AssistRange, Completion, CompletionKind, Hover, SourcePosition, SourceSpan,
};
use std::path::Path;

pub fn rich_completion(source: &str, position: SourcePosition) -> Option<Vec<Completion>> {
    let (text, column, kind) = rich_text::authoring_field(source, position.line)?;
    let byte = text
        .char_indices()
        .nth(position.column.checked_sub(column)?)
        .map_or(text.len(), |(byte, _)| byte);
    let (range, _) = rich_text::mark_at(text, byte)?;
    let prefix = text.get(range.start + 1..byte)?;
    if prefix.starts_with('/') || prefix.contains(['=', '"', ']']) {
        return None;
    }
    Some(
        rich_text::MARKS
            .iter()
            .filter(|mark| {
                mark.name.starts_with(prefix) && (kind == FieldKind::Line || !mark.timing)
            })
            .map(|mark| Completion {
                label: mark.name.into(),
                kind: CompletionKind::Keyword,
                detail: Some(mark.description.into()),
                documentation: None,
                deprecation: None,
                insert_text: Some(if text[range.clone()].ends_with(']') {
                    mark.insertion.trim_end_matches(']').into()
                } else {
                    mark.insertion.into()
                }),
                filter_text: None,
                is_snippet: false,
                module_path: None,
                source_module: None,
                additional_text_edits: Vec::new(),
            })
            .collect(),
    )
}

pub fn rich_hover(source: &str, position: SourcePosition) -> Option<Hover> {
    let (text, column, _) = rich_text::authoring_field(source, position.line)?;
    let byte = text
        .char_indices()
        .nth(position.column.checked_sub(column)?)
        .map_or(text.len(), |(byte, _)| byte);
    let (range, body) = rich_text::mark_at(text, byte)?;
    let name = body.trim_start_matches('/').split('=').next()?;
    let mark = rich_text::MARKS.iter().find(|mark| mark.name == name)?;
    Some(Hover {
        is_markdown: false,
        contents: mark.description.into(),
        span: Some(SourceSpan {
            start: SourcePosition {
                line: position.line,
                column: column + text[..range.start].chars().count(),
            },
            end: SourcePosition {
                line: position.line,
                column: column + text[..range.end].chars().count(),
            },
        }),
        documentation: None,
        context: vec![
            "Presentation metadata only; renderer/audio resources belong to the host".into(),
        ],
    })
}
pub fn selection_actions(path: &Path, source: &str, range: AssistRange) -> Option<Vec<Assist>> {
    if range.start.line != range.end.line || range.start.column >= range.end.column {
        return None;
    }
    let (text, column, kind) = rich_text::authoring_field(source, range.start.line)?;
    // The terminal marker is dialogue control syntax, never presentation text.
    let text = if kind == FieldKind::Line {
        text.trim_end()
            .strip_suffix("(end)")
            .filter(|prefix| prefix.chars().rev().take_while(|ch| *ch == '\\').count() % 2 == 0)
            .map_or(text, |prefix| prefix.strip_suffix(' ').unwrap_or(prefix))
    } else {
        text
    };
    let byte_at = |column_offset: usize| {
        text.char_indices()
            .map(|(byte, _)| byte)
            .chain(std::iter::once(text.len()))
            .nth(column_offset)
    };
    let start = byte_at(range.start.column.checked_sub(column)?)?;
    let end = byte_at(range.end.column.checked_sub(column)?)?;
    Some(
        field_actions(text, kind, start..end)?
            .into_iter()
            .map(|action| {
                let edit = crate::TextEdit {
                    path: path.to_path_buf(),
                    span: SourceSpan {
                        start: SourcePosition {
                            line: range.start.line,
                            column: column + text[..action.range.start].chars().count(),
                        },
                        end: SourcePosition {
                            line: range.start.line,
                            column: column + text[..action.range.end].chars().count(),
                        },
                    },
                    new_text: action.replacement,
                };
                Assist {
                    title: action.title,
                    kind: AssistKind::RefactorDialogueText,
                    edit: crate::AssistEdit {
                        changes: [(path.to_path_buf(), vec![edit])].into_iter().collect(),
                        create_files: Vec::new(),
                    },
                }
            })
            .collect(),
    )
}

struct FieldAction {
    id: &'static str,
    title: String,
    range: std::ops::Range<usize>,
    replacement: String,
}

/// The source toolbar and visual writing drafts share the same token boundaries,
/// balance checks and independent nested-style toggles.
fn field_actions(
    text: &str,
    kind: FieldKind,
    selection: std::ops::Range<usize>,
) -> Option<Vec<FieldAction>> {
    let selected = text.get(selection.clone())?;
    if selected.trim().is_empty() {
        return None;
    }
    let template = rich_text::parse(text, kind).ok()?;
    // Raw text can be split; escaped literals, placeholders and marks are atomic.
    for token in &template.tokens {
        let literal = matches!(&token.kind, rich_text::TokenKind::Text(value) if value == &text[token.range.clone()]);
        if !literal
            && [selection.start, selection.end]
                .iter()
                .any(|at| token.range.start < *at && *at < token.range.end)
        {
            return None;
        }
    }
    rich_text::parse(selected, kind).ok()?;
    let styles = [
        ("emphasis", "Emphasis", "em"),
        ("thought", "Thought / italic", "style=thought"),
        ("underline", "Underline", "style=underline"),
        ("strike", "Strikethrough", "style=strike"),
        ("highlight", "Highlight", "style=highlight"),
        ("whisper", "Whisper", "style=whisper"),
    ];
    Some(
        styles
            .into_iter()
            .filter_map(|(id, title, mark)| {
                let close = mark.split('=').next()?;
                let removal = removable_mark(text, &template, selection.clone(), mark);
                let (range, replacement, title) = if let Some((open, close)) = removal {
                    let from = selection.start.min(open.start);
                    let to = selection.end.max(close.end);
                    let replacement = format!(
                        "{}{}{}",
                        &text[from..open.start],
                        &text[open.end..close.start],
                        &text[close.end..to]
                    );
                    (from..to, replacement, format!("Remove {title}"))
                } else {
                    (
                        selection.clone(),
                        format!("[{mark}]{selected}[/{close}]"),
                        title.to_owned(),
                    )
                };
                let candidate = format!(
                    "{}{replacement}{}",
                    &text[..range.start],
                    &text[range.end..]
                );
                rich_text::parse(&candidate, kind).ok()?;
                Some(FieldAction {
                    id,
                    title,
                    range,
                    replacement,
                })
            })
            .collect(),
    )
}

/// A replacement in the visual writer's textarea, measured in UTF-16 code units.
pub struct DraftFormat {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

pub fn format_draft(
    source: &str,
    text: &str,
    start: usize,
    end: usize,
    format: &str,
    kind: FieldKind,
) -> Result<DraftFormat, String> {
    if !rich_text::rich_enabled(source) {
        return Err("Enable @text rich before formatting dialogue".into());
    }
    if text.len() > rich_text::MAX_BYTES || text.contains(['\r', '\n']) {
        return Err("Select text within a single dialogue line of at most 64 KiB".into());
    }
    // Reject a selection inside a UTF-16 surrogate pair, rather than rounding it.
    let byte_at = |offset| {
        let mut units = 0;
        for (byte, character) in text.char_indices() {
            if units == offset {
                return Some(byte);
            }
            units += character.len_utf16();
            if units > offset {
                return None;
            }
        }
        (units == offset).then_some(text.len())
    };
    let start = byte_at(start).ok_or("Invalid text selection")?;
    let end = byte_at(end).ok_or("Invalid text selection")?;
    let action = field_actions(text, kind, start..end)
        .and_then(|actions| actions.into_iter().find(|action| action.id == format))
        .ok_or(
            "Select valid prose while keeping placeholders, escapes and existing markup intact",
        )?;
    Ok(DraftFormat {
        start: text[..action.range.start].encode_utf16().count(),
        end: text[..action.range.end].encode_utf16().count(),
        text: action.replacement,
    })
}

/// A pressed toggle represents a mark covering exactly the selected content.
/// Ignore boundary marks so nested styles over the same text remain independent.
/// Partial or mixed styled text is left intact when adding another mark.
fn removable_mark(
    text: &str,
    template: &rich_text::Template,
    selected: std::ops::Range<usize>,
    mark: &str,
) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let content_bounds = |range: std::ops::Range<usize>| {
        let mut bounds = None;
        for token in &template.tokens {
            if matches!(
                token.kind,
                rich_text::TokenKind::Open(_) | rich_text::TokenKind::Close(_)
            ) {
                continue;
            }
            let start = token.range.start.max(range.start);
            let end = token.range.end.min(range.end);
            if start < end {
                let first = bounds
                    .as_ref()
                    .map_or(start, |range: &std::ops::Range<usize>| range.start);
                bounds = Some(first..end);
            }
        }
        bounds
    };
    let bounds = content_bounds(selected)?;
    let mut stack = Vec::new();
    for token in &template.tokens {
        match &token.kind {
            rich_text::TokenKind::Open(_) => stack.push(token),
            rich_text::TokenKind::Close(_) => {
                let open = stack.pop()?;
                if open.range.end <= bounds.start
                    && token.range.start >= bounds.end
                    && text[open.range.clone()] == format!("[{mark}]")
                    && content_bounds(open.range.end..token.range.start).as_ref() == Some(&bounds)
                {
                    return Some((open.range.clone(), token.range.clone()));
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod formatting_tests {
    use super::*;

    fn actions(source: &str, selected: &str) -> Vec<Assist> {
        let start = source.find(selected).unwrap();
        let prefix = &source[..start];
        let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
        selection_actions(
            Path::new("scene.tdialogue"),
            source,
            AssistRange {
                start: SourcePosition { line, column },
                end: SourcePosition {
                    line,
                    column: column + selected.chars().count(),
                },
            },
        )
        .unwrap_or_default()
    }

    #[test]
    fn dialogue_formatting_preserves_unicode_crlf_and_balanced_marks() {
        let source =
            "@dialogue 1\r\n@text rich\r\n[start]\r\n: 🐸 café %{name} [em]hello[/em] (end)\r\n";
        for selected in ["café", "%{name}"] {
            let edits = actions(source, selected);
            assert!(!edits.is_empty(), "{selected}");
            let edit = &edits[0].edit.changes[Path::new("scene.tdialogue")][0];
            assert_eq!(edit.new_text, format!("[em]{selected}[/em]"));
        }
    }

    #[test]
    fn dialogue_formatting_rejects_syntax_partial_tokens_and_plain_scripts() {
        let source = "@dialogue 1\n@text rich\n[start]\n: Hello %{name} \\[ [em]world[/em] (end)\n-> Choose [target:done]\n@reason Unavailable\n";
        for selected in [
            "name",
            "[em]world",
            "em",
            "(end)",
            "target",
            "start",
            "[",
            "\\",
        ] {
            assert!(actions(source, selected).is_empty(), "{selected}");
        }
        assert_eq!(actions(source, "Choose").len(), 6);
        assert_eq!(actions(source, "Unavailable").len(), 6);
        assert!(actions(&source.replace("@text rich\n", ""), "Hello").is_empty());
    }
    #[test]
    fn dialogue_formatting_toggles_nested_styles_independently() {
        let source =
            "@dialogue 1\n@text rich\n[start]\n: [em][style=thought]café[/style][/em] (end)\n";
        for selected in [
            "café",
            "[em][style=thought]café[/style][/em]",
            "[style=thought]café[/style]",
        ] {
            let actions = actions(source, selected);
            let emphasis = actions
                .iter()
                .find(|action| action.title == "Remove Emphasis")
                .unwrap();
            let edit = &emphasis.edit.changes[Path::new("scene.tdialogue")][0];
            assert_eq!(edit.new_text, "[style=thought]café[/style]");
            assert!(actions
                .iter()
                .any(|action| action.title == "Remove Thought / italic"));
            assert!(actions.iter().any(|action| action.title == "Underline"));
        }
        assert!(actions(source, "caf")
            .iter()
            .all(|action| !action.title.starts_with("Remove")));
    }

    #[test]
    fn draft_formatting_uses_utf16_and_preserves_complete_markup_tokens() {
        let source = "@dialogue 1\r\n// note\r\n@text rich\r\n";
        let text = "🦆 café %{name} \\[";
        let formatted = format_draft(source, text, 3, 7, "emphasis", FieldKind::Line).unwrap();
        assert_eq!((formatted.start, formatted.end), (3, 7));
        assert_eq!(formatted.text, "[em]café[/em]");
        assert!(format_draft(source, text, 1, 2, "emphasis", FieldKind::Line).is_err());
        assert!(format_draft(source, text, 10, 14, "thought", FieldKind::Line).is_err());
        let nested = "[em][style=thought]café[/style][/em]";
        let removed = format_draft(
            source,
            nested,
            0,
            nested.encode_utf16().count(),
            "emphasis",
            FieldKind::Line,
        )
        .unwrap();
        assert_eq!(removed.text, "[style=thought]café[/style]");
        assert!(format_draft("@dialogue 1\n", text, 3, 7, "emphasis", FieldKind::Line).is_err());
        assert!(format_draft(source, "Bad [em]markup", 0, 3, "emphasis", FieldKind::Line).is_err());
        let choice = format_draft(source, "Go now", 0, 2, "emphasis", FieldKind::Choice).unwrap();
        assert_eq!(choice.text, "[em]Go[/em]");
        assert!(format_draft(
            source,
            "[pause=0.2]Go",
            11,
            13,
            "emphasis",
            FieldKind::Choice
        )
        .is_err());
    }
}
