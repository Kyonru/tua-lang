use crate::love_callback;
use crate::source_text::line_at;
use crate::{Diagnostic, DiagnosticCode, DiagnosticsConfig, SourcePosition, SourceSpan, TextEdit};
use full_moon::tokenizer::TokenType;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assist {
    pub title: String,
    pub kind: AssistKind,
    pub edit: AssistEdit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AssistKind {
    RefactorDialogueText,
    QuickFix,
    SourceOrganizeImports,
    SourceSortImports,
    SourceRemoveUnusedImports,
    SourceCreateLoveCallbacks,
    SourceFixAll,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AssistEdit {
    pub changes: BTreeMap<PathBuf, Vec<TextEdit>>,
    pub create_files: Vec<CreateFile>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreateFile {
    pub path: PathBuf,
    pub ignore_if_exists: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AssistRange {
    pub start: SourcePosition,
    pub end: SourcePosition,
}

pub type CodeAction = Assist;
pub type CodeActionKind = AssistKind;
pub type CodeActionEdit = AssistEdit;
pub type CodeActionRange = AssistRange;

impl AssistRange {
    pub fn contains(self, position: SourcePosition) -> bool {
        position_key(self.start) <= position_key(position)
            && position_key(position) <= position_key(self.end)
    }
}

pub(crate) fn checked_diagnostic_suppression_actions<'a>(
    path: &Path,
    source: &str,
    config: &DiagnosticsConfig,
    diagnostics: impl Iterator<Item = &'a Diagnostic>,
) -> Vec<Assist> {
    use full_moon::ast::LuaVersion;
    use full_moon::tokenizer::{Lexer, LexerResult};

    let mut diagnostics = diagnostics
        .filter_map(|diagnostic| {
            let code = diagnostic.code.filter(|code| code.is_known())?;
            (!matches!(
                code,
                DiagnosticCode::LINT_INLINE_IGNORE_INVALID
                    | DiagnosticCode::LINT_INLINE_IGNORE_UNUSED
            ))
            .then_some((diagnostic, code))
        })
        .peekable();
    if !config.inline_ignores || diagnostics.peek().is_none() {
        return Vec::new();
    }

    // A suffix inside a multiline literal would change its runtime value.
    // Check both edit boundaries and count only real line directives.
    let LexerResult::Ok(tokens) = Lexer::new(source, LuaVersion::luau().with_luajit()).collect()
    else {
        return Vec::new();
    };
    let mut no_suffix = BTreeSet::new();
    let mut no_prefix = BTreeSet::new();
    let mut comments = Vec::new();
    for token in &tokens {
        let start = token.start_position().line();
        let end = token.end_position().line();
        match token.token_type() {
            TokenType::Whitespace { .. } => continue,
            TokenType::SingleLineComment { comment } => {
                comments.push((start, comment.trim()));
                no_suffix.insert(start);
            }
            _ if start < end => {
                no_suffix.extend(start..end);
                no_prefix.extend(start + 1..=end);
            }
            _ => {}
        }
    }
    let can_add = config.inline_ignore_max_per_file == 0
        || crate::inline_ignore::active_inline_ignore_comment_count(
            path,
            source,
            config,
            comments.into_iter(),
        ) < config.inline_ignore_max_per_file;
    let can_add_file = can_add && !source.starts_with('\u{feff}') && !source.starts_with("#!");
    let mut actions = Vec::new();
    for (diagnostic, code) in diagnostics {
        if can_add {
            actions.extend(suppress_diagnostic_on_line_action(
                path,
                source,
                diagnostic,
                code,
                config,
                LineSuppression {
                    can_append: !no_suffix.contains(&diagnostic.line),
                    can_prepend: !no_prefix.contains(&diagnostic.line),
                },
            ));
        }
        actions.extend(suppress_diagnostic_for_file_action(
            path,
            source,
            code,
            config,
            can_add_file,
        ));
    }
    actions
}

struct LineSuppression {
    can_append: bool,
    can_prepend: bool,
}

fn suppress_diagnostic_on_line_action(
    path: &Path,
    source: &str,
    diagnostic: &Diagnostic,
    code: DiagnosticCode,
    config: &DiagnosticsConfig,
    placement: LineSuppression,
) -> Option<Assist> {
    let line = line_at(source, diagnostic.line)?;
    let edit = if inline_ignore_scope_enabled(config, "tua-ignore-line") && placement.can_append {
        TextEdit {
            path: path.to_path_buf(),
            span: SourceSpan {
                start: SourcePosition {
                    line: diagnostic.line,
                    column: line.chars().count() + 1,
                },
                end: SourcePosition {
                    line: diagnostic.line,
                    column: line.chars().count() + 1,
                },
            },
            new_text: format!(" -- tua-ignore-line {code}"),
        }
    } else if inline_ignore_scope_enabled(config, "tua-ignore-next-line") && placement.can_prepend {
        TextEdit {
            path: path.to_path_buf(),
            span: SourceSpan {
                start: SourcePosition {
                    line: diagnostic.line,
                    column: 1,
                },
                end: SourcePosition {
                    line: diagnostic.line,
                    column: 1,
                },
            },
            new_text: format!(
                "{}-- tua-ignore-next-line {code}{}",
                line.chars()
                    .take_while(|character| character.is_whitespace())
                    .collect::<String>(),
                source_newline(source),
            ),
        }
    } else {
        return None;
    };

    Some(Assist {
        title: format!("Suppress {code} for this line"),
        kind: AssistKind::QuickFix,
        edit: edit_for(path.to_path_buf(), edit),
    })
}

fn suppress_diagnostic_for_file_action(
    path: &Path,
    source: &str,
    code: DiagnosticCode,
    config: &DiagnosticsConfig,
    can_add_directive: bool,
) -> Option<Assist> {
    if !inline_ignore_scope_enabled(config, "tua-ignore-file") {
        return None;
    }

    let edit = if let Some((line, column)) = file_ignore_line_end(source) {
        TextEdit {
            path: path.to_path_buf(),
            span: SourceSpan {
                start: SourcePosition { line, column },
                end: SourcePosition { line, column },
            },
            new_text: format!(" {code}"),
        }
    } else if can_add_directive {
        TextEdit {
            path: path.to_path_buf(),
            span: empty_start_span(),
            new_text: format!("-- tua-ignore-file {code}{}", source_newline(source)),
        }
    } else {
        return None;
    };

    Some(Assist {
        title: format!("Suppress {code} for this file"),
        kind: AssistKind::QuickFix,
        edit: edit_for(path.to_path_buf(), edit),
    })
}

fn inline_ignore_scope_enabled(config: &DiagnosticsConfig, directive: &str) -> bool {
    config
        .inline_ignore_scopes
        .iter()
        .any(|scope| scope == directive)
}

fn first_content_line(source: &str) -> Option<(usize, &str)> {
    source
        .lines()
        .enumerate()
        .find(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| (index + 1, line))
}

fn file_ignore_line_end(source: &str) -> Option<(usize, usize)> {
    first_content_line(source).and_then(|(line_number, line)| {
        let comment = line.trim_start().strip_prefix("--")?.trim_start();
        let directive = comment.split_whitespace().next()?;

        (directive == "tua-ignore-file").then_some((line_number, line.chars().count() + 1))
    })
}

fn source_newline(source: &str) -> &'static str {
    if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

pub(crate) fn love_callback_declaration_edit(
    path: &Path,
    source: &str,
    declarations: &[String],
    before: Option<SourcePosition>,
) -> Option<TextEdit> {
    if declarations.is_empty() {
        return None;
    }

    let mut new_text = String::new();
    if before.is_none() && !source.is_empty() {
        if !source.ends_with('\n') {
            new_text.push('\n');
        }
        new_text.push('\n');
    }
    new_text.push_str(&declarations.join("\n\n"));
    new_text.push('\n');
    if before.is_some() {
        new_text.push('\n');
    }
    let position = before.unwrap_or_else(|| document_end_position(source));
    Some(TextEdit {
        path: path.to_path_buf(),
        span: SourceSpan {
            start: position,
            end: position,
        },
        new_text,
    })
}

pub(crate) fn rename_love_callback_action(
    path: &Path,
    source: &str,
    diagnostic: &Diagnostic,
) -> Option<Assist> {
    let span = SourceSpan {
        start: SourcePosition {
            line: diagnostic.line,
            column: diagnostic.column,
        },
        end: SourcePosition {
            line: diagnostic.end_line,
            column: diagnostic.end_column,
        },
    };
    let current = source_text_for_span(source, span)?;
    let replacement = love_callback::closest_name(current)?;

    if replacement == current {
        return None;
    }

    Some(Assist {
        title: format!("Rename to `love.{replacement}`"),
        kind: AssistKind::QuickFix,
        edit: edit_for(
            path.to_path_buf(),
            TextEdit {
                path: path.to_path_buf(),
                span,
                new_text: replacement.to_owned(),
            },
        ),
    })
}

pub(crate) fn create_module_stub(target: PathBuf, module: &str, ignore_if_exists: bool) -> Assist {
    let mut edit = AssistEdit::default();
    edit.create_files.push(CreateFile {
        path: target.clone(),
        ignore_if_exists,
    });
    edit.changes.insert(
        target.clone(),
        vec![TextEdit {
            path: target,
            span: empty_start_span(),
            new_text: "return {}\n".to_owned(),
        }],
    );

    Assist {
        title: format!("Create module `{module}`"),
        kind: AssistKind::QuickFix,
        edit,
    }
}

pub(crate) fn use_colon_method_call_action(
    path: &Path,
    source: &str,
    diagnostic: &Diagnostic,
) -> Option<Assist> {
    let method_start = diagnostic_position(diagnostic);
    let line = line_at(source, method_start.line)?;
    let method_start_byte = crate::source_text::byte_for_column(line, method_start.column);
    let dot_byte = method_start_byte.checked_sub(1)?;

    if line.as_bytes().get(dot_byte) != Some(&b'.') {
        return None;
    }

    Some(Assist {
        title: "Use colon method call".to_owned(),
        kind: AssistKind::QuickFix,
        edit: edit_for(
            path.to_path_buf(),
            TextEdit {
                path: path.to_path_buf(),
                span: SourceSpan {
                    start: SourcePosition {
                        line: method_start.line,
                        column: method_start.column.saturating_sub(1),
                    },
                    end: method_start,
                },
                new_text: ":".to_owned(),
            },
        ),
    })
}

fn edit_for(path: PathBuf, edit: TextEdit) -> AssistEdit {
    let mut output = AssistEdit::default();

    output.changes.insert(path, vec![edit]);
    output
}

fn source_text_for_span(source: &str, span: SourceSpan) -> Option<&str> {
    if span.start.line != span.end.line {
        return None;
    }

    let line = line_at(source, span.start.line)?;
    let start = crate::source_text::byte_for_column(line, span.start.column);
    let end = crate::source_text::byte_for_column(line, span.end.column);

    line.get(start..end)
}

fn diagnostic_position(diagnostic: &Diagnostic) -> SourcePosition {
    SourcePosition {
        line: diagnostic.line,
        column: diagnostic.column,
    }
}

pub(crate) fn module_relative_path(module: &str) -> Option<PathBuf> {
    if module.is_empty()
        || module.starts_with('/')
        || module.starts_with('\\')
        || module
            .split(['.', '/', '\\'])
            .any(|component| component.is_empty())
    {
        return None;
    }

    let normalized = module.replace('.', "/");
    let path = Path::new(&normalized);
    let mut output = PathBuf::new();

    for component in path.components() {
        let Component::Normal(part) = component else {
            return None;
        };

        output.push(part);
    }

    (!output.as_os_str().is_empty()).then_some(output)
}

fn document_end_position(source: &str) -> SourcePosition {
    let mut line = 1usize;
    let mut column = 1usize;

    for character in source.chars() {
        if character == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }

    SourcePosition { line, column }
}

fn empty_start_span() -> SourceSpan {
    SourceSpan {
        start: SourcePosition { line: 1, column: 1 },
        end: SourcePosition { line: 1, column: 1 },
    }
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}
