//! Lower validated dialogue sections to ordinary Lua data, never executable text.
use super::{lua_string_literal, LoweringKind, LuaEmission, LuaLineProvenance};
use crate::dialogue_asset::{parse_dialogue_source, DialogueLine, DialogueSection, DialogueSource};
use crate::{Diagnostic, SourceSpan};
use std::collections::BTreeMap;
use std::path::Path;

/// Compile the supported `.tdialogue` subset to a module accepted by tuadialogue.
/// No filesystem access or project execution during compilation. Character imports
/// become ordinary runtime requires; project analysis checks their typed exports.
/// The returned source map uses the same one-based positions as the parser.
pub fn emit_dialogue_source(
    path: impl AsRef<Path>,
    source: &str,
) -> Result<LuaEmission, Vec<Diagnostic>> {
    let _profile = crate::profile::span("dialogue.emit");
    let path = path.as_ref();
    let document = parse_dialogue_source(path, source)?;
    if let Some(route) =
        crate::dialogue_asset::preview::DialoguePreview::new(std::sync::Arc::new(document.clone()))
            .routes
            .into_iter()
            .find(|route| route.target.value.contains('#'))
    {
        return Err(vec![Diagnostic::error(
            path,
            route.target.span.start.line,
            route.target.span.start.column,
            "Cross-file dialogue requires project compilation",
        )
        .with_code(crate::DiagnosticCode::DOMAIN_DIALOGUE)]);
    }
    Ok(emit_dialogue_document(&document, str::to_owned))
}

/// Render an already validated dialogue document. The shared project
/// resolver may provide qualified canonical module keys for its authored
/// imports, without parsing the asset again or changing the data model.
pub(crate) fn emit_dialogue_document(
    document: &DialogueSource,
    module_key: impl Fn(&str) -> String,
) -> LuaEmission {
    emit_dialogue_document_with_reader(document, module_key, |receiver, field| {
        format!("{receiver}.{field}")
    })
}

/// The analysis-only projection can use a structurally checked optional
/// character view. Runtime data rendering always uses ordinary Lua reads.
pub(crate) fn emit_dialogue_document_with_reader(
    document: &DialogueSource,
    module_key: impl Fn(&str) -> String,
    character_field: impl Fn(&str, &str) -> String,
) -> LuaEmission {
    render_document(
        document,
        module_key,
        character_field,
        &BTreeMap::new(),
        None,
    )
}

#[cfg(test)]
pub(crate) fn emit_linked_dialogue_document(
    document: &DialogueSource,
    module_key: impl Fn(&str) -> String,
    links: &BTreeMap<String, String>,
) -> LuaEmission {
    emit_dialogue_with_typography(document, module_key, links, None)
}

pub(crate) fn emit_dialogue_with_typography(
    document: &DialogueSource,
    module_key: impl Fn(&str) -> String,
    links: &BTreeMap<String, String>,
    typography: Option<(&crate::config::DialogueAuthoringConfig, &str)>,
) -> LuaEmission {
    render_document(
        document,
        module_key,
        |receiver, field| format!("{receiver}.{field}"),
        links,
        typography,
    )
}

fn render_document(
    document: &DialogueSource,
    module_key: impl Fn(&str) -> String,
    character_field: impl Fn(&str, &str) -> String,
    links: &BTreeMap<String, String>,
    typography: Option<(&crate::config::DialogueAuthoringConfig, &str)>,
) -> LuaEmission {
    let font_for = |speaker| {
        typography.and_then(|(config, key)| {
            crate::dialogue_asset::typography::font_for(config, document, key, speaker, None)
        })
    };
    let default_font = font_for(None);
    let style_fonts = typography
        .map(|(config, _)| &config.style_fonts)
        .filter(|styles| document.rich_text && !styles.is_empty());
    let has_fonts = default_font.is_some()
        || style_fonts.is_some()
        || document
            .sections
            .iter()
            .flat_map(|section| &section.lines)
            .any(|line| font_for(line.speaker.as_ref()).is_some());
    let entry = &document.sections[0].label;
    let speakers: BTreeMap<_, _> = document
        .speakers
        .iter()
        .map(|speaker| (speaker.id.value.as_str(), speaker.name.as_str()))
        .collect();
    let mut output = Writer(LuaEmission {
        code: String::new(),
        provenance: Vec::new(),
    });
    for (index, import) in document.imports.iter().enumerate() {
        output.line(
            &format!(
                "local __tua_characters_{} = require({})",
                index + 1,
                lua_string_literal(&module_key(&import.module.value))
            ),
            import.module.span,
        );
    }
    if let Some(context) = &document.context {
        output.line(
            &format!(
                "local __tua_context = require({})",
                lua_string_literal(&module_key(&context.module.value))
            ),
            context.module.span,
        );
    }
    if let Some(events) = &document.events {
        output.line(
            &format!(
                "local __tua_events = require({})",
                lua_string_literal(&module_key(&events.module.value))
            ),
            events.module.span,
        );
    }
    if let Some(actions) = &document.actions {
        output.line(
            &format!(
                "local __tua_actions = require({})",
                lua_string_literal(&module_key(&actions.module.value))
            ),
            actions.module.span,
        );
    }
    output.line("return {", entry.span);
    output.line(
        if has_fonts {
            "  schemaVersion = 12,"
        } else if !links.is_empty() {
            "  schemaVersion = 11,"
        } else if document
            .sections
            .iter()
            .flat_map(|s| &s.lines)
            .any(|line| line.voice.is_some() || line.speech.is_some())
        {
            "  schemaVersion = 10,"
        } else if document
            .sections
            .iter()
            .any(|section| section.wait.is_some())
        {
            "  schemaVersion = 9,"
        } else if document.rich_text {
            "  schemaVersion = 8,"
        } else if document
            .sections
            .iter()
            .flat_map(|s| &s.lines)
            .any(|line| line.expression.is_some())
        {
            "  schemaVersion = 7,"
        } else if document.actions.is_some() {
            "  schemaVersion = 6,"
        } else if document.events.is_some() {
            "  schemaVersion = 5,"
        } else if document.sections.iter().any(|section| {
            section
                .lines
                .iter()
                .any(|line| line.events.iter().any(|event| event.id.is_some()))
        }) {
            "  schemaVersion = 4,"
        } else if document.sections.iter().any(|section| {
            section.branch.is_some()
                || section.lines.iter().any(|line| {
                    line.fallback.is_some()
                        || line.choices.iter().any(|choice| {
                            choice.visible.is_some()
                                || choice.enabled.is_some()
                                || choice.reason.is_some()
                        })
                })
        }) {
            "  schemaVersion = 3,"
        } else if document.context.is_some() {
            "  schemaVersion = 2,"
        } else {
            "  schemaVersion = 1,"
        },
        entry.span,
    );
    if let Some(context) = &document.context {
        output.line("  context = __tua_context,", context.module.span);
        output.line("  bindings = {", context.module.span);
        for binding in &document.bindings {
            output.line("    {", binding.name.span);
            output.field("      name", &binding.name.value, binding.name.span);
            output.field("      path", &binding.path.value, binding.path.span);
            if let Some(value) = &binding.fallback {
                let value = match value {
                    crate::dialogue_asset::DialogueLiteral::String(value) => {
                        lua_string_literal(value)
                    }
                    crate::dialogue_asset::DialogueLiteral::Number(value) => value.clone(),
                    crate::dialogue_asset::DialogueLiteral::Boolean(value) => value.to_string(),
                };
                output.line(&format!("      fallback = {value},"), binding.path.span);
            }
            output.line("    },", binding.path.span);
        }
        output.line("  },", context.module.span);
    }
    if let Some(events) = &document.events {
        output.line("  events = __tua_events,", events.module.span);
    }
    if let Some(actions) = &document.actions {
        output.line("  actions = __tua_actions,", actions.module.span);
    }
    if let Some(id) = &document.document_id {
        output.field("  documentId", &id.value, id.span);
    }
    if !links.is_empty() {
        output.line("  links = {", entry.span);
        for (id, key) in links {
            output.line(
                &format!(
                    "    [{}] = {},",
                    lua_string_literal(id),
                    lua_string_literal(key)
                ),
                entry.span,
            );
        }
        output.line("  },", entry.span);
    }
    if let Some(font) = default_font {
        output.field("  font", font, entry.span);
    }
    if let Some(styles) = style_fonts {
        output.line("  styleFonts = {", entry.span);
        for (style, font) in styles {
            output.line(
                &format!(
                    "    [{}] = {},",
                    lua_string_literal(style),
                    lua_string_literal(font)
                ),
                entry.span,
            );
        }
        output.line("  },", entry.span);
    }
    output.field("  entry", &entry.value, entry.span);
    output.line("  nodes = {", entry.span);
    for section in &document.sections {
        if let Some(wait) = &section.wait {
            output.line(
                &format!("    [{}] = {{", lua_string_literal(&section.label.value)),
                section.label.span,
            );
            output.field("      kind", "wait", wait.span);
            output.line(&format!("      duration = {},", wait.duration), wait.span);
            output.field("      next", &wait.target.value, wait.target.span);
            output.line(
                &format!(
                    "      source = {{ line = {}, column = {} }},",
                    wait.span.start.line, wait.span.start.column
                ),
                wait.span,
            );
            output.line("    },", wait.span);
        }
        if let Some(action) = &section.action {
            output.line(
                &format!("    [{}] = {{", lua_string_literal(&section.label.value)),
                section.label.span,
            );
            output.field("      kind", "action", action.span);
            output.field("      name", &action.name.value, action.name.span);
            output.field("      id", &action.id.value, action.id.span);
            output.field("      success", &action.success.value, action.success.span);
            output.field("      failure", &action.failure.value, action.failure.span);
            output.line(
                &format!("      payload = {},", json_payload(&action.payload)),
                action.span,
            );
            output.line(
                &format!(
                    "      source = {{ line = {}, column = {} }},",
                    action.span.start.line, action.span.start.column
                ),
                action.span,
            );
            output.line("    },", action.span);
        }
        if let Some(branch) = &section.branch {
            output.line(
                &format!("    [{}] = {{", lua_string_literal(&section.label.value)),
                section.label.span,
            );
            output.field("      kind", "branch", section.label.span);
            output.condition("      condition", &branch.condition);
            output.field("      yes", &branch.yes.value, branch.yes.span);
            output.field("      no", &branch.no.value, branch.no.span);
            output.line("    },", section.label.span);
        }
        for (index, line) in section.lines.iter().enumerate() {
            let origin = line.text.span;
            let id = node_id(section, index);
            let next = if !line.choices.is_empty() {
                choice_id(line)
            } else if line.end {
                "@end".into()
            } else {
                node_id(section, index + 1)
            };
            output.line(&format!("    [{}] = {{", lua_string_literal(&id)), origin);
            output.field("      kind", "line", origin);
            output.field("      text", &line.text.value, origin);
            let explicit_font = typography.and_then(|(config, key)| {
                crate::dialogue_asset::typography::character_font(
                    config,
                    document,
                    key,
                    line.speaker.as_ref(),
                )
            });
            if let Some(font) = explicit_font {
                output.field("      font", font, origin);
            }
            if let Some(rich) = &line.text.rich {
                output.field("      richText", &rich.source, origin);
            }
            output.field("      textId", &line.text.id.value, line.text.id.span);
            if let Some(voice) = &line.voice {
                output.line(&format!("      voice = {},", json_payload(voice)), origin);
            }
            if let Some(speech) = &line.speech {
                use crate::dialogue_asset::DialogueSpeech;
                let value = match speech {
                    DialogueSpeech::Off => lua_string_literal("off"),
                    DialogueSpeech::Profile(value) => json_payload(value),
                    DialogueSpeech::Character => {
                        let speaker = line.speaker.as_ref().expect("validated speaker");
                        let (alias, member) =
                            speaker.value.split_once('.').expect("imported speaker");
                        let index = document
                            .imports
                            .iter()
                            .position(|i| i.alias.value == alias)
                            .expect("validated import");
                        format!(
                            "assert(__tua_characters_{}[{}].speech, \"character speech profile required\")",
                            index + 1,
                            lua_string_literal(member)
                        )
                    }
                };
                output.line(&format!("      speech = {value},"), origin);
            }

            if let Some(speaker) = &line.speaker {
                if let Some(name) = speakers.get(speaker.value.as_str()) {
                    output.field("      speaker", name, speaker.span);
                } else if let Some((alias, member)) = speaker.value.split_once('.') {
                    let index = document
                        .imports
                        .iter()
                        .position(|import| import.alias.value == alias)
                        .expect("validated character alias");
                    let receiver = format!(
                        "__tua_characters_{}[{}]",
                        index + 1,
                        lua_string_literal(member)
                    );
                    if explicit_font.is_none() {
                        output.line(
                            &format!("      font = {},", character_field(&receiver, "font")),
                            speaker.span,
                        );
                    }
                    for (output_field, source_field) in [
                        ("speaker", "name"),
                        ("speakerKey", "nameKey"),
                        ("portrait", "portrait"),
                    ] {
                        output.line(
                            &format!(
                                "      {output_field} = {},",
                                character_field(&receiver, source_field)
                            ),
                            speaker.span,
                        );
                    }
                }
            }
            if let Some(expression) = &line.expression {
                let speaker = line.speaker.as_ref().expect("expression speaker");
                let (alias, member) = speaker.value.split_once('.').expect("imported speaker");
                let index = document
                    .imports
                    .iter()
                    .position(|import| import.alias.value == alias)
                    .expect("character import");
                output.field("      expression", &expression.value, expression.span);
                output.line(
                    &format!(
                        "      expressions = __tua_characters_{}[{}].expressions,",
                        index + 1,
                        lua_string_literal(member)
                    ),
                    expression.span,
                );
            }
            if let Some(timing) = &line.timing {
                output.line(
                    &format!("      hold = {}, fade = {},", timing.hold, timing.fade),
                    timing.span,
                );
            }
            if !line.events.is_empty() {
                output.line("      events = {", origin);
                for event in &line.events {
                    let typed = event
                        .data
                        .as_ref()
                        .map(|_| format!("kind = {}, ", lua_string_literal(&event.name)))
                        .unwrap_or_default();
                    let payload = event
                        .data
                        .as_ref()
                        .map(json_payload)
                        .unwrap_or_else(|| lua_string_literal(&event.payload));
                    let identity = event
                        .id
                        .as_ref()
                        .map(|id| {
                            format!(
                                "id = {}, source = {{ line = {}, column = {} }}, ",
                                lua_string_literal(&id.value),
                                event.span.start.line,
                                event.span.start.column
                            )
                        })
                        .unwrap_or_default();
                    output.line(
                        &format!(
                            "        {{ {typed}{identity}anchor = {}, delay = {}, name = {}, payload = {} }},",
                            lua_string_literal(&event.anchor),
                            event.delay,
                            lua_string_literal(&event.name),
                            payload
                        ),
                        event.span,
                    );
                }
                output.line("      },", origin);
            }
            output.field("      next", &next, origin);
            output.line("    },", origin);
            if !line.choices.is_empty() {
                output.line(
                    &format!("    [{}] = {{", lua_string_literal(&choice_id(line))),
                    origin,
                );
                output.field("      kind", "choice", origin);
                if let Some(fallback) = &line.fallback {
                    output.field("      fallback", &fallback.value, fallback.span);
                }
                output.line("      options = {", origin);
                for choice in &line.choices {
                    let at = choice.text.span;
                    output.line("        {", at);
                    output.field("          id", &choice.text.id.value, choice.text.id.span);
                    output.field("          text", &choice.text.value, at);
                    if let Some(rich) = &choice.text.rich {
                        output.field("          richText", &rich.source, at);
                    }
                    output.field("          target", &choice.target.value, choice.target.span);
                    if let Some(condition) = &choice.visible {
                        output.condition("          visible", condition);
                    }
                    if let Some(condition) = &choice.enabled {
                        output.condition("          enabled", condition);
                    }
                    if let Some(reason) = &choice.reason {
                        output.field("          reason", &reason.value, reason.span);
                        if let Some(rich) = &reason.rich {
                            output.field("          richReason", &rich.source, reason.span);
                        }
                        output.field("          reasonId", &reason.id.value, reason.id.span);
                    }
                    output.line("        },", at);
                }
                output.line("      },", origin);
                output.line("    },", origin);
            }
        }
    }
    output.line("    [\"@end\"] = { kind = \"end\" },", entry.span);
    output.line("  },", entry.span);
    output.line("}", entry.span);
    output.0
}

// Authored labels cannot contain '@'; generated IDs cannot collide with them.
pub(crate) fn node_id(section: &DialogueSection, index: usize) -> String {
    if index == 0 {
        section.label.value.clone()
    } else {
        format!("@line:{}", section.lines[index].text.id.value)
    }
}

pub(crate) fn choice_id(line: &DialogueLine) -> String {
    format!("@choice:{}", line.text.id.value)
}

struct Writer(LuaEmission);
impl Writer {
    fn line(&mut self, value: &str, origin: SourceSpan) {
        self.0.code.push_str(value);
        self.0.code.push('\n');
        self.0.provenance.push(LuaLineProvenance {
            generated_line: self.0.provenance.len() + 1,
            source_span: origin,
            lowering: LoweringKind::Dialogue,
        });
    }

    fn condition(&mut self, key: &str, condition: &crate::dialogue_asset::Condition) {
        self.line(&format!("{key} = {{"), condition.span);
        self.instructions(condition);
        self.line("      },", condition.span);
    }
    fn instructions(&mut self, condition: &crate::dialogue_asset::Condition) {
        use crate::dialogue_asset::{ConditionKind as K, DialogueLiteral as L};
        let instruction = match &condition.kind {
            K::Nil => "op = \"nil\"".to_owned(),
            K::Value(value) => format!(
                "op = \"value\", value = {}",
                match value {
                    L::String(v) => lua_string_literal(v),
                    L::Number(v) => v.clone(),
                    L::Boolean(v) => v.to_string(),
                }
            ),
            K::Path(value) => format!("op = \"path\", path = {}", lua_string_literal(value)),
            K::Not(_) => "op = \"not\"".to_owned(),
            K::Binary(op, _, _) => format!("op = {}", lua_string_literal(op)),
        };
        self.line(&format!("        {{ {instruction} }},"), condition.span);
        match &condition.kind {
            K::Not(a) => self.instructions(a),
            K::Binary(_, a, b) => {
                self.instructions(a);
                self.instructions(b);
            }
            _ => {}
        }
    }

    fn field(&mut self, key: &str, value: &str, origin: SourceSpan) {
        self.line(&format!("{key} = {},", lua_string_literal(value)), origin);
    }
}

fn json_payload(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => lua_string_literal(value),
        serde_json::Value::Bool(value) => value.to_string(),
        serde_json::Value::Number(value) => value.to_string(),
        serde_json::Value::Array(values) => format!(
            "{{ {} }}",
            values
                .iter()
                .map(json_payload)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        serde_json::Value::Object(values) => format!(
            "{{ {} }}",
            values
                .iter()
                .map(|(key, value)| format!(
                    "[{}] = {}",
                    lua_string_literal(key),
                    json_payload(value)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        serde_json::Value::Null => unreachable!("validated event payload excludes null"),
    }
}
