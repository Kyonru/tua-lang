use std::collections::BTreeSet;
use std::path::Path;

use super::super::{LuauAnalysis, LuauImportBinding};
use crate::{SourcePosition, SourceSpan, TextEdit};

struct ImportLine<'a> {
    line: usize,
    indent: u32,
    binding: &'a LuauImportBinding,
    text: &'a str,
}

impl<'a> ImportLine<'a> {
    fn new(binding: &'a LuauImportBinding, lines: &[&'a str]) -> Option<Self> {
        let statement = binding.statement;
        let line = statement.start.0 as usize;
        let text = lines.get(line)?.trim_end_matches('\r');
        let span_text = |start: u32, end: u32| text.get(start as usize..end as usize);
        if statement.end.0 as usize != line
            || binding.binding.start.0 as usize != line
            || binding.binding.end.0 as usize != line
            || binding.require_span.start.0 as usize != line
            || binding.require_span.end != statement.end
            || !span_text(0, statement.start.1)?.trim().is_empty()
            || span_text(statement.start.1, binding.binding.start.1)?.trim() != "local"
            || span_text(binding.binding.start.1, binding.binding.end.1)? != binding.name
            || span_text(binding.binding.end.1, binding.require_span.start.1)?.trim() != "="
        {
            return None;
        }
        let trailing = text.get(statement.end.1 as usize..)?.trim_start();
        if !trailing.is_empty() {
            let comment = trailing.strip_prefix("--")?;
            if comment
                .strip_prefix('[')
                .is_some_and(|body| body.trim_start_matches('=').starts_with('['))
            {
                return None;
            }
        }
        Some(Self {
            line,
            indent: statement.start.1,
            binding,
            text,
        })
    }
}

pub(super) fn sorted_import_edits(
    analysis: &LuauAnalysis,
    path: &Path,
    source: &str,
    excluded_lines: &BTreeSet<usize>,
) -> Vec<TextEdit> {
    if analysis
        .global_uses
        .iter()
        .any(|usage| usage.name == "require" && usage.write && !usage.type_only)
    {
        return Vec::new();
    }

    let lines = source.split('\n').collect::<Vec<_>>();
    let mut imports = analysis
        .import_bindings
        .iter()
        .filter_map(|binding| ImportLine::new(binding, &lines))
        .filter(|import| !excluded_lines.contains(&(import.line + 1)))
        .collect::<Vec<_>>();
    imports.sort_by_key(|import| import.line);
    let mut edits = Vec::new();
    for group in
        imports.chunk_by(|left, right| left.line + 1 == right.line && left.indent == right.indent)
    {
        if let Some(edit) = sorted_group_edit(path, group, &lines) {
            edits.push(edit);
        }
    }
    edits
}

fn sorted_group_edit(path: &Path, group: &[ImportLine<'_>], lines: &[&str]) -> Option<TextEdit> {
    let first = group.first()?;
    let last = group.last()?;
    let unique_names = group
        .iter()
        .map(|import| import.binding.name.as_str())
        .collect::<BTreeSet<_>>();
    if group.len() < 2 || unique_names.len() != group.len() {
        return None;
    }

    let mut sorted = group.iter().collect::<Vec<_>>();
    sorted.sort_by_key(|import| {
        (
            import.binding.literal.as_str(),
            import.binding.name.as_str(),
        )
    });
    if sorted
        .iter()
        .zip(group)
        .all(|(left, right)| left.line == right.line)
    {
        return None;
    }

    let mut new_text = String::new();
    for (index, import) in sorted.into_iter().enumerate() {
        new_text.push_str(import.text);
        if index + 1 < group.len() {
            if lines[first.line + index].ends_with('\r') {
                new_text.push('\r');
            }
            new_text.push('\n');
        }
    }
    Some(TextEdit {
        path: path.to_path_buf(),
        span: SourceSpan {
            start: SourcePosition {
                line: first.line + 1,
                column: 1,
            },
            end: SourcePosition {
                line: last.line + 1,
                column: last.text.chars().count() + 1,
            },
        },
        new_text,
    })
}
