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
    title: String,
    range: std::ops::Range<usize>,
    replacement: String,
}

/// The source toolbar and visual writing drafts share the same token boundaries,
/// balance checks and independent nested-style toggles.
const SOURCE_FORMATS: &[(&str, &str, &str)] = &[
    ("emphasis", "Emphasis", "em"),
    ("thought", "Thought / italic", "style=thought"),
    ("underline", "Underline", "style=underline"),
    ("strike", "Strikethrough", "style=strike"),
    ("highlight", "Highlight", "style=highlight"),
    ("whisper", "Whisper", "style=whisper"),
];

fn atomic_boundaries(
    text: &str,
    template: &rich_text::Template,
    selection: &std::ops::Range<usize>,
) -> bool {
    // Raw text can be split; escaped literals, placeholders and marks are atomic.
    template.tokens.iter().all(|token| {
        matches!(&token.kind, rich_text::TokenKind::Text(value) if value == &text[token.range.clone()])
            || ![selection.start, selection.end].iter().any(|at| token.range.start < *at && *at < token.range.end)
    })
}

fn mark_action(
    text: &str,
    kind: FieldKind,
    template: &rich_text::Template,
    selection: std::ops::Range<usize>,
    title: &str,
    mark: &str,
) -> Option<FieldAction> {
    let selected = text.get(selection.clone())?;
    if selected.trim().is_empty() || !atomic_boundaries(text, template, &selection) {
        return None;
    }
    rich_text::parse(selected, kind).ok()?;
    let close = mark.split('=').next()?;
    let (range, replacement, title) =
        if let Some((open, close)) = removable_mark(text, template, selection.clone(), mark) {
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
                selection,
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
        title,
        range,
        replacement,
    })
}

/// The source toolbar and visual writing drafts share the same token
/// boundaries, balance checks and nested-style toggles.
fn field_actions(
    text: &str,
    kind: FieldKind,
    selection: std::ops::Range<usize>,
) -> Option<Vec<FieldAction>> {
    let template = rich_text::parse(text, kind).ok()?;
    Some(
        SOURCE_FORMATS
            .iter()
            .filter_map(|(_, title, mark)| {
                mark_action(text, kind, &template, selection.clone(), title, mark)
            })
            .collect(),
    )
}

/// The formatting buttons can reflect complete marks in the active selection.
pub fn draft_active_formats(
    text: &str,
    start: usize,
    end: usize,
    kind: FieldKind,
) -> Vec<&'static str> {
    if start >= end {
        return Vec::new();
    }
    let Some(start) = utf16_byte(text, start) else {
        return Vec::new();
    };
    let Some(end) = utf16_byte(text, end) else {
        return Vec::new();
    };
    let Ok(template) = rich_text::parse(text, kind) else {
        return Vec::new();
    };
    SOURCE_FORMATS
        .iter()
        .filter_map(|(id, _, mark)| removable_mark(text, &template, start..end, mark).map(|_| *id))
        .collect()
}

fn utf16_byte(text: &str, offset: usize) -> Option<usize> {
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
    format_draft_with_value(source, text, start, end, format, None, kind)
}

pub fn format_draft_with_value(
    source: &str,
    text: &str,
    start: usize,
    end: usize,
    format: &str,
    value: Option<&str>,
    kind: FieldKind,
) -> Result<DraftFormat, String> {
    let rich = rich_text::rich_enabled(source);
    if !rich && format != "placeholder" {
        return Err("Enable @text rich before formatting dialogue".into());
    }
    if text.len() > rich_text::MAX_BYTES || text.contains(['\r', '\n']) {
        return Err("Select text within a single dialogue line of at most 64 KiB".into());
    }
    // Reject a selection inside a UTF-16 surrogate pair, rather than rounding it.
    let start = utf16_byte(text, start).ok_or("Invalid text selection")?;
    let end = utf16_byte(text, end).ok_or("Invalid text selection")?;
    if end < start {
        return Err("Invalid text selection".into());
    }
    let template = if text.is_empty() && format == "placeholder" {
        rich_text::Template {
            tokens: Vec::new(),
            plain_template: String::new(),
        }
    } else {
        rich_text::parse(text, kind).map_err(|error| error.message.to_owned())?
    };
    let selection = start..end;
    if !atomic_boundaries(text, &template, &selection) {
        return Err("Keep placeholders, escapes and existing markup intact".into());
    }
    let action = if format == "placeholder" {
        let name = value.ok_or("Choose a declared text binding")?;
        if !super::binding_declarations(Path::new("draft.tdialogue"), source)
            .is_some_and(|bindings| bindings.iter().any(|binding| binding.name.value == name))
        {
            return Err("Choose a binding declared by this dialogue".into());
        }
        let replacement = format!("%{{{name}}}");
        let candidate = format!("{}{replacement}{}", &text[..start], &text[end..]);
        let updated =
            rich_text::parse(&candidate, kind).map_err(|error| error.message.to_owned())?;
        if !updated.tokens.iter().any(|token| {
            token.range == (start..start + replacement.len())
                && matches!(&token.kind, rich_text::TokenKind::Placeholder(key) if key == name)
        }) {
            return Err("Place the binding outside escaped text and markup".into());
        }
        if !rich
            && super::parser_for(Path::new("draft.tdialogue"))
                .decode(
                    &candidate,
                    super::span(1, 1, candidate.chars().count()),
                    false,
                )
                .is_none()
        {
            return Err("The draft must contain valid plain dialogue text".into());
        }
        FieldAction {
            title: "Insert binding".into(),
            range: start..end,
            replacement,
        }
    } else if format == "pause" {
        let value = value.ok_or("Enter a pause duration")?;
        if !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        {
            return Err("Pause duration must be a decimal number".into());
        }
        let replacement = format!("[pause={value}]");
        let candidate = format!("{}{replacement}{}", &text[..start], &text[start..]);
        rich_text::parse(&candidate, kind).map_err(|error| error.message.to_owned())?;
        FieldAction {
            title: "Pause".into(),
            range: start..start,
            replacement,
        }
    } else {
        let mark = match format {
            "style" => {
                let key = value.ok_or("Enter a style name")?;
                if key.len() > 64
                    || !key
                        .bytes()
                        .next()
                        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
                    || !key
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                {
                    return Err(
                        "Use a style name containing letters, underscores and digits".into(),
                    );
                }
                format!("style={key}")
            }
            "speed" => {
                let value = value.ok_or("Enter a reveal speed")?;
                if !value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || byte == b'.')
                {
                    return Err("Reveal speed must be a decimal number".into());
                }
                format!("speed={value}")
            }
            "pronounce" => {
                let value = value.ok_or("Enter a pronunciation hint")?;
                let quoted = serde_json::to_string(value).map_err(|error| error.to_string())?;
                format!("pronounce={quoted}")
            }
            _ => SOURCE_FORMATS
                .iter()
                .find(|(id, _, _)| *id == format)
                .map(|(_, _, mark)| (*mark).to_owned())
                .ok_or("Unknown formatting action")?,
        };
        // Validate the parameter as one complete mark using the same grammar
        // before wrapping or toggling an existing selection.
        let close = mark.split('=').next().ok_or("Unknown formatting action")?;
        rich_text::parse(&format!("[{mark}]x[/{close}]"), kind)
            .map_err(|error| error.message.to_owned())?;
        mark_action(text, kind, &template, selection, format, &mark).ok_or(
            "Select valid prose while keeping placeholders, escapes and existing markup intact",
        )?
    };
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
    fn draft_effects_share_the_runtime_rich_text_grammar() {
        let source = "@dialogue 1\n@text rich\n";
        for (format, value, expected) in [
            ("style", "wave", "[style=wave]Hello[/style]"),
            ("style", "shake", "[style=shake]Hello[/style]"),
            ("speed", "30", "[speed=30]Hello[/speed]"),
            (
                "pronounce",
                "hel-oh",
                "[pronounce=\"hel-oh\"]Hello[/pronounce]",
            ),
        ] {
            let result = format_draft_with_value(
                source,
                "Hello",
                0,
                5,
                format,
                Some(value),
                FieldKind::Line,
            )
            .unwrap();
            assert_eq!(result.text, expected);
            let runs =
                super::super::preview::draft_rich_runs(&result.text, FieldKind::Line).unwrap();
            assert_eq!(runs[0].text, "Hello");
            assert_eq!(runs[0].marks.len(), 1);
        }
        let pause = format_draft_with_value(
            source,
            "Hello",
            2,
            2,
            "pause",
            Some("0.25"),
            FieldKind::Line,
        )
        .unwrap();
        assert_eq!(
            (pause.start, pause.end, pause.text.as_str()),
            (2, 2, "[pause=0.25]")
        );
        for format in ["pause", "speed"] {
            assert!(format_draft_with_value(
                source,
                "Hello",
                0,
                5,
                format,
                Some("1"),
                FieldKind::Choice
            )
            .is_err());
        }
        assert!(format_draft_with_value(
            source,
            "Hello",
            0,
            5,
            "style",
            Some("bad]mark"),
            FieldKind::Line
        )
        .is_err());
        assert_eq!(
            draft_active_formats("[em]Hello[/em]", 0, 14, FieldKind::Line),
            vec!["emphasis"]
        );
    }

    #[test]
    fn visual_binding_insertion_preserves_markup_and_existing_placeholders() {
        let source = "@dialogue 1\n@context \"context\"\n@bind name context.name\n[start]\n// @id hello\n: Hello. (end)";
        let plain = format_draft_with_value(
            source,
            "Hello ",
            6,
            6,
            "placeholder",
            Some("name"),
            FieldKind::Line,
        )
        .unwrap();
        assert_eq!(plain.text, "%{name}");
        assert_eq!((plain.start, plain.end), (6, 6));
        assert_eq!(
            format_draft_with_value(
                source,
                "",
                0,
                0,
                "placeholder",
                Some("name"),
                FieldKind::Line
            )
            .unwrap()
            .text,
            "%{name}"
        );
        let rich = source.replace("@dialogue 1", "@dialogue 1\n@text rich");
        let formatted = format_draft_with_value(
            &rich,
            "[em]Hello[/em]",
            9,
            9,
            "placeholder",
            Some("name"),
            FieldKind::Line,
        )
        .unwrap();
        assert_eq!(formatted.text, "%{name}");
        assert!(format_draft_with_value(
            &rich,
            "%{name}",
            3,
            3,
            "placeholder",
            Some("name"),
            FieldKind::Line
        )
        .is_err());
        assert!(format_draft_with_value(
            source,
            "Hello",
            5,
            5,
            "placeholder",
            Some("missing"),
            FieldKind::Line
        )
        .is_err());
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
