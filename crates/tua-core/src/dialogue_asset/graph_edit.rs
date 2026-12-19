//! Validated visual authoring proposals. All offsets come from the dialogue parser.
use super::{
    assists::fresh_text_id,
    flow, parse_dialogue_source,
    preview::{DialoguePreview, DialogueRouteKind},
    DialogueLine, DialogueName, DialogueSection, DialogueSource,
};
use crate::{
    source_text::{byte_for_position, SourcePositionIndex},
    SourcePosition, SourceSpan, TextEdit,
};
use serde::Deserialize;
use std::{collections::BTreeSet, ops::Range, path::Path, sync::Arc};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum GraphEdit {
    AddSection {
        label: String,
        text: String,
    },
    RenameSection {
        section: String,
        label: String,
    },
    RemoveSection {
        section: String,
    },
    EditLine {
        section: String,
        id: String,
        text: String,
    },
    AddChoice {
        section: String,
        target: String,
        text: String,
    },
    EditRoute {
        route: usize,
        target: String,
        text: Option<String>,
    },
    RemoveRoute {
        route: usize,
    },
}

#[derive(Debug)]
struct Patch {
    range: Range<usize>,
    text: String,
}

fn offset(source: &str, position: SourcePosition) -> Result<usize, String> {
    byte_for_position(source, position).ok_or_else(|| "Invalid authored source range".into())
}

fn replace(source: &str, span: SourceSpan, text: String) -> Result<Patch, String> {
    Ok(Patch {
        range: offset(source, span.start)?..offset(source, span.end)?,
        text,
    })
}

fn line_range(source: &str, line: usize) -> Result<Range<usize>, String> {
    let start = offset(source, SourcePosition { line, column: 1 })?;
    let end = source[start..]
        .find('\n')
        .map_or(source.len(), |end| start + end + 1);
    Ok(start..end)
}

fn remove_line(source: &str, line: usize) -> Result<Patch, String> {
    Ok(Patch {
        range: line_range(source, line)?,
        text: String::new(),
    })
}

fn insert(byte: usize, text: String) -> Patch {
    Patch {
        range: byte..byte,
        text,
    }
}

fn find_section<'a>(
    document: &'a DialogueSource,
    label: &str,
) -> Result<&'a DialogueSection, String> {
    document
        .sections
        .iter()
        .find(|section| section.label.value == label)
        .ok_or_else(|| format!("Section '{label}' no longer exists"))
}

fn validate_label(document: &DialogueSource, label: &str) -> Result<(), String> {
    if !flow::valid_label(label) {
        return Err("Use a valid dialogue section label".into());
    }
    if document
        .sections
        .iter()
        .any(|section| section.label.value == label)
    {
        return Err(format!("Section '{label}' already exists"));
    }
    Ok(())
}

fn validate_text(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.contains(['\r', '\n']) {
        return Err("Enter nonempty dialogue text on one line".into());
    }
    Ok(())
}

fn section_end(
    source: &str,
    document: &DialogueSource,
    section: &DialogueSection,
) -> Result<usize, String> {
    let index = document
        .sections
        .iter()
        .position(|candidate| candidate.label == section.label)
        .ok_or("Section no longer exists")?;
    document
        .sections
        .get(index + 1)
        .map_or(Ok(source.len()), |next| {
            offset(
                source,
                SourcePosition {
                    line: next.label.span.start.line,
                    column: 1,
                },
            )
        })
}

fn terminal_patch(source: &str, line: &DialogueLine, end: bool) -> Result<Patch, String> {
    let text_end = offset(source, line.text.span.end)?;
    if end {
        return Ok(insert(text_end, " (end)".into()));
    }
    let row = line_range(source, line.text.span.end.line)?;
    let tail = &source[text_end..row.end];
    let marker = tail
        .find("(end)")
        .ok_or("Terminal marker no longer exists")?;
    Ok(Patch {
        range: text_end..text_end + marker + "(end)".len(),
        text: String::new(),
    })
}

fn remove_name_line(source: &str, name: &DialogueName) -> Result<Patch, String> {
    remove_line(source, name.span.start.line)
}

pub struct GraphProposal {
    pub text: String,
    pub edits: Vec<TextEdit>,
}

fn apply_patches(
    path: &Path,
    source: &str,
    mut patches: Vec<Patch>,
) -> Result<GraphProposal, String> {
    patches.sort_by_key(|patch| (patch.range.start, patch.range.end));
    if patches
        .windows(2)
        .any(|pair| pair[0].range.end > pair[1].range.start)
    {
        return Err("Graph edits overlap authored source".into());
    }
    let index = SourcePositionIndex::new(source);
    let edits = patches
        .iter()
        .map(|patch| TextEdit {
            path: path.to_path_buf(),
            span: SourceSpan {
                start: index.position(patch.range.start),
                end: index.position(patch.range.end),
            },
            new_text: patch.text.clone(),
        })
        .collect();
    let mut result = source.to_owned();
    for patch in patches.into_iter().rev() {
        result.replace_range(patch.range, &patch.text);
    }
    Ok(GraphProposal {
        text: result,
        edits,
    })
}

/// Produce a source proposal without changing a file. The proposal is parsed again
/// and generated identities are reserved against captured project dialogue sources.
pub fn propose(
    path: &Path,
    source: &str,
    edit: GraphEdit,
    reserved: &BTreeSet<String>,
) -> Result<GraphProposal, String> {
    let parsed = parse_dialogue_source(path, source)
        .map_err(|_| "Repair dialogue syntax before editing its graph")?;
    let preview = DialoguePreview::new(Arc::new(parsed));
    let document = &preview.document;
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut patches = Vec::new();
    match edit {
        GraphEdit::AddSection { label, text } => {
            validate_label(document, &label)?;
            validate_text(&text)?;
            let id = fresh_text_id(path, document, &label, "line", reserved)
                .ok_or("Cannot allocate text identity")?;
            let separator = if source.ends_with('\n') {
                newline.to_owned()
            } else {
                newline.repeat(2)
            };
            patches.push(insert(
                source.len(),
                format!("{separator}[{label}]{newline}// @id {id}{newline}: {text} (end){newline}"),
            ));
        }
        GraphEdit::RenameSection { section, label } => {
            find_section(document, &section)?;
            if label == section {
                return Ok(GraphProposal {
                    text: source.into(),
                    edits: Vec::new(),
                });
            }
            validate_label(document, &label)?;
            for (name, _) in
                flow::occurrences(path, source).ok_or("Cannot resolve section references")?
            {
                if name.value == section {
                    patches.push(replace(source, name.span, label.clone())?);
                }
            }
        }
        GraphEdit::RemoveSection { section } => {
            let node = find_section(document, &section)?;
            if document.sections.len() == 1 {
                return Err("A dialogue must keep at least one section".into());
            }
            if document
                .external_entries
                .iter()
                .any(|entry| entry.value == section)
                || preview.routes.iter().any(|route| {
                    route.target.value == section
                        && document.sections[route.section].label.value != section
                })
            {
                return Err(
                    "Redirect incoming routes and external entries before removing this section"
                        .into(),
                );
            }
            let end = section_end(source, document, node)?;
            let mut start = offset(
                source,
                SourcePosition {
                    line: node.label.span.start.line,
                    column: 1,
                },
            )?;
            for raw in source[start..end].split_inclusive('\n') {
                let next = start + raw.len();
                let trimmed = raw.trim();
                // Preserve free-standing comments; text ID comments own removed prose.
                if !trimmed.is_empty()
                    && (!trimmed.starts_with("//")
                        || super::assists::text_ids(trimmed).next().is_some())
                {
                    patches.push(Patch {
                        range: start..next,
                        text: String::new(),
                    });
                }
                start = next;
            }
        }
        GraphEdit::EditLine { section, id, text } => {
            validate_text(&text)?;
            let node = find_section(document, &section)?;
            let line = node
                .lines
                .iter()
                .find(|line| line.text.id.value == id)
                .ok_or("Line identity no longer exists")?;
            patches.push(replace(source, line.text.span, text)?);
        }
        GraphEdit::AddChoice {
            section,
            target,
            text,
        } => {
            validate_text(&text)?;
            if !target.contains('#') {
                find_section(document, &target)?;
            } else if !super::valid_target(&target) {
                return Err("Use a valid document#entry destination".into());
            }
            let node = find_section(document, &section)?;
            let line = node
                .lines
                .last()
                .ok_or("Only a dialogue utterance can own a new choice")?;
            let id = fresh_text_id(path, document, &section, "choice", reserved)
                .ok_or("Cannot allocate text identity")?;
            if line.end {
                patches.push(terminal_patch(source, line, false)?);
            }
            let end = section_end(source, document, node)?;
            let separator = if source[..end].ends_with('\n') {
                ""
            } else {
                newline
            };
            patches.push(insert(
                end,
                format!("{separator}// @id {id}{newline}-> {text} [target:{target}]{newline}"),
            ));
        }
        GraphEdit::EditRoute {
            route,
            target,
            text,
        } => {
            if !target.contains('#') {
                find_section(document, &target)?;
            } else if !super::valid_target(&target) {
                return Err("Use a valid document#entry destination".into());
            }
            let edge = preview.routes.get(route).ok_or("Route no longer exists")?;
            patches.push(replace(source, edge.target.span, target)?);
            if let Some(text) = text {
                validate_text(&text)?;
                let DialogueRouteKind::Choice { line, choice } = edge.kind else {
                    return Err("Only a choice has editable prose".into());
                };
                let field = &document.sections[edge.section].lines[line].choices[choice].text;
                patches.push(replace(source, field.span, text)?);
            }
        }
        GraphEdit::RemoveRoute { route } => {
            let edge = preview.routes.get(route).ok_or("Route no longer exists")?;
            let node = &document.sections[edge.section];
            match edge.kind {
                DialogueRouteKind::Choice { line, choice } => {
                    let utterance = &node.lines[line];
                    let item = &utterance.choices[choice];
                    let mut lines = BTreeSet::from([item.text.id.span.start.line, item.text.span.start.line]);
                    if let Some(condition) = &item.visible { lines.insert(condition.span.start.line); }
                    if let Some(condition) = &item.enabled { lines.insert(condition.span.start.line); }
                    if let Some(reason) = &item.reason { lines.extend([reason.id.span.start.line, reason.span.start.line]); }
                    if utterance.choices.len() == 1 {
                        if let Some(fallback) = &utterance.fallback { lines.insert(fallback.span.start.line); }
                        patches.push(terminal_patch(source, utterance, true)?);
                    }
                    for line in lines { patches.push(remove_line(source, line)?); }
                }
                DialogueRouteKind::Fallback { .. } => patches.push(remove_name_line(source, &edge.target)?),
                _ => return Err("This control section requires its route. Redirect it or remove the section instead".into()),
            }
        }
    }
    let proposed = apply_patches(path, source, patches)?;
    parse_dialogue_source(path, &proposed.text).map_err(|errors| {
        errors
            .first()
            .map(|error| error.message.clone())
            .unwrap_or_else(|| "Proposed dialogue is invalid".into())
    })?;
    Ok(proposed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(source: &str, operation: GraphEdit) -> String {
        let reserved = super::super::assists::text_ids(source)
            .map(str::to_owned)
            .collect();
        propose(Path::new("scene.tdialogue"), source, operation, &reserved)
            .unwrap()
            .text
    }

    #[test]
    fn graph_edits_preserve_text_identities_comments_and_crlf() {
        let source = "@dialogue 1\r\n@document harbor\r\n[start]\r\n// @id harbor.hello\r\n: Héllo 🦆 (end)\r\n// Keep this note\r\n";
        let added = edit(
            source,
            GraphEdit::AddSection {
                label: "dock".into(),
                text: "Welcome.".into(),
            },
        );
        let connected = edit(
            &added,
            GraphEdit::AddChoice {
                section: "start".into(),
                target: "dock".into(),
                text: "Go".into(),
            },
        );
        assert!(connected.contains("Héllo 🦆\r\n// Keep this note"));
        assert!(connected.contains("// @id harbor.start.choice\r\n-> Go [target:dock]"));
        let renamed = edit(
            &connected,
            GraphEdit::RenameSection {
                section: "dock".into(),
                label: "pier".into(),
            },
        );
        assert!(renamed.contains("[target:pier]"));
        assert!(renamed.contains("// @id harbor.dock.line"));
        let revised = edit(
            &renamed,
            GraphEdit::EditRoute {
                route: 0,
                target: "pier".into(),
                text: Some("Travel".into()),
            },
        );
        assert!(revised.contains("-> Travel [target:pier]"));
        let removed = edit(&revised, GraphEdit::RemoveRoute { route: 0 });
        assert!(removed.contains(": Héllo 🦆 (end)\r\n// Keep this note"));
        let removed = edit(
            &removed,
            GraphEdit::RemoveSection {
                section: "pier".into(),
            },
        );
        assert!(!removed.contains("[pier]"));
        assert!(!removed.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn incoming_routes_and_project_ids_are_checked() {
        let source = "@dialogue 1\n@document harbor\n[start]\n// @id hello\n: Welcome\n// @id go\n-> Go [target:dock]\n[dock]\n// @id goodbye\n: Bye (end)\n";
        let reserved = BTreeSet::from(["harbor.new.line".to_owned()]);
        assert!(propose(
            Path::new("scene.tdialogue"),
            source,
            GraphEdit::RemoveSection {
                section: "dock".into()
            },
            &reserved
        )
        .is_err());
        assert!(propose(
            Path::new("scene.tdialogue"),
            source,
            GraphEdit::RenameSection {
                section: "dock".into(),
                label: "start".into()
            },
            &reserved
        )
        .is_err());
        let text = propose(
            Path::new("scene.tdialogue"),
            source,
            GraphEdit::AddSection {
                label: "new".into(),
                text: "New".into(),
            },
            &reserved,
        )
        .unwrap();
        assert!(text.text.contains("// @id harbor.new.line.2"));
    }

    #[test]
    fn choice_removal_preserves_unrelated_comments_and_owns_conditions() {
        let source = "@dialogue 1\n@context \"context\"\n[start]\n// @id hello\n: Welcome\n// @id go\n-> Go [target:dock]\n@enabled context.open\n// keep comment\n// @id reason\n@reason Try later\n@fallback dock\n[dock]\n// @id bye\n: Bye (end)\n";
        let result = edit(source, GraphEdit::RemoveRoute { route: 0 });
        assert!(result.contains(": Welcome (end)\n// keep comment"));
        assert!(!result.contains("@enabled"));
        assert!(!result.contains("@reason"));
        assert!(!result.contains("@fallback"));
    }
}
