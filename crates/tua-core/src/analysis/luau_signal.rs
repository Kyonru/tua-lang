//! Owned Signal editor facts from the adopted upstream Luau session.
//!
//! Native source-site identities and actual checked payload labels are
//! authoritative. This is a presentation/index layer, not a second type
//! checker; it never parses a legacy source or infers a language type.
use super::luau_spike::{AuthoredLines, LuauBytePosition, LuauSpan};
use crate::signal::{
    SignalGraph, SignalGraphCall, SignalGraphCallRole, SignalGraphEvent, SignalGraphParameter,
};
use crate::source_text::byte_for_position;
use crate::{
    Completion, CompletionKind, Definition, DefinitionKind, Hover, Reference, ReferenceKind,
    RenameEdit, RenameKind, RenameTarget, SourcePosition, SourceSpan, TextEdit,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauSignalParameterFact {
    pub name: String,
    #[serde(rename = "type")]
    pub type_label: String,
    #[serde(rename = "insertType", default)]
    pub insert_type: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSignalCallFact {
    pub module: PathBuf,
    pub receiver: String,
    pub method: String,
    pub event_span: LuauSpan,
    pub name_span: LuauSpan,
    pub call_span: LuauSpan,
    pub statement: LuauBytePosition,
    pub payload: Option<Vec<LuauSignalParameterFact>>,
    pub inferred_payload: Option<Vec<LuauSignalParameterFact>>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSignalEventFact {
    pub bus_id: String,
    pub bus_module: PathBuf,
    pub bus: String,
    pub name: String,
    pub event_key: String,
    pub resolved_payload: Option<Vec<LuauSignalParameterFact>>,
    pub schema_conflict: bool,
    pub calls: Vec<LuauSignalCallFact>,
}

/// Exact source-owned event-name position (including incomplete AST string
/// recovery), already associated with its resolved Signal bus by the native
/// source index. An incomplete name is a slot, never an indexed event.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSignalSlotFact {
    pub bus_id: String,
    pub module: PathBuf,
    pub span: LuauSpan,
    pub prefix: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SignalOccurrence {
    span: SourceSpan,
    // For a long-bracket literal, inserting this closing delimiter would
    // invalidate the authored source. Quoted names use the shared rename
    // validity policy (no quote, backslash or control characters).
    closing_delimiter: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Event {
    bus_id: String,
    graph: SignalGraphEvent,
    occurrences: Vec<SignalOccurrence>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Slot {
    bus_id: String,
    module: PathBuf,
    span: SourceSpan,
    prefix: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuauSignalCatalog {
    events: Vec<Event>,
    slots: Vec<Slot>,
}

fn key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

fn contains(span: SourceSpan, position: SourcePosition, include_end: bool) -> bool {
    key(span.start) <= key(position)
        && (key(position) < key(span.end) || include_end && position == span.end)
}

fn role(method: &str) -> Option<SignalGraphCallRole> {
    Some(match method {
        "declare" => SignalGraphCallRole::Declaration,
        "on" | "once" | "register" => SignalGraphCallRole::Listener,
        "emit" => SignalGraphCallRole::Emit,
        "off" | "remove" | "clear" => SignalGraphCallRole::Cleanup,
        "has" | "listeners" => SignalGraphCallRole::Query,
        _ => return None,
    })
}

fn parameters(facts: &Option<Vec<LuauSignalParameterFact>>) -> Option<Vec<SignalGraphParameter>> {
    facts.as_ref().map(|facts| {
        facts
            .iter()
            .map(|fact| SignalGraphParameter {
                name: fact.name.clone(),
                type_label: fact.type_label.clone(),
                insert_type: fact.insert_type.clone(),
            })
            .collect()
    })
}

fn declaration_rank(call: &SignalGraphCall) -> usize {
    match call.role {
        SignalGraphCallRole::Declaration => 0,
        SignalGraphCallRole::Listener if call.payload.is_some() => 1,
        SignalGraphCallRole::Listener => 2,
        SignalGraphCallRole::Emit => 3,
        SignalGraphCallRole::Cleanup | SignalGraphCallRole::Query => 4,
    }
}

fn payload_label(payload: &Option<Vec<SignalGraphParameter>>) -> String {
    payload
        .as_ref()
        .map(|payload| {
            payload
                .iter()
                .map(|parameter| format!("{}: {}", parameter.name, parameter.type_label))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

impl LuauSignalCatalog {
    /// Convert byte-exact native ownership into shared scalar coordinates.
    /// The caller only provides sources admitted by the current workspace
    /// snapshot. Unknown module IDs / invalid ranges fail closed.
    pub fn build<'a>(
        facts: &[LuauSignalEventFact],
        slots: &[LuauSignalSlotFact],
        mut source: impl FnMut(&Path) -> Option<&'a str>,
    ) -> Result<Self, String> {
        let mut sources = BTreeMap::new();
        for module in facts
            .iter()
            .flat_map(|event| {
                std::iter::once(&event.bus_module)
                    .chain(event.calls.iter().map(|call| &call.module))
            })
            .chain(slots.iter().map(|slot| &slot.module))
        {
            if !sources.contains_key(module) {
                let text = source(module).ok_or_else(|| {
                    format!("Signal fact has no admitted source: {}", module.display())
                })?;
                let mut starts = vec![0usize];
                starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
                sources.insert(module.clone(), (text, starts, AuthoredLines::new(text)));
            }
        }
        let mut result = Self::default();
        let mut seen = BTreeSet::new();
        for fact in facts {
            if fact.name.is_empty() || !seen.insert((fact.bus_id.clone(), fact.event_key.clone())) {
                return Err("Invalid or duplicate Signal event identity".into());
            }
            let mut calls = Vec::new();
            for call in &fact.calls {
                let (text, starts, lines) = &sources[&call.module];
                let span = lines
                    .span(call.event_span)
                    .ok_or("Invalid Signal event span")?;
                let name_span = lines
                    .span(call.name_span)
                    .ok_or("Invalid Signal name span")?;
                let call_span = lines
                    .span(call.call_span)
                    .ok_or("Invalid Signal call span")?;
                let statement = lines
                    .position(call.statement)
                    .ok_or("Invalid Signal statement position")?;
                if !contains(span, name_span.start, true)
                    || !contains(span, name_span.end, true)
                    || name_span.start == name_span.end
                    || !contains(call_span, span.start, true)
                    || !contains(call_span, span.end, true)
                    || key(statement) > key(call_span.start)
                {
                    return Err("Invalid nested Signal source spans".into());
                }
                let begin =
                    starts[call.event_span.start.0 as usize] + call.event_span.start.1 as usize;
                let end = starts[call.event_span.end.0 as usize] + call.event_span.end.1 as usize;
                let raw = text
                    .get(begin..end)
                    .ok_or("Invalid authored Signal literal")?;
                let closing_delimiter = raw.strip_prefix('[').and_then(|raw| {
                    let opening = raw.find('[')?;
                    raw.get(..opening)
                        .filter(|eqs| eqs.chars().all(|c| c == '='))?;
                    Some(format!("]{}]", &raw[..opening]))
                });
                let insertion_position = SourcePosition {
                    line: statement.line,
                    column: 1,
                };
                let indentation = text
                    .get(starts[statement.line - 1]..)
                    .unwrap_or_default()
                    .chars()
                    .take_while(|character| {
                        character.is_whitespace() && !matches!(character, '\r' | '\n')
                    })
                    .collect();
                calls.push((
                    SignalGraphCall {
                        path: call.module.clone(),
                        event: fact.name.clone(),
                        receiver: call.receiver.clone(),
                        method: call.method.clone(),
                        role: role(&call.method).ok_or("Unknown Signal event method")?,
                        span,
                        call_span,
                        insertion_position,
                        indentation,
                        payload: parameters(&call.payload),
                        inferred_emit_payload: parameters(&call.inferred_payload),
                    },
                    SignalOccurrence {
                        span: name_span,
                        closing_delimiter,
                    },
                ));
            }
            calls.sort_by_key(|(call, _)| {
                (call.path.clone(), key(call.span.start), key(call.span.end))
            });
            let (calls, occurrences) = calls.into_iter().unzip();
            result.events.push(Event {
                bus_id: fact.bus_id.clone(),
                occurrences,
                graph: SignalGraphEvent {
                    id: format!("{}#{}", fact.bus_id, fact.event_key),
                    name: fact.name.clone(),
                    bus: fact.bus.clone(),
                    bus_path: fact.bus_module.clone(),
                    resolved_payload: parameters(&fact.resolved_payload),
                    schema_conflict: fact.schema_conflict,
                    adopted: true,
                    event_literal: Some(fact.event_key.clone()),
                    calls,
                },
            });
        }
        result
            .events
            .sort_by(|left, right| left.graph.id.cmp(&right.graph.id));
        for fact in slots {
            let (_, _, lines) = &sources[&fact.module];
            result.slots.push(Slot {
                bus_id: fact.bus_id.clone(),
                module: fact.module.clone(),
                span: lines
                    .span(fact.span)
                    .ok_or("Invalid Signal completion slot")?,
                prefix: fact.prefix.clone(),
            });
        }
        Ok(result)
    }

    /// Local API/MCP source-linked facts may not disclose event declarations
    /// belonging to a configured external library or another workspace.
    pub fn within(&self, root: &Path) -> Self {
        Self {
            events: self
                .events
                .iter()
                .filter(|event| {
                    event.graph.bus_path.starts_with(root)
                        && event
                            .graph
                            .calls
                            .iter()
                            .all(|call| call.path.starts_with(root))
                })
                .cloned()
                .collect(),
            slots: self
                .slots
                .iter()
                .filter(|slot| slot.module.starts_with(root))
                .cloned()
                .collect(),
        }
    }

    pub fn graph(&self) -> SignalGraph {
        SignalGraph {
            events: self
                .events
                .iter()
                .map(|event| event.graph.clone())
                .collect(),
        }
    }

    fn occurrence(&self, path: &Path, position: SourcePosition) -> Option<(&Event, usize)> {
        self.events.iter().find_map(|event| {
            event
                .graph
                .calls
                .iter()
                .position(|call| call.path == path && contains(call.span, position, false))
                .map(|index| (event, index))
        })
    }

    pub fn hover(&self, path: &Path, position: SourcePosition) -> Option<Hover> {
        let (event, index) = self.occurrence(path, position)?;
        let graph = &event.graph;
        let count = |role| graph.calls.iter().filter(|call| call.role == role).count();
        Some(Hover {
            is_markdown: false,
            contents: format!(
                "SignalBus event \"{}\"({})",
                graph.name,
                payload_label(&graph.resolved_payload)
            ),
            span: Some(event.occurrences[index].span),
            documentation: Some(format!(
                "Bus: `{}`. {} declarations, {} listeners, {} emits.",
                graph.bus,
                count(SignalGraphCallRole::Declaration),
                count(SignalGraphCallRole::Listener),
                count(SignalGraphCallRole::Emit)
            )),
            context: Vec::new(),
        })
    }

    pub fn definitions(&self, path: &Path, position: SourcePosition) -> Option<Vec<Definition>> {
        let (event, index) = self.occurrence(path, position)?;
        let calls = &event.graph.calls;
        let collect = |role| {
            calls
                .iter()
                .enumerate()
                .filter_map(move |(index, call)| (call.role == role).then_some(index))
                .collect::<Vec<_>>()
        };
        let mut targets = collect(SignalGraphCallRole::Declaration);
        if targets.is_empty() {
            targets = collect(if calls[index].role == SignalGraphCallRole::Emit {
                SignalGraphCallRole::Listener
            } else {
                SignalGraphCallRole::Emit
            });
        }
        if targets.is_empty() {
            targets.extend(
                calls
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, call)| declaration_rank(call))
                    .map(|(index, _)| index),
            );
        }
        Some(
            targets
                .into_iter()
                .map(|index| Definition {
                    path: calls[index].path.clone(),
                    span: event.occurrences[index].span,
                    kind: DefinitionKind::SignalEvent,
                })
                .collect(),
        )
    }

    pub fn references(
        &self,
        path: &Path,
        position: SourcePosition,
        include_declaration: bool,
    ) -> Option<Vec<Reference>> {
        let (event, _) = self.occurrence(path, position)?;
        let definition = event
            .graph
            .calls
            .iter()
            .enumerate()
            .min_by_key(|(_, call)| declaration_rank(call))
            .map(|(index, _)| index);
        Some(
            event
                .graph
                .calls
                .iter()
                .enumerate()
                .filter(|(index, _)| include_declaration || Some(*index) != definition)
                .map(|(index, call)| Reference {
                    path: call.path.clone(),
                    span: event.occurrences[index].span,
                    kind: ReferenceKind::SignalEvent,
                })
                .collect(),
        )
    }

    pub fn prepare_rename(&self, path: &Path, position: SourcePosition) -> Option<RenameTarget> {
        let (event, index) = self.occurrence(path, position)?;
        Some(RenameTarget {
            path: path.to_owned(),
            span: event.occurrences[index].span,
            placeholder: event.graph.name.clone(),
            kind: RenameKind::SignalEvent,
        })
    }

    pub fn rename(
        &self,
        path: &Path,
        position: SourcePosition,
        new_name: &str,
    ) -> Option<RenameEdit> {
        let (event, _) = self.occurrence(path, position)?;
        if !crate::signal::is_valid_event_name(new_name)
            || event.occurrences.iter().any(|occurrence| {
                occurrence
                    .closing_delimiter
                    .as_ref()
                    .is_some_and(|delimiter| new_name.contains(delimiter))
            })
        {
            return None;
        }
        Some(RenameEdit {
            edits: event
                .graph
                .calls
                .iter()
                .zip(&event.occurrences)
                .map(|(call, occurrence)| TextEdit {
                    path: call.path.clone(),
                    span: occurrence.span,
                    new_text: new_name.to_owned(),
                })
                .collect(),
        })
    }

    pub fn completions(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        let (bus_id, prefix) = if let Some(slot) = self
            .slots
            .iter()
            .find(|slot| slot.module == path && contains(slot.span, position, true))
        {
            (&slot.bus_id, slot.prefix.clone())
        } else {
            let (event, index) = self.occurrence(path, position)?;
            let span = event.occurrences[index].span;
            if !contains(span, position, true) {
                return None;
            }
            let start = byte_for_position(source, span.start)?;
            let end = byte_for_position(source, position)?;
            (&event.bus_id, source.get(start..end)?.to_owned())
        };
        let mut candidates = self
            .events
            .iter()
            .flat_map(|event| event.graph.calls.iter().map(move |call| (event, call)))
            .filter(|(_, call)| call.path != path || !contains(call.span, position, true))
            .collect::<Vec<_>>();
        candidates.sort_by_key(|(event, call)| {
            (
                event.bus_id != *bus_id,
                call.path != path,
                declaration_rank(call),
                call.span.start.line.abs_diff(position.line),
                std::cmp::Reverse(event.graph.calls.len()),
                event.graph.name.clone(),
            )
        });
        let items = |filter: &str, filter_text: Option<String>| {
            let mut seen = BTreeSet::new();
            candidates
                .iter()
                .filter(|(event, _)| {
                    crate::signal::is_valid_event_name(&event.graph.name)
                        && event
                            .graph
                            .name
                            .to_lowercase()
                            .starts_with(&filter.to_lowercase())
                        && seen.insert(event.graph.name.clone())
                })
                .map(|(event, _)| Completion {
                    label: event.graph.name.clone(),
                    kind: CompletionKind::Value,
                    detail: Some("SignalBus event".into()),
                    documentation: Some(format!(
                        "SignalBus event \"{}\"({})",
                        event.graph.name,
                        payload_label(&event.graph.resolved_payload)
                    )),
                    deprecation: None,
                    insert_text: None,
                    filter_text: filter_text.clone(),
                    is_snippet: false,
                    module_path: None,
                    source_module: None,
                    additional_text_edits: Vec::new(),
                })
                .collect::<Vec<_>>()
        };
        let mut result = items(&prefix, None);
        if result.is_empty() && !prefix.is_empty() {
            result = items("", Some(prefix));
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: usize, end: usize) -> LuauSpan {
        LuauSpan {
            start: LuauBytePosition(0, start as u32),
            end: LuauBytePosition(0, end as u32),
        }
    }

    fn call(
        module: &str,
        source: &str,
        name: &str,
        method: &str,
        receiver: &str,
    ) -> LuauSignalCallFact {
        let start = source.find(&format!("\"{name}\"")).unwrap();
        LuauSignalCallFact {
            module: PathBuf::from(module),
            receiver: receiver.into(),
            method: method.into(),
            event_span: span(start, start + name.len() + 2),
            name_span: span(start + 1, start + name.len() + 1),
            call_span: span(0, source.len()),
            statement: LuauBytePosition(0, 0),
            payload: None,
            inferred_payload: None,
        }
    }

    #[test]
    fn adopted_signal_graph_navigation_and_rename_use_owned_bus_identity() {
        let emitter = "bus:emit(\"hit💥\", 12)";
        let declaration = "shared:declare(\"hit💥\", function(amount: number) end)";
        let other = "other:emit(\"hit💥\", false)";
        let sources = BTreeMap::from([
            (PathBuf::from("main.tua"), emitter),
            (PathBuf::from("schema.luau"), declaration),
            (PathBuf::from("other.tua"), other),
        ]);
        let payload = Some(vec![LuauSignalParameterFact {
            name: "amount".into(),
            type_label: "number".into(),
            insert_type: Some("number".into()),
        }]);
        let catalog = LuauSignalCatalog::build(
            &[
                LuauSignalEventFact {
                    bus_id: "schema.luau#0".into(),
                    bus_module: "schema.luau".into(),
                    bus: "shared".into(),
                    name: "hit💥".into(),
                    event_key: r#""hit\240\159\146\165""#.into(),
                    resolved_payload: payload.clone(),
                    schema_conflict: false,
                    calls: vec![
                        call("main.tua", emitter, "hit💥", "emit", "bus"),
                        LuauSignalCallFact {
                            payload,
                            ..call("schema.luau", declaration, "hit💥", "declare", "shared")
                        },
                    ],
                },
                LuauSignalEventFact {
                    bus_id: "other.tua#0".into(),
                    bus_module: "other.tua".into(),
                    bus: "other".into(),
                    name: "hit💥".into(),
                    event_key: r#""hit\240\159\146\165""#.into(),
                    resolved_payload: None,
                    schema_conflict: false,
                    calls: vec![call("other.tua", other, "hit💥", "emit", "other")],
                },
            ],
            &[],
            |path| sources.get(path).copied(),
        )
        .unwrap();
        let path = Path::new("main.tua");
        let position = SourcePosition {
            line: 1,
            column: 12,
        };
        assert_eq!(catalog.graph().events.len(), 2);
        let hover = catalog.hover(path, position).unwrap();
        assert_eq!(hover.contents, "SignalBus event \"hit💥\"(amount: number)");
        let definitions = catalog.definitions(path, position).unwrap();
        assert_eq!(definitions.len(), 1);
        assert_eq!(definitions[0].path, Path::new("schema.luau"));
        let refs = catalog.references(path, position, false).unwrap();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].path, path);
        let rename = catalog.rename(path, position, "player.hit").unwrap();
        assert_eq!(rename.edits.len(), 2);
        assert!(!rename
            .edits
            .iter()
            .any(|edit| edit.path == Path::new("other.tua")));
        let span = rename.edits[0].span;
        assert_eq!(span.end.column - span.start.column, 4); // UTF-8 converted to scalar positions
        assert!(catalog.rename(path, position, "bad\"name").is_none());
    }

    #[test]
    fn adopted_signal_completion_slots_rank_bus_and_reject_unowned_source() {
        let a = "bus:emit(\"player.hit\")";
        let b = "other:on(\"player.move\", function() end)";
        let incomplete = "bus:emit(\"pla";
        let make =
            |module: &str, name: &str, source: &str, method: &str, receiver: &str, bus_id: &str| {
                LuauSignalEventFact {
                    bus_id: bus_id.into(),
                    bus_module: module.into(),
                    bus: receiver.into(),
                    name: name.into(),
                    event_key: format!("\"{name}\""),
                    resolved_payload: None,
                    schema_conflict: false,
                    calls: vec![call(module, source, name, method, receiver)],
                }
            };
        let facts = [
            make("a.tua", "player.hit", a, "emit", "bus", "a.tua#0"),
            make("b.tua", "player.move", b, "on", "other", "b.tua#0"),
        ];
        let slots = [LuauSignalSlotFact {
            bus_id: "a.tua#0".into(),
            module: "main.tua".into(),
            span: span(incomplete.len() - 3, incomplete.len()),
            prefix: "pla".into(),
        }];
        let sources = BTreeMap::from([
            (PathBuf::from("a.tua"), a),
            (PathBuf::from("b.tua"), b),
            (PathBuf::from("main.tua"), incomplete),
        ]);
        let catalog =
            LuauSignalCatalog::build(&facts, &slots, |path| sources.get(path).copied()).unwrap();
        let values = catalog
            .completions(
                Path::new("main.tua"),
                incomplete,
                SourcePosition {
                    line: 1,
                    column: incomplete.len() + 1,
                },
            )
            .unwrap();
        assert_eq!(
            values
                .iter()
                .map(|value| value.label.as_str())
                .collect::<Vec<_>>(),
            vec!["player.hit", "player.move"]
        );
        assert!(
            LuauSignalCatalog::build(&facts, &slots, |path| (path == Path::new("a.tua"))
                .then_some(a))
            .is_err()
        );
    }
}
