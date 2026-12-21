//! Quick fixes derived from fresh parser diagnostics and authored source.
use super::{flow, identifier, parse_dialogue_source, parser_before_line, span};
use crate::{
    Assist, AssistEdit, AssistKind, AssistRange, Diagnostic, SourcePosition, SourceSpan, TextEdit,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) const MISSING_TEXT_ID: &str =
    "Dialogue text needs an explicit `// @id identifier` on a preceding line";

/// Reserve lexically valid IDs even in scripts with other syntax errors.
pub fn text_ids(source: &str) -> impl Iterator<Item = &str> {
    source.lines().filter_map(|line| {
        let text = line
            .trim_start_matches([' ', '\t'])
            .strip_prefix("//")?
            .trim_start();
        let name = text.strip_prefix("@id")?;
        let value = name.trim();
        (name.starts_with(char::is_whitespace) && identifier(value)).then_some(value)
    })
}

/// Use the same project-aware identity convention for authoring actions.
pub(super) fn fresh_text_id(
    path: &Path,
    document: &super::DialogueSource,
    section: &str,
    role: &str,
    reserved: &BTreeSet<String>,
) -> Option<String> {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("scene");
    let namespace = document
        .document_id
        .as_ref()
        .map(|id| id.value.clone())
        .unwrap_or_else(|| {
            let stem: String = stem
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
                        ch
                    } else {
                        '_'
                    }
                })
                .collect();
            if identifier(&stem) {
                stem
            } else {
                format!("dialogue.{stem}")
            }
        });
    let base = format!("{namespace}.{section}.{role}");
    if !reserved.contains(&base) {
        return Some(base);
    }
    (2..=reserved.len().saturating_add(2))
        .map(|suffix| format!("{base}.{suffix}"))
        .find(|id| !reserved.contains(id))
}

fn missing_identity(
    path: &Path,
    source: &str,
    line: usize,
    reserved: &BTreeSet<String>,
) -> Option<Assist> {
    let raw = crate::source_text::line_at(source, line)?;
    let text = raw.trim_start_matches([' ', '\t']);
    let indent = &raw[..raw.len() - text.len()];
    let mut parser = parser_before_line(path, source, line);
    let section = parser.document.sections.last()?;
    let role = if text.starts_with("-> ") {
        "choice"
    } else if text.starts_with("@reason ") {
        "reason"
    } else {
        "line"
    };
    let id = fresh_text_id(path, &parser.document, &section.label.value, role, reserved)?;
    let comment = format!("{indent}// @id {id}");
    let before = parser.diagnostics.len();
    // Validate the actual insertion with the same parser and current context,
    // without requiring unrelated later sections to be complete.
    parser.line(line, &comment);
    parser.line(line + 1, raw);
    if parser.pending_id.is_some() || parser.diagnostics.len() != before {
        return None;
    }
    let newline = if source
        .split('\n')
        .nth(line - 1)
        .is_some_and(|raw| raw.ends_with('\r'))
        || (!source[line_start_byte(source, line)?..].contains('\n') && source.contains("\r\n"))
    {
        "\r\n"
    } else {
        "\n"
    };
    Some(action(
        path,
        format!("Add dialogue text ID `{id}`"),
        span(line, 1, 0),
        format!("{comment}{newline}"),
    ))
}

fn line_start_byte(source: &str, line: usize) -> Option<usize> {
    crate::source_text::byte_for_position(source, SourcePosition { line, column: 1 })
}

fn action(path: &Path, title: String, range: SourceSpan, replacement: String) -> Assist {
    Assist {
        title,
        kind: AssistKind::QuickFix,
        edit: AssistEdit {
            changes: BTreeMap::from([(
                path.to_path_buf(),
                vec![TextEdit {
                    path: path.to_path_buf(),
                    span: range,
                    new_text: replacement,
                }],
            )]),
            create_files: Vec::new(),
        },
    }
}

fn target_fixes(path: &Path, source: &str, diagnostic: &Diagnostic) -> Vec<Assist> {
    let at = SourcePosition {
        line: diagnostic.line,
        column: diagnostic.column,
    };
    let Some(target) = flow::name_at(source, at) else {
        return Vec::new();
    };
    // Keep comparisons bounded. Dialogue labels are ASCII and unique in the file.
    if target.value.len() > 128 {
        return Vec::new();
    }
    let mut labels = BTreeMap::<String, usize>::new();
    for label in flow::labels(source) {
        *labels.entry(label.value).or_default() += 1;
    }
    if labels.contains_key(&target.value) {
        return Vec::new();
    }
    let mut candidates = labels
        .into_iter()
        .filter_map(|(label, count)| {
            if count != 1 || label.len() > 128 || label.len().abs_diff(target.value.len()) > 2 {
                return None;
            }
            let distance = crate::source_text::edit_distance(&target.value, &label);
            (distance <= 2 && distance * 3 <= label.len().max(target.value.len()))
                .then_some((distance, label))
        })
        .collect::<Vec<_>>();
    candidates.sort();
    let Some((best, _)) = candidates.first() else {
        return Vec::new();
    };
    let best = *best;
    candidates
        .into_iter()
        .take_while(|(distance, _)| *distance == best)
        .take(3)
        .map(|(_, label)| {
            action(
                path,
                format!("Replace target `{}` with `{label}`", target.value),
                target.span,
                label,
            )
        })
        .collect()
}

/// Only the current parser diagnostics can authorize an edit. The optional
/// captured project ID set is required for generated identities.
pub fn quick_fixes(
    path: &Path,
    source: &str,
    selection: AssistRange,
    reserved_ids: impl FnOnce() -> Option<BTreeSet<String>>,
) -> Vec<Assist> {
    let Err(diagnostics) = parse_dialogue_source(path, source) else {
        return Vec::new();
    };
    let selected = diagnostics
        .into_iter()
        .filter(|diagnostic| {
            diagnostic.line <= selection.end.line && diagnostic.end_line >= selection.start.line
        })
        .collect::<Vec<_>>();
    let reserved = selected
        .iter()
        .any(|diagnostic| diagnostic.message == MISSING_TEXT_ID)
        .then(reserved_ids)
        .flatten();
    let mut fixes = Vec::new();
    for diagnostic in selected {
        if diagnostic.message == MISSING_TEXT_ID {
            if let Some(reserved) = &reserved {
                fixes.extend(missing_identity(path, source, diagnostic.line, reserved));
            }
        } else if [
            "unknown target `",
            "unknown wait target `",
            "unknown action target `",
            "unknown fallback target `",
            "unknown external entry `",
        ]
        .iter()
        .any(|prefix| diagnostic.message.starts_with(prefix))
        {
            fixes.extend(target_fixes(path, source, &diagnostic));
        }
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: usize) -> AssistRange {
        let position = SourcePosition { line, column: 1 };
        AssistRange {
            start: position,
            end: position,
        }
    }

    #[test]
    fn missing_identity_preserves_indent_and_crlf_and_checks_reserved_ids() {
        let source = "@dialogue 1\r\n@document harbor\r\n[start]\r\n  : Hello (end)\r\n";
        let path = Path::new("scene.tdialogue");
        let reserved = BTreeSet::from(["harbor.start.line".into(), "harbor.start.line.2".into()]);
        let fixes = quick_fixes(path, source, at(4), || Some(reserved));
        let [fix] = fixes.as_slice() else {
            panic!("expected one fix: {fixes:?}");
        };
        let edit = &fix.edit.changes[path][0];
        assert_eq!(edit.new_text, "  // @id harbor.start.line.3\r\n");
        assert_eq!(edit.span, span(4, 1, 0));
        let fixed = source.replace("  : Hello", &format!("{}  : Hello", edit.new_text));
        assert!(parse_dialogue_source(path, &fixed).is_ok());
        assert!(quick_fixes(path, source, at(4), || None).is_empty());
        assert_eq!(
            text_ids("// @id valid\n: bad\n// @id bad name").collect::<Vec<_>>(),
            ["valid"]
        );
    }

    #[test]
    fn typo_fix_only_edits_the_authored_destination() {
        let source = "@dialogue 1\n[start]\n// @id hi\n: Hello\n// @id next\n-> Walk to dome [target:dome]\n[done]\n// @id bye\n: Bye (end)\n";
        let path = Path::new("scene.tdialogue");
        let fixes = quick_fixes(path, source, at(6), || None);
        let [fix] = fixes.as_slice() else {
            panic!("expected one fix: {fixes:?}");
        };
        let edit = &fix.edit.changes[path][0];
        assert_eq!(edit.new_text, "done");
        assert_eq!(edit.span, span(6, 25, 4));
        assert!(
            parse_dialogue_source(path, &source.replace("[target:dome]", "[target:done]")).is_ok()
        );
    }
}
