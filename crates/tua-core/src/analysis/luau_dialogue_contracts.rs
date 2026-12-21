//! Source-owned Dialogue editor contracts from the actual checked upstream
//! registry TypeIds. The independent authoring grammar provides the token
//! ranges; no game Lua is interpreted or passed through a legacy resolver.

use super::luau_spike::LuauSpan;
use crate::dialogue_asset::{self, contracts, flow, paths, placeholders};
use crate::{
    Completion, CompletionKind, Definition, DefinitionKind, Hover, Reference, ReferenceKind,
    RenameEdit, RenameKind, RenameTarget, SourcePosition, SourceSpan, TextEdit, VfsSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_FIELDS: usize = 8192;
const MAX_REGISTRIES: usize = 128;
const MAX_TYPE_BYTES: usize = 4096;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauDialogueField {
    pub path: String,
    #[serde(rename = "type")]
    pub type_label: String,
    pub optional: bool,
    pub scalar: bool,
    pub origin: Option<LuauDialogueOrigin>,
}

impl LuauDialogueField {
    fn display(&self) -> String {
        format!(
            "{}{}",
            self.type_label,
            if self.optional { "?" } else { "" }
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauDialoguePayload {
    #[serde(rename = "type")]
    pub type_label: String,
    pub fields: Vec<LuauDialogueField>,
    pub origin: Option<LuauDialogueOrigin>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauDialogueOrigin {
    pub module: PathBuf,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauDialogueExpression {
    #[serde(rename = "type")]
    pub type_label: String,
    pub origin: Option<LuauDialogueOrigin>,
    pub portrait: Option<String>,
    pub animation: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauDialogueSpeechProfile {
    pub compatible: bool,
    pub sample_set: Option<String>,
    pub cadence: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauDialogueCharacter {
    #[serde(rename = "type")]
    pub type_label: String,
    pub origin: Option<LuauDialogueOrigin>,
    pub name: Option<String>,
    pub name_key: Option<String>,
    pub portrait: Option<String>,
    pub font: Option<String>,
    pub color: Option<String>,
    pub color_origin: Option<LuauDialogueOrigin>,
    pub color_table_origin: Option<LuauDialogueOrigin>,
    pub expressions: BTreeMap<String, LuauDialogueExpression>,
    #[serde(default)]
    pub speech_profile: Option<LuauDialogueSpeechProfile>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauDialogueContracts {
    pub context_fields: Vec<LuauDialogueField>,
    pub events: BTreeMap<String, LuauDialoguePayload>,
    pub actions: BTreeMap<String, LuauDialoguePayload>,
    pub origins: BTreeMap<String, LuauDialogueOrigin>,
    #[serde(default)]
    pub characters: BTreeMap<String, LuauDialogueCharacter>,
}

fn inside(span: SourceSpan, position: SourcePosition) -> bool {
    (span.start.line, span.start.column) <= (position.line, position.column)
        && (position.line, position.column) <= (span.end.line, span.end.column)
}

fn completion(label: String, kind: CompletionKind, detail: String) -> Completion {
    Completion {
        label,
        kind,
        detail: Some(detail),
        documentation: None,
        deprecation: None,
        insert_text: None,
        filter_text: None,
        is_snippet: false,
        module_path: None,
        source_module: None,
        additional_text_edits: Vec::new(),
    }
}

fn hover(token: &str, detail: &str, span: SourceSpan, context: &str) -> Hover {
    Hover {
        is_markdown: false,
        contents: format!("{token}: {detail}"),
        span: Some(span),
        documentation: None,
        context: vec![context.into()],
    }
}

// The indented code block keeps authored strings literal in Markdown hovers.
fn hover_literal(text: &str) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let mut excerpt: String = chars.by_ref().take(240).collect();
    if chars.next().is_some() {
        excerpt.push('…');
    }
    excerpt
}

fn valid_fields(fields: &[LuauDialogueField]) -> bool {
    if fields.len() > MAX_FIELDS {
        return false;
    }
    let mut seen = BTreeSet::new();
    fields.iter().all(|field| {
        !field.path.is_empty()
            && field.path.len() <= 4096
            && field.path.split('.').count() <= 32
            && !field.type_label.is_empty()
            && field.type_label.len() <= MAX_TYPE_BYTES
            && seen.insert(field.path.as_str())
    })
}

impl LuauDialogueContracts {
    /// Facts must refer to the exact retained snapshot and bounded trusted
    /// registry declaration origins. The wire contains no native handles.
    pub fn validate(&self, snapshot: &VfsSnapshot, admitted: impl Fn(&Path) -> bool) -> bool {
        if !valid_fields(&self.context_fields)
            || self.events.len() > MAX_REGISTRIES
            || self.actions.len() > MAX_REGISTRIES
            || self.origins.len() > 3
        {
            return false;
        }
        let mut fields = self.context_fields.len();
        for (name, payload) in self.events.iter().chain(self.actions.iter()) {
            fields += payload.fields.len();
            if name.is_empty()
                || name.len() > 256
                || payload.type_label.is_empty()
                || payload.type_label.len() > MAX_TYPE_BYTES
                || !valid_fields(&payload.fields)
                || fields > 131_072
            {
                return false;
            }
        }
        let valid_origin = |origin: &LuauDialogueOrigin| {
            admitted(&origin.module)
                && snapshot
                    .source(&origin.module)
                    .and_then(|text| origin.span.to_source_span(text))
                    .is_some()
        };
        let valid_name = |name: &str| !name.is_empty() && name.len() <= 256;
        let valid_type = |label: &str| !label.is_empty() && label.len() <= MAX_TYPE_BYTES;
        let valid_value = |value: &Option<String>| {
            value
                .as_ref()
                .is_none_or(|value| value.len() <= MAX_TYPE_BYTES)
        };
        if self.context_fields.iter().any(|field| {
            field
                .origin
                .as_ref()
                .is_some_and(|origin| !valid_origin(origin))
        }) || self
            .events
            .values()
            .chain(self.actions.values())
            .any(|payload| {
                payload
                    .origin
                    .as_ref()
                    .is_some_and(|origin| !valid_origin(origin))
                    || payload.fields.iter().any(|field| {
                        field
                            .origin
                            .as_ref()
                            .is_some_and(|origin| !valid_origin(origin))
                    })
            })
        {
            return false;
        }
        self.origins.iter().all(|(kind, origin)| {
            matches!(kind.as_str(), "context" | "events" | "actions") && valid_origin(origin)
        }) && self.characters.len() <= MAX_REGISTRIES
            && self.characters.iter().all(|(name, character)| {
                valid_name(name)
                    && valid_type(&character.type_label)
                    && character.origin.as_ref().is_none_or(&valid_origin)
                    && valid_value(&character.name)
                    && valid_value(&character.name_key)
                    && valid_value(&character.portrait)
                    && valid_value(&character.font)
                    && valid_value(&character.color)
                    && character.color_origin.as_ref().is_none_or(&valid_origin)
                    && character
                        .color_table_origin
                        .as_ref()
                        .is_none_or(&valid_origin)
                    && character.speech_profile.as_ref().is_none_or(|profile| {
                        valid_value(&profile.sample_set) && valid_value(&profile.cadence)
                    })
                    && character.expressions.len() <= MAX_REGISTRIES
                    && character.expressions.iter().all(|(name, expression)| {
                        valid_name(name)
                            && valid_type(&expression.type_label)
                            && expression.origin.as_ref().is_none_or(&valid_origin)
                            && valid_value(&expression.portrait)
                            && valid_value(&expression.animation)
                    })
            })
    }

    /// Compose actual separately checked header registry facts for an
    /// unfinished DSL document; never fabricate a schema from partial text.
    pub fn merge(&mut self, other: Self) -> Result<(), String> {
        if !other.context_fields.is_empty() {
            if !self.context_fields.is_empty() && self.context_fields != other.context_fields {
                return Err("Conflicting Dialogue context contract origins".into());
            }
            self.context_fields = other.context_fields;
        }
        if !other.events.is_empty() {
            if !self.events.is_empty() && self.events != other.events {
                return Err("Conflicting Dialogue event contract origins".into());
            }
            self.events = other.events;
        }
        if !other.actions.is_empty() {
            if !self.actions.is_empty() && self.actions != other.actions {
                return Err("Conflicting Dialogue action contract origins".into());
            }
            self.actions = other.actions;
        }
        for (kind, origin) in other.origins {
            if self
                .origins
                .get(&kind)
                .is_some_and(|previous| previous != &origin)
            {
                return Err(format!("Conflicting Dialogue {kind} registry origin"));
            }
            self.origins.insert(kind, origin);
        }
        Ok(())
    }

    fn context_field(&self, path: &str) -> Option<&LuauDialogueField> {
        self.context_fields.iter().find(|field| field.path == path)
    }

    fn origin<'a>(
        &self,
        kind: &str,
        source: impl FnOnce(&Path) -> Option<&'a str>,
    ) -> Option<Definition> {
        let origin = self.origins.get(kind)?;
        let text = source(&origin.module)?;
        Some(Definition {
            path: origin.module.clone(),
            span: origin.span.to_source_span(text)?,
            kind: DefinitionKind::TableField,
        })
    }

    fn payloads(
        &self,
        source: &str,
        position: SourcePosition,
    ) -> (&str, &BTreeMap<String, LuauDialoguePayload>) {
        if source
            .lines()
            .nth(position.line.saturating_sub(1))
            .is_some_and(|line| line.trim_start().starts_with("@action"))
        {
            ("actions", &self.actions)
        } else {
            ("events", &self.events)
        }
    }

    pub fn completions(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        if let Some(name) = flow::name_at(source, position) {
            let prefix: String = name
                .value
                .chars()
                .take(position.column - name.span.start.column)
                .collect();
            let labels = flow::labels(source);
            let mut counts = BTreeMap::new();
            for label in &labels {
                *counts.entry(label.value.as_str()).or_insert(0) += 1;
            }
            return Some(
                labels
                    .iter()
                    .filter(|label| {
                        label.value.starts_with(&prefix) && counts[label.value.as_str()] == 1
                    })
                    .map(|label| {
                        completion(
                            label.value.clone(),
                            CompletionKind::Value,
                            "dialogue label".into(),
                        )
                    })
                    .collect(),
            );
        }
        if let Some(name) = placeholders::name_at(source, position) {
            let prefix: String = name
                .value
                .chars()
                .take(position.column - name.span.start.column)
                .collect();
            let bindings = dialogue_asset::binding_declarations(path, source)?;
            return Some(
                bindings
                    .into_iter()
                    .filter(|binding| binding.name.value.starts_with(&prefix))
                    .filter_map(|binding| {
                        let field = self.context_field(&binding.path.value)?;
                        if !field.scalar {
                            return None;
                        }
                        Some(completion(
                            binding.name.value,
                            CompletionKind::Field,
                            format!("{} — {}", field.display(), binding.path.value),
                        ))
                    })
                    .collect(),
            );
        }
        if let Some((name, field, token, span)) = contracts::token_at(source, position) {
            let prefix: String = token
                .chars()
                .take(position.column - span.start.column)
                .collect();
            let (_, payloads) = self.payloads(source, position);
            if field {
                let payload = payloads.get(&name)?;
                return Some(
                    payload
                        .fields
                        .iter()
                        .filter(|field| {
                            !field.path.contains('.') && field.path.starts_with(&prefix)
                        })
                        .map(|field| {
                            completion(field.path.clone(), CompletionKind::Field, field.display())
                        })
                        .collect(),
                );
            }
            return Some(
                payloads
                    .iter()
                    .filter(|(name, _)| name.starts_with(&prefix))
                    .map(|(name, payload)| {
                        completion(
                            name.clone(),
                            CompletionKind::Field,
                            payload.type_label.clone(),
                        )
                    })
                    .collect(),
            );
        }
        if let Some((token, _)) = paths::token_at(source, position, true) {
            let (parent, prefix) = token.rsplit_once('.')?;
            let parent = format!("{parent}.");
            return Some(
                self.context_fields
                    .iter()
                    .filter_map(|field| {
                        let leaf = field.path.strip_prefix(&parent)?;
                        (!leaf.contains('.') && leaf.starts_with(prefix)).then(|| {
                            completion(leaf.into(), CompletionKind::Field, field.display())
                        })
                    })
                    .collect(),
            );
        }
        None
    }

    pub fn hover(&self, path: &Path, source: &str, position: SourcePosition) -> Option<Hover> {
        if let Some(name) = flow::name_at(source, position) {
            let mut labels = flow::labels(source)
                .into_iter()
                .filter(|label| label.value == name.value);
            let label = labels.next()?;
            if labels.next().is_some() {
                return None;
            }
            let mut value = hover(
                "dialogue label",
                &name.value,
                name.span,
                &format!("Defined on line {}", label.span.start.line),
            );
            if let Some(section) = dialogue_asset::parse_dialogue_source(path, source)
                .ok()
                .and_then(|document| {
                    document
                        .sections
                        .into_iter()
                        .find(|section| section.label.value == name.value)
                })
            {
                if let Some(line) = section.lines.first() {
                    let speaker = line
                        .speaker
                        .as_ref()
                        .map_or("", |speaker| speaker.value.as_str());
                    let excerpt = hover_literal(&line.text.value);
                    value.documentation = Some(if speaker.is_empty() {
                        format!("Opening line\n\n    {excerpt}")
                    } else {
                        format!("Opening line\n\n    {speaker}: {excerpt}")
                    });
                } else if let Some(wait) = section.wait {
                    value.context.push(format!(
                        "Wait {} seconds; destination: {}",
                        wait.duration, wait.target.value
                    ));
                } else if let Some(action) = section.action {
                    value.context.push(format!("Action: {}", action.name.value));
                } else if section.branch.is_some() {
                    value.context.push("Conditional branch".into());
                }
            }
            return Some(value);
        }
        if let Some(name) = placeholders::name_at(source, position) {
            let binding = dialogue_asset::binding_declarations(path, source)?
                .into_iter()
                .find(|binding| binding.name.value == name.value)?;
            let field = self.context_field(&binding.path.value)?;
            if !field.scalar {
                return None;
            }
            return Some(hover(
                &name.value,
                &field.display(),
                name.span,
                &format!("Bound from {}", binding.path.value),
            ));
        }
        if let Some((name, field, token, span)) = contracts::token_at(source, position) {
            let (_, payloads) = self.payloads(source, position);
            let payload = payloads.get(&name)?;
            let detail = if field {
                payload
                    .fields
                    .iter()
                    .find(|field| field.path == token)?
                    .display()
            } else {
                payload.type_label.clone()
            };
            return Some(hover(
                &token,
                &detail,
                span,
                "Declared dialogue contract; payload captured at player construction",
            ));
        }
        if let Some((token, span)) = paths::token_at(source, position, false) {
            let field = self.context_field(&token)?;
            return Some(hover(
                &token,
                &field.display(),
                span,
                "Read-only dialogue binding; refreshed explicitly by the host",
            ));
        }
        None
    }

    pub fn definition<'a>(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        target_source: impl FnOnce(&Path) -> Option<&'a str>,
    ) -> Option<Definition> {
        if let Some(name) = flow::name_at(source, position) {
            let mut labels = flow::labels(source)
                .into_iter()
                .filter(|label| label.value == name.value);
            let label = labels.next()?;
            if labels.next().is_some() {
                return None;
            }
            return Some(Definition {
                path: path.to_path_buf(),
                span: label.span,
                kind: DefinitionKind::Local,
            });
        }
        if let Some(name) = placeholders::name_at(source, position) {
            let binding = dialogue_asset::binding_declarations(path, source)?
                .into_iter()
                .find(|binding| binding.name.value == name.value)?;
            return Some(Definition {
                path: path.to_path_buf(),
                span: binding.name.span,
                kind: DefinitionKind::Local,
            });
        }
        self.hover(path, source, position)?;
        if let Some((name, field, token, _)) = contracts::token_at(source, position) {
            let (kind, payloads) = self.payloads(source, position);
            let payload = payloads.get(&name)?;
            let exact = if field {
                payload
                    .fields
                    .iter()
                    .find(|field| field.path == token)?
                    .origin
                    .as_ref()
            } else {
                payload.origin.as_ref()
            };
            if let Some(origin) = exact {
                let text = target_source(&origin.module)?;
                return Some(Definition {
                    path: origin.module.clone(),
                    span: origin.span.to_source_span(text)?,
                    kind: DefinitionKind::TableField,
                });
            }
            return self.origin(kind, target_source);
        }
        if let Some((token, _)) = paths::token_at(source, position, false) {
            if let Some(origin) = self.context_field(&token)?.origin.as_ref() {
                let text = target_source(&origin.module)?;
                return Some(Definition {
                    path: origin.module.clone(),
                    span: origin.span.to_source_span(text)?,
                    kind: DefinitionKind::TableField,
                });
            }
            return self.origin("context", target_source);
        }
        None
    }
}

#[derive(Debug, Default)]
pub(super) struct DialogueVoiceIndex {
    revision: Option<u64>,
    source_roots: Vec<PathBuf>,
    files: BTreeMap<PathBuf, (crate::VfsSourceVersion, Vec<dialogue_asset::DialogueName>)>,
    current: std::sync::Arc<Vec<(PathBuf, dialogue_asset::DialogueName)>>,
}

impl DialogueVoiceIndex {
    pub(super) fn synchronize(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &crate::ProjectWorkspace,
        modules: &crate::module_path_index::ModulePathIndex,
    ) -> Result<std::sync::Arc<Vec<(PathBuf, dialogue_asset::DialogueName)>>, String> {
        if self.revision == Some(revision) && self.source_roots == workspace.source_roots() {
            return Ok(std::sync::Arc::clone(&self.current));
        }
        let files = snapshot
            .files()
            .filter(|file| {
                file.kind() == crate::VfsSourceKind::Dialogue
                    && modules.luau_workspace_root(file.path()) == Some(workspace.root())
                    && !workspace.is_ignored(file.path())
                    && workspace
                        .source_roots()
                        .iter()
                        .any(|root| file.path().starts_with(root))
            })
            .collect::<Vec<_>>();
        if files.len() > 4096 {
            return Err("Dialogue voice index source count exceeds bound".into());
        }
        let paths = files
            .iter()
            .map(|file| file.path())
            .collect::<BTreeSet<_>>();
        self.files.retain(|path, _| paths.contains(path.as_path()));
        for file in files {
            if self
                .files
                .get(file.path())
                .is_some_and(|(version, _)| *version == file.version())
            {
                continue;
            }
            let cues = if dialogue_asset::parse_dialogue_source(file.path(), file.source()).is_ok()
            {
                dialogue_asset::voice::cues(file.source())
            } else {
                Vec::new()
            };
            self.files
                .insert(file.path().to_path_buf(), (file.version(), cues));
        }
        let count: usize = self.files.values().map(|(_, cues)| cues.len()).sum();
        if count > 131_072 {
            return Err("Dialogue voice cue index exceeds its static bound".into());
        }
        self.current = std::sync::Arc::new(
            self.files
                .iter()
                .flat_map(|(path, (_, cues))| cues.iter().cloned().map(|cue| (path.clone(), cue)))
                .collect(),
        );
        self.revision = Some(revision);
        self.source_roots = workspace.source_roots().to_vec();
        Ok(std::sync::Arc::clone(&self.current))
    }
}

/// A bounded page of checked project casts. Module and member identities are
/// the same ones used by authored @characters imports.
#[derive(Clone, Debug, Serialize)]
pub struct LuauDialogueCast {
    pub module: String,
    pub alias: Option<String>,
    pub characters: BTreeMap<String, LuauDialogueCharacter>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauDialogueCastPage {
    pub casts: Vec<LuauDialogueCast>,
    pub total: usize,
    pub scanned: usize,
    pub next_offset: Option<usize>,
    pub unavailable: usize,
}

pub struct LuauDialogueCastQuery<'a> {
    pub offset: usize,
    /// An exact authored module for import validation. None scans the project.
    pub module: Option<&'a str>,
}

#[derive(Clone, Debug, Default)]
pub struct LuauDialogueEditorFacts {
    pub contracts: LuauDialogueContracts,
    pub characters: BTreeMap<String, BTreeMap<String, LuauDialogueCharacter>>,
    pub imports: BTreeMap<String, PathBuf>,
    pub voice_cues: std::sync::Arc<Vec<(PathBuf, dialogue_asset::DialogueName)>>,
}

impl LuauDialogueEditorFacts {
    pub fn completions(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
    ) -> Vec<Completion> {
        if let Some(cue) = dialogue_asset::voice::cue_at(source, position, true) {
            let names = self
                .voice_cues
                .iter()
                .map(|(_, occurrence)| &occurrence.value)
                .filter(|name| name.starts_with(&cue.value))
                .collect::<BTreeSet<_>>();
            return names
                .into_iter()
                .map(|name| {
                    let mut item = completion(
                        name.clone(),
                        CompletionKind::Value,
                        "Authored voice cue; audio availability is host-defined".into(),
                    );
                    let quoted = serde_json::to_string(name).expect("JSON string serialization");
                    item.insert_text = Some(quoted[1..quoted.len() - 1].to_owned());
                    item
                })
                .collect();
        }
        if let Some(items) = dialogue_asset::editor::rich_completion(source, position) {
            return items;
        }
        if let Some(items) = self.contracts.completions(path, source, position) {
            return items;
        }
        if let Some(target) = dialogue_asset::expressions::target_at(path, source, position) {
            let Some(character) = self
                .characters
                .get(&target.import.alias.value)
                .and_then(|row| row.get(&target.character))
            else {
                return Vec::new();
            };
            let prefix: String = target
                .name
                .value
                .chars()
                .take(
                    position
                        .column
                        .saturating_sub(target.name.span.start.column),
                )
                .collect();
            return character
                .expressions
                .iter()
                .filter(|(name, _)| name.starts_with(&prefix))
                .map(|(name, expression)| {
                    let mut value = completion(
                        name.clone(),
                        CompletionKind::Field,
                        format!("expression: {}", expression.type_label),
                    );
                    value.module_path = self.imports.get(&target.import.alias.value).cloned();
                    value.source_module = Some(target.import.module.value.clone());
                    value
                })
                .collect();
        }
        let Some((token, _)) = dialogue_asset::speaker_token(source, position, true) else {
            return Vec::new();
        };
        let Some((alias, prefix)) = token.split_once('.') else {
            return Vec::new();
        };
        let Some(characters) = self.characters.get(alias) else {
            return Vec::new();
        };
        let literal = dialogue_asset::character_imports(source)
            .into_iter()
            .find(|import| import.alias.value == alias)
            .map(|import| import.module.value);
        characters
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|(name, character)| {
                let mut value = completion(
                    name.clone(),
                    CompletionKind::Field,
                    format!("character: {}", character.type_label),
                );
                value.module_path = self.imports.get(alias).cloned();
                value.source_module = literal.clone();
                value
            })
            .collect()
    }

    pub fn hover(&self, path: &Path, source: &str, position: SourcePosition) -> Option<Hover> {
        if let Some(cue) = dialogue_asset::voice::cue_at(source, position, false) {
            return Some(Hover { is_markdown: false, contents: format!("Voice cue: {}", cue.value),
                span: Some(cue.span), documentation: None,
                context: vec!["Logical host-audio identifier; locale selection and audio availability are resolved by the host, not by Tua".into()] });
        }
        if let Some(value) = dialogue_asset::editor::rich_hover(source, position) {
            return Some(value);
        }
        if let Some(value) = self.contracts.hover(path, source, position) {
            return Some(value);
        }
        if let Some(target) = dialogue_asset::expressions::target_at(path, source, position) {
            let expression = self
                .characters
                .get(&target.import.alias.value)?
                .get(&target.character)?
                .expressions
                .get(&target.name.value)?;
            let mut value = hover(
                &target.name.value,
                &format!("expression: {}", expression.type_label),
                target.name.span,
                "Authored character expression; static source declaration",
            );
            let details = [
                ("Portrait", expression.portrait.as_deref()),
                ("Animation", expression.animation.as_deref()),
            ]
            .into_iter()
            .filter_map(|(label, field)| {
                field.map(|text| format!("    {label}: {}", hover_literal(text)))
            })
            .collect::<Vec<_>>();
            if !details.is_empty() {
                value.documentation = Some(details.join("\n"));
            }
            return Some(value);
        }
        let (token, span) = dialogue_asset::speaker_token(source, position, false)?;
        let (alias, name) = token.split_once('.')?;
        let character = self.characters.get(alias)?.get(name)?;
        let mut value = hover(
            &token,
            &format!("character: {}", character.type_label),
            span,
            "Authored character module; no runtime execution",
        );
        let details = [
            ("Display name", character.name.as_deref()),
            ("Localization key", character.name_key.as_deref()),
            ("Font", character.font.as_deref()),
            ("Portrait", character.portrait.as_deref()),
            (
                "Editor color",
                character
                    .color
                    .as_deref()
                    .filter(|color| valid_editor_color(color)),
            ),
        ]
        .into_iter()
        .filter_map(|(label, field)| {
            field.map(|text| format!("    {label}: {}", hover_literal(text)))
        })
        .collect::<Vec<_>>();
        if !details.is_empty() {
            value.documentation = Some(details.join("\n"));
        }
        Some(value)
    }

    pub fn definition<'a>(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        target: impl Fn(&Path) -> Option<&'a str>,
    ) -> Option<Definition> {
        if let Some(import) = dialogue_asset::character_imports(source)
            .into_iter()
            .find(|import| inside(import.module.span, position))
        {
            let module = self.imports.get(&import.alias.value)?;
            target(module)?;
            let entry = SourcePosition { line: 1, column: 1 };
            return Some(Definition {
                path: module.clone(),
                span: SourceSpan {
                    start: entry,
                    end: entry,
                },
                kind: DefinitionKind::Module,
            });
        }
        if let Some(value) = self.contracts.definition(path, source, position, &target) {
            return Some(value);
        }
        let origin = if let Some(selected) =
            dialogue_asset::expressions::target_at(path, source, position)
        {
            self.characters
                .get(&selected.import.alias.value)?
                .get(&selected.character)?
                .expressions
                .get(&selected.name.value)?
                .origin
                .as_ref()?
        } else {
            let (token, _) = dialogue_asset::speaker_token(source, position, false)?;
            let (alias, name) = token.split_once('.')?;
            self.characters.get(alias)?.get(name)?.origin.as_ref()?
        };
        Some(Definition {
            path: origin.module.clone(),
            span: origin.span.to_source_span(target(&origin.module)?)?,
            kind: DefinitionKind::TableField,
        })
    }

    pub fn document_links(&self, source: &str) -> Vec<crate::ModuleLink> {
        dialogue_asset::character_imports(source)
            .into_iter()
            .filter_map(|import| {
                self.imports
                    .get(&import.alias.value)
                    .cloned()
                    .map(|target| crate::ModuleLink {
                        span: import.module.span,
                        target,
                    })
            })
            .collect()
    }

    pub fn references(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        include_declaration: bool,
    ) -> Option<Vec<Reference>> {
        if let Some(cue) = dialogue_asset::voice::cue_at(source, position, false) {
            return Some(
                self.voice_cues
                    .iter()
                    .filter(|(_, occurrence)| occurrence.value == cue.value)
                    .map(|(path, occurrence)| Reference {
                        path: path.clone(),
                        span: occurrence.span,
                        kind: ReferenceKind::Asset,
                    })
                    .collect(),
            );
        }
        flow_references(path, source, position, include_declaration)
    }

    pub fn type_at(&self, path: &Path, source: &str, position: SourcePosition) -> Option<String> {
        if let Some(name) = placeholders::name_at(source, position) {
            let binding = dialogue_asset::binding_declarations(path, source)?
                .into_iter()
                .find(|binding| binding.name.value == name.value)?;
            return Some(self.contracts.context_field(&binding.path.value)?.display());
        }
        if let Some((name, field, token, _)) = contracts::token_at(source, position) {
            let (_, payloads) = self.contracts.payloads(source, position);
            let payload = payloads.get(&name)?;
            return Some(if field {
                payload
                    .fields
                    .iter()
                    .find(|field| field.path == token)?
                    .display()
            } else {
                payload.type_label.clone()
            });
        }
        if let Some((token, _)) = paths::token_at(source, position, false) {
            return Some(self.contracts.context_field(&token)?.display());
        }
        if let Some(target) = dialogue_asset::expressions::target_at(path, source, position) {
            return Some(
                self.characters
                    .get(&target.import.alias.value)?
                    .get(&target.character)?
                    .expressions
                    .get(&target.name.value)?
                    .type_label
                    .clone(),
            );
        }
        let (token, _) = dialogue_asset::speaker_token(source, position, false)?;
        let (alias, name) = token.split_once('.')?;
        Some(self.characters.get(alias)?.get(name)?.type_label.clone())
    }

    /// Reuse the authored parser and route/condition/choice preview model.
    /// Only literal source-owned character names/portraits are presented.
    pub fn preview(
        &self,
        path: &Path,
        source: &str,
    ) -> Option<dialogue_asset::preview::DialoguePreview> {
        let document = dialogue_asset::parse_dialogue_source(path, source).ok()?;
        let mut preview =
            dialogue_asset::preview::DialoguePreview::new(std::sync::Arc::new(document));
        for (section, node) in preview.document.sections.iter().take(200).enumerate() {
            for (line_index, line) in node.lines.iter().take(100).enumerate() {
                let Some(speaker) = &line.speaker else {
                    continue;
                };
                let character = if let Some((alias, name)) = speaker.value.split_once('.') {
                    let Some(value) = self.characters.get(alias).and_then(|rows| rows.get(name))
                    else {
                        continue;
                    };
                    let expression = line
                        .expression
                        .as_ref()
                        .and_then(|name| value.expressions.get(&name.value));
                    dialogue_asset::preview::DialoguePreviewCharacter {
                        name: value.name.clone(),
                        font: value.font.clone(),
                        color: value
                            .color
                            .clone()
                            .filter(|color| valid_editor_color(color)),
                        editable_color: value.color_origin.is_some()
                            || value.color_table_origin.is_some(),
                        portrait: expression
                            .and_then(|shape| shape.portrait.clone())
                            .or_else(|| value.portrait.clone()),
                        expression: line
                            .expression
                            .as_ref()
                            .filter(|_| expression.is_some())
                            .map(|name| name.value.clone()),
                    }
                } else {
                    let Some(value) = preview
                        .document
                        .speakers
                        .iter()
                        .find(|value| value.id.value == speaker.value)
                    else {
                        continue;
                    };
                    dialogue_asset::preview::DialoguePreviewCharacter {
                        name: Some(value.name.clone()),
                        font: None,
                        color: None,
                        editable_color: false,
                        portrait: None,
                        expression: None,
                    }
                };
                preview.characters.insert((section, line_index), character);
            }
        }
        Some(preview)
    }
}

pub fn valid_editor_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl LuauDialogueEditorFacts {
    pub fn color_edit<'a>(
        &self,
        speaker: &str,
        color: &str,
        source: impl Fn(&Path) -> Option<&'a str>,
    ) -> Option<TextEdit> {
        if !valid_editor_color(color) {
            return None;
        }
        let (alias, member) = speaker.split_once('.')?;
        let character = self.characters.get(alias)?.get(member)?;
        let (origin, insert) = character
            .color_origin
            .as_ref()
            .map(|origin| (origin, false))
            .or_else(|| {
                character
                    .color_table_origin
                    .as_ref()
                    .map(|origin| (origin, true))
            })?;
        let text = source(&origin.module)?;
        let mut span = origin.span.to_source_span(text)?;
        let start = crate::source_text::byte_for_position(text, span.start)?;
        let new_text = if insert {
            if text.as_bytes().get(start) != Some(&b'{') {
                return None;
            }
            span.start.column += 1;
            span.end = span.start;
            // Follow the indentation of an existing multiline table.
            let tail = text[start + 1..].trim_start_matches([' ', '\t']);
            if let Some(rest) = tail
                .strip_prefix("\r\n")
                .or_else(|| tail.strip_prefix('\n'))
            {
                let newline = if tail.starts_with("\r\n") {
                    "\r\n"
                } else {
                    "\n"
                };
                let indentation = &rest[..rest.len() - rest.trim_start_matches([' ', '\t']).len()];
                format!("{newline}{indentation}color = \"{color}\",")
            } else {
                format!(" color = \"{color}\",")
            }
        } else {
            format!("\"{color}\"")
        };
        Some(TextEdit {
            path: origin.module.clone(),
            span,
            new_text,
        })
    }
}

/// Flow references/rename are wholly authored DSL identities, independent
/// from the Lua language frontend. Use the existing strict source parser.
pub fn flow_references(
    path: &Path,
    source: &str,
    position: SourcePosition,
    include_declaration: bool,
) -> Option<Vec<Reference>> {
    let names = flow::occurrences(path, source)?;
    let selected = names
        .iter()
        .find(|(name, _)| inside(name.span, position))?
        .0
        .value
        .clone();
    Some(
        names
            .into_iter()
            .filter(|(name, declaration)| {
                name.value == selected && (include_declaration || !declaration)
            })
            .map(|(name, _)| Reference {
                path: path.to_path_buf(),
                span: name.span,
                kind: ReferenceKind::Local,
            })
            .collect(),
    )
}

pub fn flow_rename_target(
    path: &Path,
    source: &str,
    position: SourcePosition,
) -> Option<RenameTarget> {
    let names = flow::occurrences(path, source)?;
    let name = names
        .into_iter()
        .find(|(name, _)| inside(name.span, position))?
        .0;
    Some(RenameTarget {
        path: path.to_path_buf(),
        span: name.span,
        placeholder: name.value,
        kind: RenameKind::Local,
    })
}

pub fn rename_flow(
    path: &Path,
    source: &str,
    position: SourcePosition,
    replacement: &str,
) -> Option<RenameEdit> {
    if !flow::valid_label(replacement) {
        return None;
    }
    let names = flow::occurrences(path, source)?;
    let selected = names
        .iter()
        .find(|(name, _)| inside(name.span, position))?
        .0
        .value
        .clone();
    if replacement != selected
        && names
            .iter()
            .any(|(name, declaration)| *declaration && name.value == replacement)
    {
        return None;
    }
    Some(RenameEdit {
        edits: names
            .into_iter()
            .filter(|(name, _)| name.value == selected)
            .map(|(name, _)| TextEdit {
                path: path.to_path_buf(),
                span: name.span,
                new_text: replacement.into(),
            })
            .collect(),
    })
}
