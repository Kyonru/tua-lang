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
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::Path,
    sync::Arc,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum GraphEdit {
    AddSection {
        label: String,
        text: String,
        speaker: Option<String>,
    },
    AddControlSection {
        label: String,
        step: ControlStep,
    },
    EditControlSection {
        section: String,
        step: ControlStep,
    },
    EnableRichText,
    DisableRichText,
    SetContractModule {
        contract: String,
        module: Option<String>,
    },
    SetCastModule {
        alias: String,
        module: Option<String>,
    },
    SetBinding {
        name: String,
        path: Option<String>,
        fallback: Option<serde_json::Value>,
    },
    SetLocalSpeaker {
        id: String,
        name: Option<String>,
    },
    ImportCast {
        module: String,
        alias: String,
    },
    AddLocalSpeaker {
        id: String,
        name: String,
    },
    SetDocumentId {
        id: String,
    },
    SetEntry {
        section: String,
        public: bool,
    },
    RenameSection {
        section: String,
        label: String,
    },
    DuplicateSection {
        section: String,
        label: String,
    },
    PasteSections {
        source: String,
        labels: Vec<String>,
        #[serde(rename = "sameDocument")]
        same_document: bool,
    },
    PasteLines {
        source: String,
        origin: String,
        ids: Vec<String>,
        section: String,
        before: String,
    },
    RemoveSection {
        section: String,
    },
    EditLine {
        section: String,
        id: String,
        text: String,
    },
    AddLine {
        section: String,
        before: String,
        speaker: Option<String>,
        text: String,
        presentation: Option<LinePresentation>,
    },
    WriteLine {
        section: String,
        id: String,
        speaker: Option<String>,
        text: String,
        presentation: Option<LinePresentation>,
    },
    AddEvent {
        section: String,
        id: String,
        event: EventStep,
    },
    EditEvent {
        section: String,
        id: String,
        index: usize,
        event: EventStep,
    },
    RemoveEvent {
        section: String,
        id: String,
        index: usize,
    },
    MoveEvent {
        section: String,
        id: String,
        index: usize,
        direction: EventDirection,
    },
    DuplicateEvent {
        section: String,
        id: String,
        index: usize,
    },
    RemoveLine {
        section: String,
        id: String,
    },
    MoveLine {
        section: String,
        id: String,
        before: String,
    },
    DuplicateLine {
        section: String,
        id: String,
    },
    EndSection {
        section: String,
    },
    AddChoice {
        section: String,
        target: String,
        text: String,
    },
    AddConnectedChoice {
        section: String,
        label: String,
        text: String,
        #[serde(rename = "sectionText")]
        section_text: String,
    },
    EditChoice {
        section: String,
        id: String,
        target: String,
        text: String,
        visible: Option<String>,
        enabled: Option<String>,
        reason: Option<String>,
        fallback: Option<String>,
    },
    DuplicateChoice {
        route: usize,
    },
    MoveChoice {
        route: usize,
        before: Option<String>,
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

/// One standalone flow directive. Fields are rendered through the existing
/// dialogue grammar and then parsed with the complete proposed document.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ControlStep {
    Wait {
        duration: String,
        target: String,
    },
    Branch {
        condition: String,
        yes: String,
        no: String,
    },
    Action {
        name: String,
        id: Option<String>,
        success: String,
        failure: String,
        payload: serde_json::Value,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventDirection {
    Up,
    Down,
}

/// A line-attached notification using the existing dialogue grammar.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum EventStep {
    Legacy {
        name: String,
        id: Option<String>,
        anchor: String,
        delay: String,
        #[serde(default)]
        payload: String,
    },
    Typed {
        name: String,
        id: Option<String>,
        anchor: String,
        delay: String,
        payload: serde_json::Value,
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

fn quoted_header_value(value: &str) -> String {
    let mut quoted = String::from("\"");
    for character in value.chars() {
        match character {
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            '\\' | '"' | '{' | '}' | '[' | ']' => {
                quoted.push('\\');
                quoted.push(character);
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

fn header_patch(
    source: &str,
    document: &DialogueSource,
    existing: Option<usize>,
    directive: Option<String>,
    newline: &str,
) -> Result<Option<Patch>, String> {
    match (existing, directive) {
        (Some(line), Some(directive)) => {
            let range = line_range(source, line)?;
            let start = range.start + source[range.clone()].len()
                - source[range.clone()].trim_start().len();
            let end = range.start + source[range.clone()].trim_end().len();
            Ok(Some(Patch {
                range: start..end,
                text: directive,
            }))
        }
        (Some(line), None) => remove_line(source, line).map(Some),
        (None, Some(directive)) => {
            let first = document
                .sections
                .first()
                .ok_or("Dialogue needs a section")?;
            let at = line_range(source, first.label.span.start.line)?.start;
            Ok(Some(insert(at, format!("{directive}{newline}"))))
        }
        (None, None) => Ok(None),
    }
}

fn header_module(module: Option<String>, prefix: &str) -> Result<Option<String>, String> {
    module
        .map(|module| {
            if !super::valid_module_name(&module) {
                return Err("Choose an extensionless project module name".into());
            }
            Ok(format!("{prefix} \"{module}\""))
        })
        .transpose()
}

pub fn text_fields(document: &DialogueSource) -> impl Iterator<Item = &super::DialogueText> {
    document
        .sections
        .iter()
        .flat_map(|section| &section.lines)
        .flat_map(|line| {
            std::iter::once(&line.text).chain(
                line.choices
                    .iter()
                    .flat_map(|choice| std::iter::once(&choice.text).chain(choice.reason.iter())),
            )
        })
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

fn find_line<'a>(node: &'a DialogueSection, id: &str) -> Result<(usize, &'a DialogueLine), String> {
    node.lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.text.id.value == id)
        .ok_or_else(|| "Line identity no longer exists".into())
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct LinePresentation {
    pub expression: Option<String>,
    pub speech: Option<serde_json::Value>,
    /// Omission preserves the existing cue for older visual editor clients;
    /// an explicit null removes it.
    #[serde(default, deserialize_with = "present_metadata")]
    pub voice: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "present_metadata")]
    pub timing: Option<serde_json::Value>,
}

fn present_metadata<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(deserializer).map(Some)
}

fn timing_directive(timing: &serde_json::Value) -> Result<String, String> {
    let duration = |key| {
        timing
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .filter(|value| value.is_finite() && *value >= 0.0)
            .ok_or("Hold and fade must be finite nonnegative seconds")
    };
    if timing.as_object().is_none_or(|fields| fields.len() != 2) {
        return Err("Specify both hold and fade durations".into());
    }
    Ok(format!(
        "@timing hold {} fade {}",
        duration("hold")?,
        duration("fade")?
    ))
}

fn voice_directive(voice: &serde_json::Value) -> Result<String, String> {
    if !voice.is_object() {
        return Err("Enter a valid recorded voice cue".into());
    }
    Ok(format!("@voice {voice}"))
}

fn expression_directive(expression: &str) -> Result<String, String> {
    if !super::identifier(expression) {
        return Err("Choose a declared expression".into());
    }
    Ok(format!("@expression {expression}"))
}

fn speech_directive(speech: &serde_json::Value) -> Result<String, String> {
    match speech {
        serde_json::Value::String(mode) if matches!(mode.as_str(), "character" | "off") => {
            Ok(format!("@speech {mode}"))
        }
        serde_json::Value::Object(_) => Ok(format!("@speech {speech}")),
        _ => Err("Choose a character speech profile, silence or a valid override".into()),
    }
}

fn write_presentation_patches(
    source: &str,
    line: &DialogueLine,
    presentation: &LinePresentation,
    newline: &str,
    patches: &mut Vec<Patch>,
) -> Result<(), String> {
    let mut additions = Vec::new();
    if line.expression.as_ref().map(|name| &name.value) != presentation.expression.as_ref() {
        match (&line.expression, &presentation.expression) {
            (Some(old), Some(new)) => {
                expression_directive(new)?;
                patches.push(replace(source, old.span, new.clone())?);
            }
            (Some(old), None) => patches.push(remove_name_line(source, old)?),
            (None, Some(new)) => additions.push(expression_directive(new)?),
            (None, None) => {}
        }
    }
    let old_speech = line
        .speech
        .as_ref()
        .map(super::DialogueSpeech::authored_value);
    if old_speech != presentation.speech {
        let directive = presentation
            .speech
            .as_ref()
            .map(speech_directive)
            .transpose()?;
        match (line.speech_span, directive) {
            (Some(span), Some(directive)) => patches.push(replace(source, span, directive)?),
            (Some(span), None) => patches.push(remove_line(source, span.start.line)?),
            (None, Some(directive)) => additions.push(directive),
            (None, None) => {}
        }
    }
    if let Some(requested) = &presentation.voice {
        let voice = (!requested.is_null()).then_some(requested);
        if line.voice.as_ref() != voice {
            let directive = voice.map(voice_directive).transpose()?;
            match (line.voice_span, directive) {
                (Some(span), Some(directive)) => patches.push(replace(source, span, directive)?),
                (Some(span), None) => patches.push(remove_line(source, span.start.line)?),
                (None, Some(directive)) => additions.push(directive),
                (None, None) => {}
            }
        }
    }
    if let Some(requested) = &presentation.timing {
        let timing = (!requested.is_null()).then_some(requested);
        let old = line
            .timing
            .as_ref()
            .map(|timing| format!("@timing hold {} fade {}", timing.hold, timing.fade));
        let directive = timing.map(timing_directive).transpose()?;
        if old != directive {
            match (&line.timing, directive) {
                (Some(timing), Some(directive)) => {
                    patches.push(replace(source, timing.span, directive)?)
                }
                (Some(timing), None) => patches.push(remove_line(source, timing.span.start.line)?),
                (None, Some(directive)) => additions.push(directive),
                (None, None) => {}
            }
        }
    }
    if !additions.is_empty() {
        let at = line_range(source, line.text.span.end.line)?.end;
        let prefix = if source[..at].ends_with('\n') {
            ""
        } else {
            newline
        };
        let suffix = if at == source.len() && !source.ends_with('\n') {
            ""
        } else {
            newline
        };
        let mut addition = format!("{prefix}{}{suffix}", additions.join(newline));
        if let Some(patch) = patches.iter_mut().find(|patch| patch.range.start == at) {
            if patch.range.end == source.len() && patch.text.is_empty() && !source.ends_with('\n') {
                addition.truncate(addition.len() - newline.len());
            }
            patch.text.insert_str(0, &addition);
        } else {
            patches.push(insert(at, addition));
        }
    }
    Ok(())
}

fn validate_utterance(speaker: Option<&str>, text: &str) -> Result<(), String> {
    validate_text(text)?;
    if speaker.is_some_and(|value| !super::identifier(value)) {
        return Err("Choose a declared speaker".into());
    }
    // End markers belong to flow controls, not the authored text field.
    if let Some(prefix) = text.trim_end().strip_suffix("(end)") {
        if prefix.chars().rev().take_while(|ch| *ch == '\\').count() % 2 == 0 {
            return Err("Escape a literal end marker or use the section's ending control".into());
        }
    }
    Ok(())
}

fn line_start(source: &str, line: &DialogueLine) -> Result<usize, String> {
    Ok(line_range(source, line.text.id.span.start.line)?.start)
}

fn movable_line_range(
    source: &str,
    node: &DialogueSection,
    index: usize,
) -> Result<Range<usize>, String> {
    // The last utterance owns the section's ending or its outgoing choices.
    let next = node
        .lines
        .get(index + 1)
        .ok_or("The final line owns this section's flow. Keep it in place.")?;
    Ok(line_start(source, &node.lines[index])?..line_start(source, next)?)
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

fn line_identities(line: &DialogueLine) -> Vec<(&DialogueName, &'static str)> {
    let mut identities = vec![(&line.text.id, "line")];
    identities.extend(
        line.events
            .iter()
            .filter_map(|event| event.id.as_ref().map(|id| (id, "event"))),
    );
    for choice in &line.choices {
        identities.push((&choice.text.id, "choice"));
        if let Some(reason) = &choice.reason {
            identities.push((&reason.id, "reason"));
        }
    }
    identities
}

fn copied_identities<'a>(
    path: &Path,
    source: &str,
    document: &DialogueSource,
    label: &str,
    reserved: &BTreeSet<String>,
    identities: impl IntoIterator<Item = (&'a DialogueName, &'static str)>,
) -> Result<Vec<Patch>, String> {
    let mut used = used_identities(document, reserved);
    clipboard_identities(path, source, document, label, &mut used, identities)
}

fn used_identities(document: &DialogueSource, reserved: &BTreeSet<String>) -> BTreeSet<String> {
    let mut used = reserved.clone();
    for section in &document.sections {
        used.extend(
            section
                .lines
                .iter()
                .flat_map(line_identities)
                .map(|(id, _)| id.value.clone()),
        );
        if let Some(action) = &section.action {
            used.insert(action.id.value.clone());
        }
    }
    used
}

/// Accept old clients' JSON records and raw JSON drafts. Validate the original
/// JSON text before normalizing it, so duplicate keys cannot disappear.
fn directive_payload(payload: serde_json::Value) -> Result<serde_json::Value, String> {
    match payload {
        serde_json::Value::String(raw) => super::events::payload(&raw),
        value => super::events::payload(&value.to_string()),
    }
}

fn event_directive(
    path: &Path,
    document: &DialogueSource,
    section: &str,
    previous: Option<&super::DialogueEvent>,
    event: EventStep,
    reserved: &BTreeSet<String>,
) -> Result<String, String> {
    let (typed, name, id, anchor, delay, payload) = match event {
        EventStep::Legacy {
            name,
            id,
            anchor,
            delay,
            payload,
        } => {
            let payload = if payload.is_empty() {
                String::new()
            } else {
                format!(" {}", quoted_header_value(&payload))
            };
            (false, name, id, anchor, delay, payload)
        }
        EventStep::Typed {
            name,
            id,
            anchor,
            delay,
            payload,
        } => {
            if document.events.is_none() || document.document_id.is_none() {
                return Err(
                    "Typed notifications require @events and @document declarations".into(),
                );
            }
            let id = id.or_else(|| {
                previous.and_then(|event| event.id.as_ref().map(|id| id.value.clone()))
            });
            let id = match id {
                Some(id) => id,
                None => fresh_text_id(
                    path,
                    document,
                    section,
                    "event",
                    &used_identities(document, reserved),
                )
                .ok_or("Cannot allocate notification identity")?,
            };
            (
                true,
                name,
                Some(id),
                anchor,
                delay,
                format!(" {}", directive_payload(payload)?),
            )
        }
    };
    if !super::identifier(&name) || !matches!(anchor.as_str(), "shown" | "revealed") {
        return Err("Choose a notification name and a shown or revealed anchor".into());
    }
    let delay =
        super::seconds(delay.trim()).ok_or("Notification delay must be finite and nonnegative")?;
    let identity = if let Some(id) = id {
        if !super::identifier(&id) || document.document_id.is_none() {
            return Err("Notification IDs require a valid identifier and a document ID".into());
        }
        format!(" [id:{id}]")
    } else {
        String::new()
    };
    let directive = if typed { "@emit" } else { "@event" };
    Ok(format!(
        "{directive} {anchor} {delay} {name}{identity}{payload}"
    ))
}

fn insert_after_line(
    source: &str,
    line: usize,
    directive: String,
    newline: &str,
) -> Result<Patch, String> {
    let at = line_range(source, line)?.end;
    let text = if at == source.len() && !source.ends_with('\n') {
        format!("{newline}{directive}")
    } else {
        format!("{directive}{newline}")
    };
    Ok(insert(at, text))
}

fn copy_content(
    path: &Path,
    source: &str,
    range: Range<usize>,
    mut patches: Vec<Patch>,
) -> Result<String, String> {
    for patch in &mut patches {
        if patch.range.start < range.start || patch.range.end > range.end {
            return Err("Copied source range changed".into());
        }
        patch.range = patch.range.start - range.start..patch.range.end - range.start;
    }
    Ok(apply_patches(path, &source[range], patches)?.text)
}

fn clipboard_document(
    path: &Path,
    source: &str,
    destination: &DialogueSource,
) -> Result<DialogueSource, String> {
    if source.len() > 1024 * 1024 {
        return Err("Dialogue clipboard exceeds 1 MiB".into());
    }
    let copied =
        parse_dialogue_source(path, source).map_err(|_| "Copied dialogue has invalid syntax")?;
    if copied.rich_text != destination.rich_text {
        return Err("Copy between dialogues with the same text mode".into());
    }
    Ok(copied)
}

fn module_name(import: &Option<super::CharacterImport>) -> Option<&str> {
    import.as_ref().map(|import| import.module.value.as_str())
}

fn compatible_line(
    source: &DialogueSource,
    destination: &DialogueSource,
    line: &DialogueLine,
    choices: bool,
) -> Result<(), String> {
    if let Some(speaker) = &line.speaker {
        let local = source
            .speakers
            .iter()
            .any(|candidate| candidate.id.value == speaker.value);
        if let Some((alias, _)) = speaker.value.split_once('.').filter(|_| !local) {
            let cast = |document: &DialogueSource| {
                document
                    .imports
                    .iter()
                    .find(|import| import.alias.value == alias)
                    .map(|import| import.module.value.clone())
            };
            if cast(source) != cast(destination) {
                return Err(format!("Import the same cast as '{alias}' before pasting"));
            }
        } else {
            let name = |document: &DialogueSource| {
                document
                    .speakers
                    .iter()
                    .find(|candidate| candidate.id.value == speaker.value)
                    .map(|candidate| candidate.name.clone())
            };
            if name(source) != name(destination) {
                return Err(format!(
                    "Declare compatible speaker '{}' before pasting",
                    speaker.value
                ));
            }
        }
    }
    if line.events.iter().any(|event| event.data.is_some())
        && module_name(&source.events) != module_name(&destination.events)
    {
        return Err("Import the same event registry before pasting typed notifications".into());
    }
    let fields = std::iter::once(&line.text).chain(
        line.choices
            .iter()
            .filter(|_| choices)
            .flat_map(|choice| std::iter::once(&choice.text).chain(choice.reason.iter())),
    );
    for text in fields {
        for name in crate::i18n::dialogue_placeholders(&text.value).unwrap_or_default() {
            let binding = |document: &DialogueSource| {
                document
                    .bindings
                    .iter()
                    .find(|binding| binding.name.value == name)
                    .map(|binding| (binding.path.value.clone(), binding.fallback.clone()))
            };
            let expected = binding(source);
            if expected != binding(destination)
                || (expected.is_some()
                    && module_name(&source.context) != module_name(&destination.context))
            {
                return Err(format!(
                    "Declare a compatible text binding '{name}' before pasting"
                ));
            }
        }
    }
    if choices
        && line
            .choices
            .iter()
            .any(|choice| choice.visible.is_some() || choice.enabled.is_some())
        && module_name(&source.context) != module_name(&destination.context)
    {
        return Err("Import the same context before pasting conditional choices".into());
    }
    Ok(())
}

fn clipboard_identities<'a>(
    path: &Path,
    source: &str,
    destination: &DialogueSource,
    label: &str,
    used: &mut BTreeSet<String>,
    identities: impl IntoIterator<Item = (&'a DialogueName, &'static str)>,
) -> Result<Vec<Patch>, String> {
    let mut patches = Vec::new();
    for (identity, role) in identities {
        let id = fresh_text_id(path, destination, label, role, used)
            .ok_or("Cannot allocate pasted identity")?;
        used.insert(id.clone());
        patches.push(replace(source, identity.span, id)?);
    }
    Ok(patches)
}

fn paste_section_content(
    path: &Path,
    source: &str,
    destination: &DialogueSource,
    labels: &[String],
    same_document: bool,
    reserved: &BTreeSet<String>,
    newline: &str,
) -> Result<String, String> {
    if labels.is_empty() || labels.len() > 40 {
        return Err("Copy up to 40 sections at a time".into());
    }
    let copied = clipboard_document(path, source, destination)?;
    let selection = labels.iter().collect::<BTreeSet<_>>();
    if selection.len() != labels.len()
        || labels
            .iter()
            .any(|label| find_section(&copied, label).is_err())
    {
        return Err("Copied sections no longer exist".into());
    }
    let mut names: BTreeSet<_> = destination
        .sections
        .iter()
        .map(|section| section.label.value.clone())
        .collect();
    let mut remap = BTreeMap::new();
    for node in copied
        .sections
        .iter()
        .filter(|node| selection.contains(&node.label.value))
    {
        let old = &node.label.value;
        let mut next = old.clone();
        let mut suffix = 1;
        while names.contains(&next) {
            next = if suffix == 1 {
                format!("{old}_copy")
            } else {
                format!("{old}_copy{suffix}")
            };
            suffix += 1;
        }
        names.insert(next.clone());
        remap.insert(old.clone(), next);
    }
    let preview = DialoguePreview::new(Arc::new(copied));
    let copied = &preview.document;
    let mut used = used_identities(destination, reserved);
    used.extend(used_identities(copied, &BTreeSet::new()));
    let mut result = String::new();
    for (index, node) in copied.sections.iter().enumerate() {
        let Some(label) = remap.get(&node.label.value) else {
            continue;
        };
        if node.branch.is_some()
            && module_name(&copied.context) != module_name(&destination.context)
        {
            return Err("Import the same context before pasting a conditional branch".into());
        }
        if node.action.is_some()
            && module_name(&copied.actions) != module_name(&destination.actions)
        {
            return Err("Import the same action registry before pasting a host action".into());
        }
        for line in &node.lines {
            compatible_line(copied, destination, line, true)?;
        }
        let mut identities: Vec<_> = node.lines.iter().flat_map(line_identities).collect();
        if let Some(action) = &node.action {
            identities.push((&action.id, "action"));
        }
        let mut patches =
            clipboard_identities(path, source, destination, label, &mut used, identities)?;
        patches.push(replace(source, node.label.span, label.clone())?);
        for route in preview.routes.iter().filter(|route| route.section == index) {
            let target = &route.target.value;
            let local = match target.split_once('#') {
                Some((id, label))
                    if copied
                        .document_id
                        .as_ref()
                        .is_some_and(|document| document.value == id) =>
                {
                    Some(label)
                }
                Some(_) => None,
                None => Some(target.as_str()),
            };
            let Some(local) = local else {
                continue;
            };
            let replacement = if let Some(mapped) = remap.get(local) {
                Some(mapped.clone())
            } else if !same_document && !target.contains('#') {
                let id = copied.document_id.as_ref().filter(|_| super::project::DialogueProject::entries(copied).any(|entry| entry.value == local))
                    .ok_or_else(|| format!("Copy section '{local}' too, or expose it as a public entry before pasting into another dialogue"))?;
                Some(format!("{}#{local}", id.value))
            } else {
                None
            };
            if let Some(replacement) = replacement {
                patches.push(replace(source, route.target.span, replacement)?);
            }
        }
        let start = line_range(source, node.label.span.start.line)?.start;
        let end = section_end(source, copied, node)?;
        let content = copy_content(path, source, start..end, patches)?;
        if !result.is_empty() {
            result.push_str(newline);
        }
        result.push_str(&content.replace("\r\n", "\n").replace('\n', newline));
        if !result.ends_with(newline) {
            result.push_str(newline);
        }
    }
    Ok(result)
}

fn copy_line_content(
    path: &Path,
    source: &str,
    document: &DialogueSource,
    node: &DialogueSection,
    index: usize,
    mut replacements: Vec<Patch>,
) -> Result<String, String> {
    let line = &node.lines[index];
    let start = line_start(source, line)?;
    let end = if let Some(next) = node.lines.get(index + 1) {
        line_start(source, next)?
    } else if let Some(choice) = line.choices.first() {
        line_range(source, choice.text.id.span.start.line)?.start
    } else {
        section_end(source, document, node)?
    };
    if line.end {
        replacements.push(terminal_patch(source, line, false)?);
    }
    copy_content(path, source, start..end, replacements)
}

fn choice_lines(choice: &super::DialogueChoice) -> BTreeSet<usize> {
    let mut lines = BTreeSet::from([choice.text.id.span.start.line, choice.text.span.start.line]);
    if let Some(condition) = &choice.visible {
        lines.insert(condition.span.start.line);
    }
    if let Some(condition) = &choice.enabled {
        lines.insert(condition.span.start.line);
    }
    if let Some(reason) = &choice.reason {
        lines.extend([reason.id.span.start.line, reason.span.start.line]);
    }
    lines
}

/// Copy only the choice's owned rows. A fallback or free-standing comment may
/// occur between directives, and must stay with the original section.
fn choice_content(
    path: &Path,
    source: &str,
    choice: &super::DialogueChoice,
    mut replacements: Vec<Patch>,
) -> Result<String, String> {
    let lines = choice_lines(choice);
    let first = *lines.first().ok_or("Choice has no source rows")?;
    let last = *lines.last().ok_or("Choice has no source rows")?;
    for line in first..=last {
        if !lines.contains(&line) {
            replacements.push(remove_line(source, line)?);
        }
    }
    copy_content(
        path,
        source,
        line_range(source, first)?.start..line_range(source, last)?.end,
        replacements,
    )
}

fn insert_choice_content(source: &str, at: usize, copied: &str, newline: &str) -> Patch {
    let prefix = if source[..at].ends_with('\n') {
        ""
    } else {
        newline
    };
    let preserve_eof = at == source.len() && !source.ends_with('\n');
    let copied = if preserve_eof {
        copied.strip_suffix(newline).unwrap_or(copied)
    } else {
        copied
    };
    let suffix = if preserve_eof || copied.ends_with('\n') {
        ""
    } else {
        newline
    };
    insert(at, format!("{prefix}{copied}{suffix}"))
}

/// A fallback may be authored between choices. If the first choice moves or
/// is removed, keep the fallback after the remaining choices where it parses.
fn relocate_early_fallback(
    source: &str,
    utterance: &DialogueLine,
    choice: usize,
    newline: &str,
    patches: &mut Vec<Patch>,
) -> Result<(), String> {
    let Some(fallback) = &utterance.fallback else {
        return Ok(());
    };
    if choice != 0
        || utterance.choices.len() < 2
        || fallback.span.start.line >= utterance.choices[1].text.id.span.start.line
    {
        return Ok(());
    }
    let range = line_range(source, fallback.span.start.line)?;
    let last = utterance.choices.last().ok_or("Choice no longer exists")?;
    let last_row = *choice_lines(last)
        .last()
        .ok_or("Choice has no source rows")?;
    let at = line_range(source, last_row)?.end;
    let moved = insert_choice_content(source, at, &source[range.clone()], newline);
    if let Some(existing) = patches.iter_mut().find(|patch| patch.range == moved.range) {
        existing.text.push_str(&moved.text);
    } else {
        patches.push(moved);
    }
    patches.push(Patch {
        range,
        text: String::new(),
    });
    Ok(())
}

fn control_directive(
    path: &Path,
    document: &DialogueSource,
    label: &str,
    previous: Option<&DialogueSection>,
    step: ControlStep,
    reserved: &BTreeSet<String>,
) -> Result<String, String> {
    let target = |value: &str| {
        if super::valid_target(value)
            && (value.contains('#')
                || value == label
                || document
                    .sections
                    .iter()
                    .any(|section| section.label.value == value))
        {
            Ok(())
        } else {
            Err(format!("Choose a valid destination for '{value}'"))
        }
    };
    match step {
        ControlStep::Wait {
            duration,
            target: next,
        } => {
            target(&next)?;
            let seconds = duration
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && (0.0..=86400.0).contains(value))
                .ok_or("Wait duration must be between 0 and 86400 seconds")?;
            Ok(format!("@wait {seconds} [target:{next}]"))
        }
        ControlStep::Branch { condition, yes, no } => {
            if document.context.is_none() {
                return Err("Conditional branches require an @context definition".into());
            }
            validate_text(&condition)?;
            target(&yes)?;
            target(&no)?;
            Ok(format!(
                "@branch {} [target:{yes}] [else:{no}]",
                condition.trim()
            ))
        }
        ControlStep::Action {
            name,
            id,
            success,
            failure,
            payload,
        } => {
            if document.actions.is_none() || document.document_id.is_none() {
                return Err("Host actions require @actions and @document declarations".into());
            }
            if !super::identifier(&name) {
                return Err("Choose a registered action and provide a JSON record payload".into());
            }
            let payload = directive_payload(payload)?;
            target(&success)?;
            target(&failure)?;
            let id = if let Some(id) = id {
                if !super::identifier(&id) {
                    return Err("Use a valid stable action ID".into());
                }
                id
            } else if let Some(action) = previous.and_then(|section| section.action.as_ref()) {
                action.id.value.clone()
            } else {
                let used = used_identities(document, reserved);
                fresh_text_id(path, document, label, "action", &used)
                    .ok_or("Cannot allocate action identity")?
            };
            Ok(format!(
                "@action {name} [id:{id}] [success:{success}] [failure:{failure}] {payload}"
            ))
        }
    }
}

fn append_control_section(source: &str, label: &str, directive: &str, newline: &str) -> Patch {
    let separator = if source.ends_with('\n') {
        newline.to_owned()
    } else {
        newline.repeat(2)
    };
    insert(
        source.len(),
        format!("{separator}[{label}]{newline}{directive}{newline}"),
    )
}

fn control_patch(
    source: &str,
    section: &DialogueSection,
    directive: String,
) -> Result<Patch, String> {
    let line = section
        .wait
        .as_ref()
        .map(|wait| wait.span.start.line)
        .or_else(|| section.action.as_ref().map(|action| action.span.start.line))
        .or_else(|| {
            section
                .branch
                .as_ref()
                .map(|branch| branch.yes.span.start.line)
        })
        .ok_or("Select a standalone flow section to edit")?;
    let range = line_range(source, line)?;
    let raw = &source[range.clone()];
    let content = raw.trim();
    let start = range.start + raw.len() - raw.trim_start().len();
    Ok(Patch {
        range: start..start + content.len(),
        text: directive,
    })
}

fn append_section(
    source: &str,
    label: &str,
    speaker: Option<&str>,
    text: &str,
    id: &str,
    newline: &str,
) -> Patch {
    let separator = if source.ends_with('\n') {
        newline.to_owned()
    } else {
        newline.repeat(2)
    };
    insert(
        source.len(),
        format!(
            "{separator}[{label}]{newline}// @id {id}{newline}{}: {text} (end){newline}",
            speaker.unwrap_or("")
        ),
    )
}

fn add_choice_patches(
    source: &str,
    document: &DialogueSource,
    node: &DialogueSection,
    target: &str,
    text: &str,
    id: &str,
    newline: &str,
) -> Result<Vec<Patch>, String> {
    let line = node
        .lines
        .last()
        .ok_or("Only a dialogue utterance can own a new choice")?;
    let mut patches = Vec::new();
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
    Ok(patches)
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
    let disabling_rich = matches!(edit, GraphEdit::DisableRichText);
    match edit {
        GraphEdit::AddSection {
            label,
            text,
            speaker,
        } => {
            validate_label(document, &label)?;
            validate_utterance(speaker.as_deref(), &text)?;
            let id = fresh_text_id(path, document, &label, "line", reserved)
                .ok_or("Cannot allocate text identity")?;
            patches.push(append_section(
                source,
                &label,
                speaker.as_deref(),
                &text,
                &id,
                newline,
            ));
        }
        GraphEdit::AddControlSection { label, step } => {
            validate_label(document, &label)?;
            let directive = control_directive(path, document, &label, None, step, reserved)?;
            patches.push(append_control_section(source, &label, &directive, newline));
        }
        GraphEdit::EditControlSection { section, step } => {
            let node = find_section(document, &section)?;
            let directive =
                control_directive(path, document, &section, Some(node), step, reserved)?;
            patches.push(control_patch(source, node, directive)?);
        }
        GraphEdit::EnableRichText => {
            if !document.rich_text {
                // Existing plain text must keep its template semantics when opting in.
                // Its decoded value already normalizes placeholder spelling and escapes.
                let fields = document
                    .sections
                    .iter()
                    .flat_map(|section| &section.lines)
                    .flat_map(|line| {
                        std::iter::once((&line.text, super::rich_text::FieldKind::Line)).chain(
                            line.choices.iter().flat_map(|choice| {
                                std::iter::once((&choice.text, super::rich_text::FieldKind::Choice))
                                    .chain(choice.reason.iter().map(|reason| {
                                        (reason, super::rich_text::FieldKind::Reason)
                                    }))
                            }),
                        )
                    });
                for (field, kind) in fields {
                    let raw =
                        &source[offset(source, field.span.start)?..offset(source, field.span.end)?];
                    let parsed = super::rich_text::parse(raw, kind).map_err(|error| {
                        format!(
                            "Prepare existing text for rich formatting: {}",
                            error.message
                        )
                    })?;
                    if parsed.plain_template != field.value {
                        return Err("Normalize existing placeholders and percent escapes before enabling rich text".into());
                    }
                }
                let header = source
                    .lines()
                    .position(|line| line.trim() == "@dialogue 1")
                    .ok_or("Missing dialogue version header")?
                    + 1;
                let at = line_range(source, header)?.end;
                patches.push(insert(at, format!("@text rich{newline}")));
            }
        }
        GraphEdit::DisableRichText => {
            if document.rich_text {
                let header = source
                    .lines()
                    .position(|line| line.trim() == "@text rich")
                    .ok_or("Missing rich-text header")?
                    + 1;
                patches.push(remove_line(source, header)?);
            }
        }
        GraphEdit::SetContractModule { contract, module } => {
            let existing = match contract.as_str() {
                "context" => &document.context,
                "actions" => &document.actions,
                "events" => &document.events,
                _ => return Err("Choose context, actions or events".into()),
            };
            let directive = header_module(module, &format!("@{contract}"))?;
            patches.extend(header_patch(
                source,
                document,
                existing
                    .as_ref()
                    .map(|import| import.module.span.start.line),
                directive,
                newline,
            )?);
        }
        GraphEdit::SetCastModule { alias, module } => {
            let existing = document
                .imports
                .iter()
                .find(|import| import.alias.value == alias)
                .ok_or("Cast alias no longer exists")?;
            let directive = header_module(module, &format!("@characters {alias}"))?;
            patches.extend(header_patch(
                source,
                document,
                Some(existing.module.span.start.line),
                directive,
                newline,
            )?);
        }
        GraphEdit::SetBinding {
            name,
            path,
            fallback,
        } => {
            if !super::identifier(&name) || name.contains(['.', '-']) {
                return Err("Use a simple binding identifier".into());
            }
            let existing = document
                .bindings
                .iter()
                .find(|binding| binding.name.value == name);
            let directive = path
                .map(|path| {
                    if !super::identifier(&path) || path.contains('-') {
                        return Err("Choose a typed context or locals field".into());
                    }
                    let mut directive = format!("@bind {name} {path}");
                    if let Some(fallback) = fallback {
                        let literal = match fallback {
                            serde_json::Value::String(value) => quoted_header_value(&value),
                            serde_json::Value::Number(_) | serde_json::Value::Bool(_) => {
                                fallback.to_string()
                            }
                            _ => {
                                return Err("Use a string, finite number or boolean default".into())
                            }
                        };
                        directive.push_str(&format!(" default {literal}"));
                    }
                    Ok::<_, String>(directive)
                })
                .transpose()?;
            patches.extend(header_patch(
                source,
                document,
                existing.map(|binding| binding.name.span.start.line),
                directive,
                newline,
            )?);
        }
        GraphEdit::SetLocalSpeaker { id, name } => {
            let existing = document
                .speakers
                .iter()
                .find(|speaker| speaker.id.value == id)
                .ok_or("Local speaker no longer exists")?;
            let directive = name
                .map(|name| {
                    validate_text(&name)?;
                    Ok::<_, String>(format!("@character {id} {}", quoted_header_value(&name)))
                })
                .transpose()?;
            patches.extend(header_patch(
                source,
                document,
                Some(existing.span.start.line),
                directive,
                newline,
            )?);
        }
        GraphEdit::ImportCast { module, alias } => {
            if !super::valid_module_name(&module)
                || !super::identifier(&alias)
                || alias.contains(['.', '-'])
            {
                return Err("Choose a project module and a simple cast alias".into());
            }
            if matches!(alias.as_str(), "__context" | "__actions" | "__events") {
                return Err("Choose an alias that is not reserved for a dialogue contract".into());
            }
            let first = document
                .sections
                .first()
                .ok_or("Dialogue needs a section")?;
            let at = line_range(source, first.label.span.start.line)?.start;
            patches.push(insert(
                at,
                format!("@characters {alias} \"{module}\"{newline}"),
            ));
        }
        GraphEdit::AddLocalSpeaker { id, name } => {
            if !super::identifier(&id) {
                return Err("Use a valid speaker identifier".into());
            }
            validate_text(&name)?;
            let quoted = quoted_header_value(&name);
            let first = document
                .sections
                .first()
                .ok_or("Dialogue needs a section")?;
            let at = line_range(source, first.label.span.start.line)?.start;
            patches.push(insert(at, format!("@character {id} {quoted}{newline}")));
        }
        GraphEdit::SetDocumentId { id } => {
            if document.document_id.is_some() {
                return Err("Use Rename Symbol to change an existing document ID".into());
            }
            if !flow::valid_label(&id) {
                return Err("Use a valid document ID".into());
            }
            let first = document
                .sections
                .first()
                .ok_or("Dialogue needs a section")?;
            let at = line_range(source, first.label.span.start.line)?.start;
            patches.push(insert(at, format!("@document {id}{newline}")));
        }
        GraphEdit::SetEntry { section, public } => {
            let node = find_section(document, &section)?;
            let first = document
                .sections
                .first()
                .ok_or("Dialogue needs a section")?;
            if node.label == first.label {
                if !public {
                    return Err("The first section is always a public entry".into());
                }
            } else {
                let existing = document
                    .external_entries
                    .iter()
                    .find(|entry| entry.value == section);
                match (public, existing) {
                    (true, None) => {
                        let at = line_range(source, first.label.span.start.line)?.start;
                        patches.push(insert(at, format!("@entry {section}{newline}")));
                    }
                    (false, Some(entry)) => {
                        patches.push(remove_line(source, entry.span.start.line)?)
                    }
                    _ => {}
                }
            }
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
        GraphEdit::DuplicateSection { section, label } => {
            let node = find_section(document, &section)?;
            validate_label(document, &label)?;
            let start = line_range(source, node.label.span.start.line)?.start;
            let end = section_end(source, document, node)?;
            let mut identities: Vec<_> = node.lines.iter().flat_map(line_identities).collect();
            if let Some(action) = &node.action {
                identities.push((&action.id, "action"));
            }
            let mut replacements =
                copied_identities(path, source, document, &label, reserved, identities)?;
            replacements.push(replace(source, node.label.span, label.clone())?);
            let index = document
                .sections
                .iter()
                .position(|candidate| candidate.label == node.label)
                .ok_or("Section no longer exists")?;
            for route in &preview.routes {
                if route.section == index && route.target.value == section {
                    replacements.push(replace(source, route.target.span, label.clone())?);
                }
            }
            let copied = copy_content(path, source, start..end, replacements)?;
            let separator = if source.ends_with('\n') {
                newline.to_owned()
            } else {
                newline.repeat(2)
            };
            let suffix = if copied.ends_with('\n') { "" } else { newline };
            patches.push(insert(source.len(), format!("{separator}{copied}{suffix}")));
        }
        GraphEdit::PasteSections {
            source: copied,
            labels,
            same_document,
        } => {
            let content = paste_section_content(
                path,
                &copied,
                document,
                &labels,
                same_document,
                reserved,
                newline,
            )?;
            let separator = if source.ends_with('\n') {
                newline.to_owned()
            } else {
                newline.repeat(2)
            };
            patches.push(insert(source.len(), format!("{separator}{content}")));
        }
        GraphEdit::PasteLines {
            source: copied,
            origin,
            ids,
            section,
            before,
        } => {
            if ids.is_empty() || ids.len() > 100 {
                return Err("Copy up to 100 lines at a time".into());
            }
            let copied_document = clipboard_document(path, &copied, document)?;
            let origin = find_section(&copied_document, &origin)?;
            let destination = find_section(document, &section)?;
            let (_, before) = find_line(destination, &before)?;
            let selection = ids.iter().collect::<BTreeSet<_>>();
            if selection.len() != ids.len() || ids.iter().any(|id| find_line(origin, id).is_err()) {
                return Err("Copied lines no longer exist".into());
            }
            let mut used = used_identities(document, reserved);
            used.extend(used_identities(&copied_document, &BTreeSet::new()));
            let mut content = String::new();
            for (index, line) in origin
                .lines
                .iter()
                .enumerate()
                .filter(|(_, line)| selection.contains(&line.text.id.value))
            {
                compatible_line(&copied_document, document, line, false)?;
                let identities = line_identities(line)
                    .into_iter()
                    .filter(|(_, role)| matches!(*role, "line" | "event"));
                let replacements =
                    clipboard_identities(path, &copied, document, &section, &mut used, identities)?;
                let row = copy_line_content(
                    path,
                    &copied,
                    &copied_document,
                    origin,
                    index,
                    replacements,
                )?;
                content.push_str(&row.replace("\r\n", "\n").replace('\n', newline));
                if !content.ends_with(newline) {
                    content.push_str(newline);
                }
            }
            patches.push(insert(line_start(source, before)?, content));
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
        GraphEdit::AddLine {
            section,
            before,
            speaker,
            text,
            presentation,
        } => {
            validate_utterance(speaker.as_deref(), &text)?;
            let node = find_section(document, &section)?;
            let (_, next) = find_line(node, &before)?;
            let id = fresh_text_id(path, document, &section, "line", reserved)
                .ok_or("Cannot allocate text identity")?;
            let mut authored = format!(
                "// @id {id}{newline}{}: {text}{newline}",
                speaker.as_deref().unwrap_or("")
            );
            if let Some(presentation) = presentation {
                if let Some(expression) = presentation.expression {
                    authored.push_str(&expression_directive(&expression)?);
                    authored.push_str(newline);
                }
                if let Some(speech) = presentation.speech {
                    authored.push_str(&speech_directive(&speech)?);
                    authored.push_str(newline);
                }
                if let Some(voice) = presentation.voice.filter(|value| !value.is_null()) {
                    authored.push_str(&voice_directive(&voice)?);
                    authored.push_str(newline);
                }
                if let Some(timing) = presentation.timing.filter(|value| !value.is_null()) {
                    authored.push_str(&timing_directive(&timing)?);
                    authored.push_str(newline);
                }
            }
            patches.push(insert(line_start(source, next)?, authored));
        }
        GraphEdit::WriteLine {
            section,
            id,
            speaker,
            text,
            presentation,
        } => {
            validate_utterance(speaker.as_deref(), &text)?;
            let node = find_section(document, &section)?;
            let (_, line) = find_line(node, &id)?;
            let old = line.speaker.as_ref().map(|name| name.value.as_str());
            if old != speaker.as_deref() {
                if presentation.is_none()
                    && (line.expression.is_some()
                        || matches!(line.speech, Some(super::DialogueSpeech::Character)))
                {
                    return Err("Change the expression or character speech setting in source before changing this speaker".into());
                }
                if let Some(old) = &line.speaker {
                    patches.push(replace(source, old.span, speaker.unwrap_or_default())?);
                } else if let Some(speaker) = speaker {
                    let row = line_range(source, line.text.span.start.line)?;
                    let colon = source[row.clone()]
                        .find(':')
                        .ok_or("Narration marker no longer exists")?;
                    patches.push(insert(row.start + colon, speaker));
                }
            }
            if super::preview::authored_text(source, line.text.span) != Some(text.as_str()) {
                patches.push(replace(source, line.text.span, text)?);
            }
            if let Some(presentation) = presentation {
                write_presentation_patches(source, line, &presentation, newline, &mut patches)?;
            }
        }
        GraphEdit::AddEvent { section, id, event } => {
            let node = find_section(document, &section)?;
            let (_, line) = find_line(node, &id)?;
            let directive = event_directive(path, document, &section, None, event, reserved)?;
            let last = line
                .events
                .last()
                .map_or(line.text.span.end.line, |event| event.span.end.line);
            patches.push(insert_after_line(source, last, directive, newline)?);
        }
        GraphEdit::EditEvent {
            section,
            id,
            index,
            event,
        } => {
            let node = find_section(document, &section)?;
            let (_, line) = find_line(node, &id)?;
            let old = line
                .events
                .get(index)
                .ok_or("Notification no longer exists")?;
            let directive = event_directive(path, document, &section, Some(old), event, reserved)?;
            patches.push(replace(source, old.span, directive)?);
        }
        GraphEdit::RemoveEvent { section, id, index } => {
            let node = find_section(document, &section)?;
            let (_, line) = find_line(node, &id)?;
            let event = line
                .events
                .get(index)
                .ok_or("Notification no longer exists")?;
            patches.push(remove_line(source, event.span.start.line)?);
        }
        GraphEdit::MoveEvent {
            section,
            id,
            index,
            direction,
        } => {
            let node = find_section(document, &section)?;
            let (_, line) = find_line(node, &id)?;
            let event = line
                .events
                .get(index)
                .ok_or("Notification no longer exists")?;
            let next = match direction {
                EventDirection::Up => index.checked_sub(1),
                EventDirection::Down => index.checked_add(1),
            };
            let other = next
                .and_then(|index| line.events.get(index))
                .ok_or("No adjacent notification")?;
            let authored = |event: &super::DialogueEvent| {
                super::preview::authored_text(source, event.span)
                    .ok_or("Notification source no longer exists")
            };
            patches.push(replace(source, event.span, authored(other)?.to_owned())?);
            patches.push(replace(source, other.span, authored(event)?.to_owned())?);
        }
        GraphEdit::DuplicateEvent { section, id, index } => {
            let node = find_section(document, &section)?;
            let (_, line) = find_line(node, &id)?;
            let event = line
                .events
                .get(index)
                .ok_or("Notification no longer exists")?;
            let range = offset(source, event.span.start)?..offset(source, event.span.end)?;
            let replacements = copied_identities(
                path,
                source,
                document,
                &section,
                reserved,
                event.id.as_ref().map(|id| (id, "event")),
            )?;
            let copied = copy_content(path, source, range, replacements)?;
            patches.push(insert_after_line(
                source,
                event.span.end.line,
                copied,
                newline,
            )?);
        }
        GraphEdit::RemoveLine { section, id } => {
            let node = find_section(document, &section)?;
            let (index, _) = find_line(node, &id)?;
            let range = movable_line_range(source, node, index)?;
            let mut start = range.start;
            for raw in source[range].split_inclusive('\n') {
                let end = start + raw.len();
                let trimmed = raw.trim();
                if !trimmed.is_empty()
                    && (!trimmed.starts_with("//")
                        || super::assists::text_ids(trimmed).next().is_some())
                {
                    patches.push(Patch {
                        range: start..end,
                        text: String::new(),
                    });
                }
                start = end;
            }
        }
        GraphEdit::MoveLine {
            section,
            id,
            before,
        } => {
            let node = find_section(document, &section)?;
            let (index, _) = find_line(node, &id)?;
            let (_, target) = find_line(node, &before)?;
            let range = movable_line_range(source, node, index)?;
            let destination = line_start(source, target)?;
            if !range.contains(&destination) && destination != range.end {
                patches.push(insert(destination, source[range.clone()].to_owned()));
                patches.push(Patch {
                    range,
                    text: String::new(),
                });
            }
        }
        GraphEdit::DuplicateLine { section, id } => {
            let node = find_section(document, &section)?;
            let (index, line) = find_line(node, &id)?;
            let start = line_start(source, line)?;
            let identities = line_identities(line)
                .into_iter()
                .filter(|(_, role)| matches!(*role, "line" | "event"));
            let replacements =
                copied_identities(path, source, document, &section, reserved, identities)?;
            let copied = copy_line_content(path, source, document, node, index, replacements)?;
            let suffix = if copied.ends_with('\n') { "" } else { newline };
            patches.push(insert(start, format!("{copied}{suffix}")));
        }
        GraphEdit::EndSection { section } => {
            let node = find_section(document, &section)?;
            let line = node
                .lines
                .last()
                .ok_or("Only an utterance can end a conversation")?;
            if !line.end {
                patches.push(terminal_patch(source, line, true)?);
                let mut lines: BTreeSet<_> = line.choices.iter().flat_map(choice_lines).collect();
                if let Some(fallback) = &line.fallback {
                    lines.insert(fallback.span.start.line);
                }
                for line in lines {
                    patches.push(remove_line(source, line)?);
                }
            }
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
            let id = fresh_text_id(path, document, &section, "choice", reserved)
                .ok_or("Cannot allocate text identity")?;
            patches.extend(add_choice_patches(
                source, document, node, &target, &text, &id, newline,
            )?);
        }
        GraphEdit::AddConnectedChoice {
            section,
            label,
            text,
            section_text,
        } => {
            let node = find_section(document, &section)?;
            validate_label(document, &label)?;
            validate_text(&text)?;
            validate_utterance(None, &section_text)?;
            let choice_id = fresh_text_id(path, document, &section, "choice", reserved)
                .ok_or("Cannot allocate choice identity")?;
            let line_id = fresh_text_id(path, document, &label, "line", reserved)
                .ok_or("Cannot allocate section identity")?;
            patches.extend(add_choice_patches(
                source, document, node, &label, &text, &choice_id, newline,
            )?);
            let section = append_section(source, &label, None, &section_text, &line_id, newline);
            // When both insertions occur at EOF, submit one ordered source edit.
            if let Some(choice) = patches
                .last_mut()
                .filter(|patch| patch.range == section.range)
            {
                choice.text.push_str(&section.text);
            } else {
                patches.push(section);
            }
        }
        GraphEdit::EditChoice {
            section,
            id,
            target,
            text,
            visible,
            enabled,
            reason,
            fallback,
        } => {
            let node = find_section(document, &section)?;
            let (line, choice) = node
                .lines
                .iter()
                .find_map(|line| {
                    line.choices
                        .iter()
                        .find(|choice| choice.text.id.value == id)
                        .map(|choice| (line, choice))
                })
                .ok_or("Choice identity no longer exists")?;
            validate_text(&text)?;
            if !super::valid_target(&target) {
                return Err("Choose a valid choice destination".into());
            }
            if choice.target.value != target {
                patches.push(replace(source, choice.target.span, target)?);
            }
            if super::preview::authored_text(source, choice.text.span) != Some(text.as_str()) {
                patches.push(replace(source, choice.text.span, text)?);
            }
            let (visible, enabled, reason, fallback) = (
                visible.as_deref(),
                enabled.as_deref(),
                reason.as_deref(),
                fallback.as_deref(),
            );
            if document.context.is_none()
                && [visible, enabled, reason, fallback]
                    .iter()
                    .any(|v| v.is_some())
            {
                return Err(
                    "Choice conditions, reasons and fallback require an @context definition".into(),
                );
            }
            let raw = &source[line_range(source, choice.text.span.start.line)?];
            let indent = &raw[..raw.len() - raw.trim_start().len()];
            let mut additions = String::new();
            for (directive, existing, value) in [
                ("@visible", choice.visible_expression_span, visible),
                ("@enabled", choice.enabled_expression_span, enabled),
            ] {
                match (existing, value) {
                    (Some(span), Some(value)) => {
                        validate_text(value)?;
                        if super::preview::authored_text(source, span) != Some(value) {
                            patches.push(replace(source, span, value.to_owned())?);
                        }
                    }
                    (Some(span), None) => patches.push(remove_line(source, span.start.line)?),
                    (None, Some(value)) => {
                        validate_text(value)?;
                        additions.push_str(&format!("{indent}{directive} {value}{newline}"));
                    }
                    (None, None) => {}
                }
            }
            match (&choice.reason, reason) {
                (Some(existing), Some(text)) => {
                    validate_text(text)?;
                    if super::preview::authored_text(source, existing.span) != Some(text) {
                        patches.push(replace(source, existing.span, text.to_owned())?);
                    }
                }
                (Some(existing), None) => {
                    patches.push(remove_line(source, existing.id.span.start.line)?);
                    patches.push(remove_line(source, existing.span.start.line)?);
                }
                (None, Some(text)) => {
                    validate_text(text)?;
                    let id = fresh_text_id(path, document, &node.label.value, "reason", reserved)
                        .ok_or("Cannot allocate disabled reason identity")?;
                    additions.push_str(&format!(
                        "{indent}// @id {id}{newline}{indent}@reason {text}{newline}"
                    ));
                }
                (None, None) => {}
            }
            let last_row = *choice_lines(choice)
                .last()
                .ok_or("Choice has no source rows")?;
            let at = line_range(source, last_row)?.end;

            match (&line.fallback, fallback) {
                (Some(existing), Some(target)) if existing.value != target => {
                    patches.push(replace(source, existing.span, target.to_owned())?);
                }
                (Some(existing), None) => {
                    patches.push(remove_line(source, existing.span.start.line)?)
                }
                (None, Some(target)) => {
                    let last = line.choices.last().ok_or("Fallback requires a choice")?;
                    let fallback_at = line_range(
                        source,
                        *choice_lines(last)
                            .last()
                            .ok_or("Choice has no source rows")?,
                    )?
                    .end;
                    let fallback_text = format!("{indent}@fallback {target}{newline}");
                    if fallback_at == at {
                        additions.push_str(&fallback_text);
                    } else {
                        patches.push(insert_choice_content(
                            source,
                            fallback_at,
                            &fallback_text,
                            newline,
                        ));
                    }
                }
                _ => {}
            }
            if let Some(target) = fallback {
                if !super::valid_target(target) {
                    return Err("Choose a valid fallback destination".into());
                }
            }
            if !additions.is_empty() {
                patches.push(insert_choice_content(source, at, &additions, newline));
            }
        }
        GraphEdit::DuplicateChoice { route } => {
            let edge = preview.routes.get(route).ok_or("Route no longer exists")?;
            let DialogueRouteKind::Choice { line, choice } = edge.kind else {
                return Err("Only choices can be duplicated".into());
            };
            let node = &document.sections[edge.section];
            let item = &node.lines[line].choices[choice];
            let mut identities = vec![(&item.text.id, "choice")];
            if let Some(reason) = &item.reason {
                identities.push((&reason.id, "reason"));
            }
            let replacements = copied_identities(
                path,
                source,
                document,
                &node.label.value,
                reserved,
                identities,
            )?;
            let copied = choice_content(path, source, item, replacements)?;
            let at = line_range(source, item.text.id.span.start.line)?.start;
            patches.push(insert_choice_content(source, at, &copied, newline));
        }
        GraphEdit::MoveChoice { route, before } => {
            let edge = preview.routes.get(route).ok_or("Route no longer exists")?;
            let DialogueRouteKind::Choice { line, choice } = edge.kind else {
                return Err("Only choices can be reordered".into());
            };
            let node = &document.sections[edge.section];
            let utterance = &node.lines[line];
            let choices = &utterance.choices;
            let target = before
                .as_ref()
                .map(|id| {
                    choices
                        .iter()
                        .position(|candidate| candidate.text.id.value == *id)
                        .ok_or("Choose a destination within the same utterance")
                })
                .transpose()?
                .unwrap_or(choices.len());
            if target != choice && target != choice + 1 {
                let item = &choices[choice];
                let at = if let Some(next) = choices.get(target) {
                    line_range(source, next.text.id.span.start.line)?.start
                } else {
                    let last = choices.last().ok_or("Choice no longer exists")?;
                    line_range(
                        source,
                        *choice_lines(last)
                            .last()
                            .ok_or("Choice has no source rows")?,
                    )?
                    .end
                };
                let copied = choice_content(path, source, item, Vec::new())?;
                patches.push(insert_choice_content(source, at, &copied, newline));
                for line in choice_lines(item) {
                    patches.push(remove_line(source, line)?);
                }
                relocate_early_fallback(source, utterance, choice, newline, &mut patches)?;
            }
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
                    let mut lines = choice_lines(item);
                    if utterance.choices.len() == 1 {
                        if let Some(fallback) = &utterance.fallback { lines.insert(fallback.span.start.line); }
                        patches.push(terminal_patch(source, utterance, true)?);
                    } else {
                        relocate_early_fallback(source, utterance, choice, newline, &mut patches)?;
                    }
                    for line in lines { patches.push(remove_line(source, line)?); }
                }
                DialogueRouteKind::Fallback { .. } => patches.push(remove_name_line(source, &edge.target)?),
                _ => return Err("This control section requires its route. Redirect it or remove the section instead".into()),
            }
        }
    }
    let proposed = apply_patches(path, source, patches)?;
    let updated = parse_dialogue_source(path, &proposed.text).map_err(|errors| {
        errors
            .first()
            .map(|error| error.message.clone())
            .unwrap_or_else(|| "Proposed dialogue is invalid".into())
    })?;
    if disabling_rich
        && !text_fields(document)
            .map(|field| &field.value)
            .eq(text_fields(&updated).map(|field| &field.value))
    {
        return Err("Normalize rich text and percent escapes before disabling rich mode".into());
    }
    Ok(proposed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_paste_remaps_group_routes_and_allocates_fresh_owned_text() {
        let source = "@dialogue 1\r\n@document origin\r\n[alpha]\r\n// @id origin.alpha\r\n: Hello.\r\n// @id origin.next\r\n-> Next [target:beta]\r\n[beta]\r\n// @id origin.beta\r\n: Again.\r\n// @id origin.back\r\n-> Back [target:alpha]\r\n[done]\r\n// @id origin.done\r\n: Done. (end)";
        let path = Path::new("scene.tdialogue");
        let reserved = BTreeSet::from(["origin.alpha_copy.line".to_owned()]);
        let paste = propose(
            path,
            source,
            GraphEdit::PasteSections {
                source: source.into(),
                labels: vec!["beta".into(), "alpha".into()],
                same_document: true,
            },
            &reserved,
        )
        .unwrap();
        assert!(paste.text.starts_with(source));
        assert!(paste
            .text
            .contains("[alpha_copy]\r\n// @id origin.alpha_copy.line.2"));
        assert!(paste.text.contains("-> Next [target:beta_copy]"));
        assert!(paste.text.contains("-> Back [target:alpha_copy]"));
        assert!(!paste.text.replace("\r\n", "").contains('\n'));
        let destination = "@dialogue 1\n@document destination\n[start]\n// @id destination.start\n: Start. (end)\n";
        let copied = propose(
            path,
            destination,
            GraphEdit::PasteSections {
                source: source.into(),
                labels: vec!["alpha".into(), "beta".into()],
                same_document: false,
            },
            &BTreeSet::new(),
        )
        .unwrap();
        assert!(copied.text.contains("// @id destination.alpha.line"));
        assert!(copied.text.contains("-> Next [target:beta]"));
        assert!(propose(
            path,
            destination,
            GraphEdit::PasteSections {
                source: source.into(),
                labels: vec!["alpha".into()],
                same_document: false
            },
            &BTreeSet::new()
        )
        .is_err());
        let lines = propose(
            path,
            destination,
            GraphEdit::PasteLines {
                source: source.into(),
                origin: "done".into(),
                ids: vec!["origin.done".into()],
                section: "start".into(),
                before: "destination.start".into(),
            },
            &BTreeSet::new(),
        )
        .unwrap();
        assert!(lines.text.contains(
            "// @id destination.start.line\n: Done.\n// @id destination.start\n: Start. (end)"
        ));
    }

    fn edit(source: &str, operation: GraphEdit) -> String {
        let reserved = super::super::assists::text_ids(source)
            .map(str::to_owned)
            .collect();
        propose(Path::new("scene.tdialogue"), source, operation, &reserved)
            .unwrap()
            .text
    }

    #[test]
    fn enable_rich_text_preserves_existing_prose_and_crlf() {
        let source = "@dialogue 1\r\n[start]\r\n// @id hello\r\n: Hello %{name} \\[hi\\] (end)\r\n";
        let proposed = edit(source, GraphEdit::EnableRichText);
        assert_eq!(
            proposed,
            source.replacen("@dialogue 1\r\n", "@dialogue 1\r\n@text rich\r\n", 1)
        );
    }

    #[test]
    fn line_presentation_preserves_other_metadata_and_text_identity() {
        let source = "@dialogue 1\r\n@characters Cast \"cast\"\r\n[start]\r\n// @id greet\r\nCast.Guide: Hello.\r\n@expression happy\r\n// note\r\n@speech character\r\n@timing hold 1 fade 0\r\n// @id last\r\n: Bye. (end)";
        let revised = edit(
            source,
            GraphEdit::WriteLine {
                section: "start".into(),
                id: "greet".into(),
                speaker: Some("Cast.Guide".into()),
                text: "Hello.".into(),
                presentation: Some(LinePresentation {
                    expression: Some("worried".into()),
                    speech: Some(serde_json::json!("off")),
                    voice: None,
                    timing: None,
                }),
            },
        );
        assert_eq!(
            revised,
            source
                .replace("@expression happy", "@expression worried")
                .replace("@speech character", "@speech off")
        );
        let removed = edit(
            &revised,
            GraphEdit::WriteLine {
                section: "start".into(),
                id: "greet".into(),
                speaker: None,
                text: "Hello.".into(),
                presentation: Some(LinePresentation::default()),
            },
        );
        assert_eq!(
            removed,
            source
                .replace("Cast.Guide: Hello.", ": Hello.")
                .replace("@expression happy\r\n", "")
                .replace("@speech character\r\n", "")
        );
        let added = edit(
            &removed,
            GraphEdit::AddLine {
                section: "start".into(),
                before: "last".into(),
                speaker: Some("Cast.Guide".into()),
                text: "Another line.".into(),
                presentation: Some(LinePresentation {
                    expression: Some("happy".into()),
                    speech: Some(serde_json::json!("character")),
                    voice: None,
                    timing: None,
                }),
            },
        );
        assert!(added.contains(
            "Cast.Guide: Another line.\r\n@expression happy\r\n@speech character\r\n// @id last"
        ));
        assert!(added.ends_with(": Bye. (end)"));
    }

    #[test]
    fn header_edits_preserve_comments_and_validate_literal_values() {
        let source = "@dialogue 1\r\n@context \"story\"\r\n// binding note\r\n@bind name context.name default \"Guest\"\r\n@character Guide \"Guide\"\r\n[start]\r\n// @id hello\r\nGuide: Hello, %{name}. (end)";
        let updated = edit(
            source,
            GraphEdit::SetBinding {
                name: "name".into(),
                path: Some("context.nickname".into()),
                fallback: Some(serde_json::json!("A \"friend\" [guest]")),
            },
        );
        assert!(updated.contains("// binding note\r\n@bind name context.nickname default \"A \\\"friend\\\" \\[guest\\]\"\r\n"));
        let updated = edit(
            &updated,
            GraphEdit::SetLocalSpeaker {
                id: "Guide".into(),
                name: Some("Harbor guide".into()),
            },
        );
        let updated = edit(
            &updated,
            GraphEdit::SetContractModule {
                contract: "context".into(),
                module: Some("story.new".into()),
            },
        );
        assert!(updated.contains("@context \"story.new\"\r\n"));
        assert!(updated.contains("@character Guide \"Harbor guide\"\r\n"));
        assert!(updated.ends_with("Guide: Hello, %{name}. (end)"));
        assert!(propose(
            Path::new("scene.tdialogue"),
            &updated,
            GraphEdit::SetBinding {
                name: "name".into(),
                path: Some("context.name\n@document bad".into()),
                fallback: None
            },
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn timing_edits_add_replace_and_clear_without_touching_events() {
        let source =
            "@dialogue 1\r\n[start]\r\n// @id hello\r\n: Hello. (end)\r\n@event shown 0 pulse";
        let operation = |timing| GraphEdit::WriteLine {
            section: "start".into(),
            id: "hello".into(),
            speaker: None,
            text: "Hello.".into(),
            presentation: Some(LinePresentation {
                timing,
                ..Default::default()
            }),
        };
        let added = edit(
            source,
            operation(Some(serde_json::json!({"hold":2.5,"fade":0.25}))),
        );
        assert!(added.contains("@timing hold 2.5 fade 0.25\r\n@event"));
        assert_eq!(edit(&added, operation(None)), added);
        let updated = edit(
            &added,
            operation(Some(serde_json::json!({"hold":0,"fade":1}))),
        );
        assert!(updated.contains("@timing hold 0 fade 1\r\n@event"));
        assert_eq!(
            edit(&updated, operation(Some(serde_json::Value::Null))),
            source
        );
        assert!(propose(
            Path::new("scene.tdialogue"),
            source,
            operation(Some(serde_json::json!({"hold":-1,"fade":0}))),
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn notification_edits_preserve_owner_comments_identity_and_crlf() {
        let source = "@dialogue 1\r\n@document harbor\r\n@events \"events\"\r\n[start]\r\n// @id hello\r\n: Hello.\r\n@event shown 0 pulse [id:hello.pulse] \"soft\"\r\n// Keep this note\r\n@timing hold 1 fade 0\r\n// @id go\r\n-> Go [target:done]\r\n[done]\r\n// @id bye\r\n: Bye. (end)";
        let typed = |id, payload| EventStep::Typed {
            name: "reward".into(),
            id,
            anchor: "revealed".into(),
            delay: "0.25".into(),
            payload,
        };
        let added = edit(
            source,
            GraphEdit::AddEvent {
                section: "start".into(),
                id: "hello".into(),
                event: typed(None, serde_json::json!({"coins":2,"item":{"id":"shell"}})),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &added).unwrap();
        let event = &parsed.sections[0].lines[0].events[1];
        let generated_id = event.id.as_ref().unwrap().value.clone();
        assert_eq!(event.data.as_ref().unwrap()["item"]["id"], "shell");
        let moved = edit(
            &added,
            GraphEdit::MoveEvent {
                section: "start".into(),
                id: "hello".into(),
                index: 1,
                direction: EventDirection::Up,
            },
        );
        let duplicated = edit(
            &moved,
            GraphEdit::DuplicateEvent {
                section: "start".into(),
                id: "hello".into(),
                index: 0,
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &duplicated).unwrap();
        let events = &parsed.sections[0].lines[0].events;
        assert_eq!(events[0].id.as_ref().unwrap().value, generated_id);
        assert_ne!(events[0].id, events[1].id);
        assert_eq!(events[0].data, events[1].data);
        let edited = edit(
            &duplicated,
            GraphEdit::EditEvent {
                section: "start".into(),
                id: "hello".into(),
                index: 0,
                event: typed(
                    Some("harbor.reward".into()),
                    serde_json::json!({"coins":4,"item":{"id":"pearl"}}),
                ),
            },
        );
        assert!(edited.contains("@emit revealed 0.25 reward [id:harbor.reward]"));
        let removed = edit(
            &edited,
            GraphEdit::RemoveEvent {
                section: "start".into(),
                id: "hello".into(),
                index: 1,
            },
        );
        assert!(removed.contains("// Keep this note\r\n@timing hold 1 fade 0\r\n// @id go"));
        assert!(removed.ends_with(": Bye. (end)"));
        assert!(propose(
            Path::new("scene.tdialogue"),
            &removed,
            GraphEdit::EditEvent {
                section: "start".into(),
                id: "hello".into(),
                index: 0,
                event: typed(Some("hello.pulse".into()), serde_json::json!({}))
            },
            &BTreeSet::new()
        )
        .is_err());
        assert!(propose(
            Path::new("scene.tdialogue"),
            &removed,
            GraphEdit::AddEvent {
                section: "start".into(),
                id: "hello".into(),
                event: typed(None, serde_json::json!("{\"coins\":1,\"coins\":2}"))
            },
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn rich_mode_can_be_disabled_if_text_keeps_its_meaning() {
        let plain = "@dialogue 1\n[start]\n// @id hi\n: Hello (end)";
        let rich = edit(plain, GraphEdit::EnableRichText);
        assert_eq!(edit(&rich, GraphEdit::DisableRichText), plain);
        let marked = rich.replace("Hello", "[em]Hello[/em]");
        assert!(propose(
            Path::new("scene.tdialogue"),
            &marked,
            GraphEdit::DisableRichText,
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn voice_metadata_uses_explicit_clear_and_preserves_other_fields() {
        let source = "@dialogue 1\r\n[start]\r\n// @id hello\r\n: Hello. (end)\r\n@voice {\"cue\":\"old\",\"sourceLocale\":\"en\",\"fallback\":\"silent\"}\r\n@timing hold 1 fade 0";
        let operation = |voice| GraphEdit::WriteLine {
            section: "start".into(),
            id: "hello".into(),
            speaker: None,
            text: "Hello.".into(),
            presentation: Some(LinePresentation {
                expression: None,
                speech: None,
                voice,
                timing: None,
            }),
        };
        assert_eq!(edit(source, operation(None)), source);
        let revised = edit(
            source,
            operation(Some(
                serde_json::json!({"cue":"new","sourceLocale":"fr","fallback":"source","mixSpeech":true}),
            )),
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &revised).unwrap();
        assert_eq!(
            parsed.sections[0].lines[0].voice.as_ref().unwrap()["cue"],
            "new"
        );
        assert!(revised.ends_with("@timing hold 1 fade 0"));
        let cleared = edit(&revised, operation(Some(serde_json::Value::Null)));
        assert!(!cleared.contains("@voice"));
        assert!(cleared.contains("// @id hello\r\n: Hello. (end)\r\n@timing"));
    }

    #[test]
    fn line_presentation_can_replace_speech_with_expression_at_same_offset() {
        let source = "@dialogue 1\n@characters Cast \"cast\"\n[start]\n// @id hi\nCast.Guide: Hello. (end)\n@speech character";
        let proposal = propose(
            Path::new("scene.tdialogue"),
            source,
            GraphEdit::WriteLine {
                section: "start".into(),
                id: "hi".into(),
                speaker: Some("Cast.Guide".into()),
                text: "Hello.".into(),
                presentation: Some(LinePresentation {
                    expression: Some("happy".into()),
                    speech: None,
                    voice: None,
                    timing: None,
                }),
            },
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(proposal.edits.len(), 1);
        assert_eq!(
            proposal.text,
            source.replace("@speech character", "@expression happy")
        );
    }

    #[test]
    fn visual_lines_preserve_authored_metadata_and_terminal_flow() {
        let source = "@dialogue 1\r\n@character guide \"Guide\"\r\n[start]\r\n// @id one\r\n: First 🦆\r\n@timing hold 1 fade 0\r\n// keep note\r\n// @id last\r\nguide: Bye (end)\r\n";
        let added = edit(
            source,
            GraphEdit::AddLine {
                section: "start".into(),
                before: "last".into(),
                speaker: Some("guide".into()),
                text: "Second".into(),
                presentation: None,
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &added).unwrap();
        let id = parsed.sections[0].lines[1].text.id.value.clone();
        let revised = edit(
            &added,
            GraphEdit::WriteLine {
                section: "start".into(),
                id: "one".into(),
                speaker: Some("guide".into()),
                text: "Changed 🦆".into(),
                presentation: None,
            },
        );
        assert!(revised.contains("guide: Changed 🦆\r\n@timing"));
        let moved = edit(
            &revised,
            GraphEdit::MoveLine {
                section: "start".into(),
                id: id.clone(),
                before: "one".into(),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &moved).unwrap();
        let lines = &parsed.sections[0].lines;
        assert_eq!(lines[0].text.id.value, id);
        assert!(lines[1].timing.is_some());
        assert!(lines[2].end);
        let removed = edit(
            &moved,
            GraphEdit::RemoveLine {
                section: "start".into(),
                id: "one".into(),
            },
        );
        assert!(removed.contains("// keep note"));
        assert!(!removed.contains("@timing"));
        assert!(!removed.replace("\r\n", "").contains('\n'));
        let reserved = BTreeSet::new();
        assert!(propose(
            Path::new("scene.tdialogue"),
            &removed,
            GraphEdit::RemoveLine {
                section: "start".into(),
                id: "last".into(),
            },
            &reserved
        )
        .is_err());
    }

    #[test]
    fn graph_edits_preserve_text_identities_comments_and_crlf() {
        let source = "@dialogue 1\r\n@document harbor\r\n[start]\r\n// @id harbor.hello\r\n: Héllo 🦆 (end)\r\n// Keep this note\r\n";
        let added = edit(
            source,
            GraphEdit::AddSection {
                label: "dock".into(),
                text: "Welcome.".into(),
                speaker: None,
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
                speaker: None,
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

    #[test]
    fn duplicating_sections_and_lines_remaps_owned_identities() {
        let source = "@dialogue 1\r\n@text rich\r\n@document harbor\r\n@context \"context\"\r\n@events \"events\"\r\n@actions \"actions\"\r\n[start]\r\n// @id hello\r\n: [em]Hello 🦆[/em]\r\n@emit shown 0 signal [id:hello.shown] {\"phase\":\"hello.shown\"}\r\n@timing hold 1 fade 0\r\n// @id again\r\n-> Again [target:start]\r\n@enabled context.ready\r\n// @id reason\r\n@reason Try later\r\n@fallback dock\r\n[dock]\r\n// @id bye\r\n: Goodbye (end)\r\n[act]\r\n@action remember [id:act.id] [success:act] [failure:dock] {}";
        let copied = edit(
            source,
            GraphEdit::DuplicateSection {
                section: "start".into(),
                label: "copy".into(),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &copied).unwrap();
        let original = &parsed.sections[0].lines[0];
        let copy = &parsed.sections[3].lines[0];
        assert_eq!(copy.text.rich, original.text.rich);
        assert_ne!(copy.text.id.value, original.text.id.value);
        assert_ne!(
            copy.events[0].id.as_ref().unwrap().value,
            original.events[0].id.as_ref().unwrap().value
        );
        assert_eq!(copy.events[0].data, original.events[0].data);
        assert_eq!(copy.timing.as_ref().unwrap().hold, "1");
        assert_ne!(
            copy.choices[0].text.id.value,
            original.choices[0].text.id.value
        );
        assert_ne!(
            copy.choices[0].reason.as_ref().unwrap().id.value,
            original.choices[0].reason.as_ref().unwrap().id.value
        );
        assert_eq!(copy.choices[0].target.value, "copy");
        assert_eq!(original.choices[0].target.value, "start");
        assert_eq!(copy.fallback.as_ref().unwrap().value, "dock");
        let copied = edit(
            &copied,
            GraphEdit::DuplicateSection {
                section: "act".into(),
                label: "act_copy".into(),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &copied).unwrap();
        let action = parsed.sections[4].action.as_ref().unwrap();
        assert_ne!(action.id.value, "act.id");
        assert_eq!(action.success.value, "act_copy");
        let copied = edit(
            &copied,
            GraphEdit::DuplicateLine {
                section: "start".into(),
                id: "hello".into(),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &copied).unwrap();
        let lines = &parsed.sections[0].lines;
        assert_eq!(lines.len(), 2);
        assert!(lines[0].choices.is_empty());
        assert_ne!(lines[0].events[0].id, lines[1].events[0].id);
        assert_eq!(lines[1].text.id.value, "hello");
        assert_eq!(lines[1].choices[0].text.id.value, "again");
        assert!(!copied.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn duplicating_terminal_line_and_ending_a_choice_section_preserve_flow() {
        let source = "@dialogue 1\n@context \"context\"\n[start]\n// @id hello\n: Welcome\n// @id go\n-> Go [target:dock]\n@enabled context.open\n// keep comment\n// @id reason\n@reason Try later\n@fallback dock\n[dock]\n// @id bye\n: Bye (end)";
        let copied = edit(
            source,
            GraphEdit::DuplicateLine {
                section: "dock".into(),
                id: "bye".into(),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &copied).unwrap();
        assert!(!parsed.sections[1].lines[0].end);
        assert!(parsed.sections[1].lines[1].end);
        assert_eq!(parsed.sections[1].lines[1].text.id.value, "bye");
        let ended = edit(
            &copied,
            GraphEdit::EndSection {
                section: "start".into(),
            },
        );
        assert!(ended.contains(": Welcome (end)\n// keep comment"));
        assert!(!ended.contains("@enabled"));
        assert!(!ended.contains("@reason"));
        assert!(!ended.contains("@fallback"));
        assert!(ended.ends_with(": Bye (end)"));
    }

    #[test]
    fn choice_duplicates_and_ordering_preserve_conditions_reasons_and_fallback() {
        let source = "@dialogue 1\r\n@text rich\r\n@document harbor\r\n@context \"context\"\r\n[start]\r\n// @id hello\r\n: Choose\r\n// @id first\r\n-> [em]Go[/em] [target:dock]\r\n@enabled context.open\r\n// keep this comment\r\n// @id reason\r\n@reason Try later\r\n@fallback dock\r\n// @id second\r\n-> Stay [target:start]\r\n[dock]\r\n// @id bye\r\n: Bye (end)\r\n";
        let moved_first = edit(
            source,
            GraphEdit::MoveChoice {
                route: 0,
                before: None,
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &moved_first).unwrap();
        let line = &parsed.sections[0].lines[0];
        assert_eq!(line.choices[0].text.id.value, "second");
        assert_eq!(line.choices[1].text.id.value, "first");
        assert_eq!(line.fallback.as_ref().unwrap().value, "dock");
        assert_eq!(moved_first.matches("// keep this comment").count(), 1);
        let removed_first = edit(source, GraphEdit::RemoveRoute { route: 0 });
        let parsed = parse_dialogue_source("scene.tdialogue", &removed_first).unwrap();
        let line = &parsed.sections[0].lines[0];
        assert_eq!(line.choices.len(), 1);
        assert_eq!(line.choices[0].text.id.value, "second");
        assert_eq!(line.fallback.as_ref().unwrap().value, "dock");
        assert_eq!(removed_first.matches("// keep this comment").count(), 1);
        let copied = edit(source, GraphEdit::DuplicateChoice { route: 0 });
        let parsed = parse_dialogue_source("scene.tdialogue", &copied).unwrap();
        let first = &parsed.sections[0].lines[0];
        let copy = &first.choices[0];
        let original = &first.choices[1];
        assert_eq!(copy.text.rich, original.text.rich);
        assert_eq!(
            copy.enabled.as_ref().unwrap().kind,
            original.enabled.as_ref().unwrap().kind
        );
        assert_ne!(copy.text.id.value, original.text.id.value);
        assert_ne!(
            copy.reason.as_ref().unwrap().id.value,
            original.reason.as_ref().unwrap().id.value
        );
        let copy_id = copy.text.id.value.clone();
        assert_eq!(first.fallback.as_ref().unwrap().value, "dock");
        let moved = edit(
            &copied,
            GraphEdit::MoveChoice {
                route: 1,
                before: None,
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &moved).unwrap();
        let line = &parsed.sections[0].lines[0];
        assert_eq!(
            line.choices
                .iter()
                .map(|choice| choice.text.id.value.as_str())
                .collect::<Vec<_>>(),
            [copy_id.as_str(), "second", "first"]
        );
        assert_eq!(line.choices[2].reason.as_ref().unwrap().id.value, "reason");
        assert_eq!(line.fallback.as_ref().unwrap().value, "dock");
        assert_eq!(moved.matches("@fallback").count(), 1);
        assert_eq!(moved.matches("// keep this comment").count(), 1);
        assert!(!moved.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn control_sections_create_edit_and_preserve_authored_identity_and_comments() {
        let original = "@dialogue 1\r\n@document story\r\n@context \"ctx\"\r\n@actions \"actions\"\r\n[start]\r\n// @id hello\r\n: Hello (end)\r\n";
        let delayed = edit(
            original,
            GraphEdit::AddControlSection {
                label: "delay".into(),
                step: ControlStep::Wait {
                    duration: "0.5".into(),
                    target: "start".into(),
                },
            },
        );
        assert!(delayed.contains("[delay]\r\n@wait 0.5 [target:start]"));
        let branched = edit(
            &delayed,
            GraphEdit::AddControlSection {
                label: "gate".into(),
                step: ControlStep::Branch {
                    condition: "not (context.ready and true)".into(),
                    yes: "start".into(),
                    no: "delay".into(),
                },
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &branched).unwrap();
        let branch = parsed.sections[2].branch.as_ref().unwrap();
        assert_eq!(
            super::super::preview::authored_text(&branched, branch.expression_span),
            Some("not (context.ready and true)")
        );
        let acted = edit(
            &branched,
            GraphEdit::AddControlSection {
                label: "buy".into(),
                step: ControlStep::Action {
                    name: "purchase".into(),
                    id: None,
                    success: "start".into(),
                    failure: "delay".into(),
                    payload: serde_json::json!({"item":"shell"}),
                },
            },
        );
        let acted = acted.replace(
            "[buy]\r\n@action",
            "[buy]\r\n// Keep this comment\r\n  @action",
        );
        let previous = parse_dialogue_source("scene.tdialogue", &acted).unwrap();
        let id = &previous.sections[3].action.as_ref().unwrap().id.value;
        let updated = edit(
            &acted,
            GraphEdit::EditControlSection {
                section: "buy".into(),
                step: ControlStep::Action {
                    name: "purchase".into(),
                    id: None,
                    success: "gate".into(),
                    failure: "start".into(),
                    payload: serde_json::json!({"item":"pearl"}),
                },
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &updated).unwrap();
        let action = parsed.sections[3].action.as_ref().unwrap();
        assert_eq!(&action.id.value, id);
        assert_eq!(action.success.value, "gate");
        assert_eq!(action.payload, serde_json::json!({"item":"pearl"}));
        assert!(updated.contains("// Keep this comment\r\n  @action"));
        assert!(!updated.replace("\r\n", "").contains('\n'));
        assert!(propose(
            Path::new("scene.tdialogue"),
            &updated,
            GraphEdit::AddControlSection {
                label: "invalid".into(),
                step: ControlStep::Wait {
                    duration: "NaN".into(),
                    target: "start".into()
                }
            },
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn cast_and_local_speaker_headers_preserve_authored_source() {
        let source = "@dialogue 1\r\n// keep this header comment\r\n[start]\r\n// @id welcome\r\n: Hello (end)";
        let imported = edit(
            source,
            GraphEdit::ImportCast {
                module: "story.characters".into(),
                alias: "Cast".into(),
            },
        );
        let named = edit(
            &imported,
            GraphEdit::AddLocalSpeaker {
                id: "Narrator".into(),
                name: "Mara \"Guide\" [night] \t{test}".into(),
            },
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &named).unwrap();
        assert_eq!(parsed.imports[0].module.value, "story.characters");
        assert_eq!(parsed.speakers[0].name, "Mara \"Guide\" [night] \t{test}");
        assert!(named
            .contains("// keep this header comment\r\n@characters Cast \"story.characters\"\r\n"));
        assert!(named.ends_with("// @id welcome\r\n: Hello (end)"));
        assert!(propose(
            Path::new("scene.tdialogue"),
            &named,
            GraphEdit::ImportCast {
                module: "other".into(),
                alias: "Cast".into()
            },
            &BTreeSet::new()
        )
        .is_err());
        assert!(propose(
            Path::new("scene.tdialogue"),
            &named,
            GraphEdit::AddLocalSpeaker {
                id: "Narrator".into(),
                name: "Other".into()
            },
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn visual_entry_declarations_preserve_headers_and_default_entry() {
        let source = "@dialogue 1\r\n// header note\r\n[start]\r\n// @id hello\r\n: Hello (end)\r\n[arrival]\r\n// @id arrive\r\n: Arrived (end)";
        let identified = edit(
            source,
            GraphEdit::SetDocumentId {
                id: "story.tower".into(),
            },
        );
        let published = edit(
            &identified,
            GraphEdit::SetEntry {
                section: "arrival".into(),
                public: true,
            },
        );
        assert!(published
            .contains("// header note\r\n@document story.tower\r\n@entry arrival\r\n[start]"));
        assert!(published.ends_with(": Arrived (end)"));
        let parsed = parse_dialogue_source("scene.tdialogue", &published).unwrap();
        assert_eq!(parsed.external_entries[0].value, "arrival");
        assert_eq!(parsed.document_id.as_ref().unwrap().value, "story.tower");
        assert_eq!(
            edit(
                &published,
                GraphEdit::SetEntry {
                    section: "arrival".into(),
                    public: false
                }
            ),
            identified
        );
        assert!(propose(
            Path::new("scene.tdialogue"),
            &published,
            GraphEdit::SetEntry {
                section: "start".into(),
                public: false
            },
            &BTreeSet::new()
        )
        .is_err());
    }

    #[test]
    fn choice_rule_edits_preserve_ids_comments_and_fallback_ownership() {
        let source = "@dialogue 1\r\n@document harbor\r\n@context \"context\"\r\n[start]\r\n// @id hello\r\n: Choose\r\n// @id first\r\n-> Go [target:dock]\r\n// Keep this comment\r\n// @id second\r\n-> Stay [target:start]\r\n[dock]\r\n// @id bye\r\n: Bye (end)\r\n";
        let operation = |visible: Option<&str>,
                         enabled: Option<&str>,
                         reason: Option<&str>,
                         fallback: Option<&str>| GraphEdit::EditChoice {
            section: "start".into(),
            id: "first".into(),
            target: "dock".into(),
            text: "Go".into(),
            visible: visible.map(str::to_owned),
            enabled: enabled.map(str::to_owned),
            reason: reason.map(str::to_owned),
            fallback: fallback.map(str::to_owned),
        };
        let created = edit(
            source,
            operation(
                Some("context.open and (locals.visits >= 2)"),
                Some("context.name == \"🦆\""),
                Some("Try later"),
                Some("dock"),
            ),
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &created).unwrap();
        let line = &parsed.sections[0].lines[0];
        let choice = &line.choices[0];
        assert_eq!(choice.text.id.value, "first");
        let reason_id = choice.reason.as_ref().unwrap().id.value.clone();
        assert_eq!(
            super::super::preview::authored_text(&created, choice.visible_expression_span.unwrap()),
            Some("context.open and (locals.visits >= 2)")
        );
        assert_eq!(
            super::super::preview::authored_text(&created, choice.enabled_expression_span.unwrap()),
            Some("context.name == \"🦆\"")
        );
        assert_eq!(line.fallback.as_ref().unwrap().value, "dock");
        assert!(created.contains("// Keep this comment\r\n// @id second"));
        let revised = edit(
            &created,
            operation(
                None,
                Some("context.open"),
                Some("Please return"),
                Some("start"),
            ),
        );
        let parsed = parse_dialogue_source("scene.tdialogue", &revised).unwrap();
        let line = &parsed.sections[0].lines[0];
        assert_eq!(line.choices[0].reason.as_ref().unwrap().id.value, reason_id);
        assert_eq!(
            line.choices[0].reason.as_ref().unwrap().value,
            "Please return"
        );
        assert!(line.choices[0].visible.is_none());
        assert_eq!(line.fallback.as_ref().unwrap().value, "start");
        assert!(propose(
            Path::new("scene.tdialogue"),
            &revised,
            operation(None, Some("context.open"), None, None),
            &BTreeSet::new()
        )
        .is_err());
        let cleared = edit(&revised, operation(None, None, None, None));
        assert_eq!(cleared, source);
    }

    #[test]
    fn connected_choice_creates_a_valid_section_in_one_proposal_at_eof() {
        let source = "@dialogue 1\n@document harbor\n[start]\n// @id hello\n: Welcome (end)";
        let proposal = propose(
            Path::new("scene.tdialogue"),
            source,
            GraphEdit::AddConnectedChoice {
                section: "start".into(),
                label: "dock".into(),
                text: "Go to the dock".into(),
                section_text: "You arrived.".into(),
            },
            &BTreeSet::from(["harbor.dock.line".into()]),
        )
        .unwrap();
        let parsed = parse_dialogue_source("scene.tdialogue", &proposal.text).unwrap();
        assert_eq!(parsed.sections.len(), 2);
        assert!(!parsed.sections[0].lines[0].end);
        assert_eq!(parsed.sections[0].lines[0].choices[0].target.value, "dock");
        assert_eq!(
            parsed.sections[1].lines[0].text.id.value,
            "harbor.dock.line.2"
        );
        assert!(parsed.sections[1].lines[0].end);
        assert_eq!(
            proposal.edits.len(),
            2,
            "terminal marker and combined EOF insertion"
        );
    }
}
