//! Owned, source-static Audio Workbench facts from the checked Luau Frontend.
//! This is only model conversion; no legacy parser, checker or Lua execution.

use super::luau_spike::{AuthoredLines, LuauSpan};
use crate::audio::{
    AudioGraph, AudioGraphItem, AudioGraphProperty, AudioGraphSource, AudioGraphSystem,
};
use crate::{SourcePosition, SourceSpan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_SYSTEMS: usize = 4096;
const MAX_ITEMS: usize = 16_384;
const MAX_PROPERTIES: usize = 65_536;
const MAX_TEXT: usize = 8192;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LuauAudioPropertyKind {
    String,
    Number,
    Boolean,
    AuthoredExpression,
    Dynamic,
}

impl LuauAudioPropertyKind {
    fn label(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::AuthoredExpression => "authoredExpression",
            Self::Dynamic => "dynamic",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LuauAudioSourceKind {
    Asset,
    Computed,
    Unknown,
}
impl LuauAudioSourceKind {
    fn label(self) -> &'static str {
        match self {
            Self::Asset => "asset",
            Self::Computed => "computed",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauAudioPropertyFact {
    pub name: String,
    pub kind: LuauAudioPropertyKind,
    pub value: Option<String>,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauAudioSourceFact {
    pub kind: LuauAudioSourceKind,
    pub asset_path: Option<String>,
    pub loader: Option<String>,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauAudioItemFact {
    pub name: String,
    pub span: LuauSpan,
    pub value_span: Option<LuauSpan>,
    pub properties: Vec<LuauAudioPropertyFact>,
    pub source: Option<LuauAudioSourceFact>,
    pub layers: Vec<LuauAudioItemFact>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauAudioSystemFact {
    pub ordinal: usize,
    pub span: LuauSpan,
    /// The literal can be owned by an earlier single-use lexical local.
    /// It is a distinct source range from the constructor call.
    pub configuration_span: LuauSpan,
    pub bus_items: Vec<LuauAudioItemFact>,
    pub cue_items: Vec<LuauAudioItemFact>,
    pub effect_items: Vec<LuauAudioItemFact>,
    pub scene_items: Vec<LuauAudioItemFact>,
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

fn encloses(outer: SourceSpan, inner: SourceSpan) -> bool {
    position_key(outer.start) <= position_key(inner.start)
        && position_key(inner.end) <= position_key(outer.end)
}

fn valid_text(text: &str) -> bool {
    text.len() <= MAX_TEXT
}

fn identity_part(name: &str) -> String {
    // Keep legacy stable IDs for ordinary names and avoid collisions for
    // authored names containing the section/path separator.
    name.replace('%', "%25").replace(':', "%3A")
}

struct Bounds {
    remaining_items: usize,
    remaining_properties: usize,
}

struct Source<'a> {
    lines: AuthoredLines<'a>,
    starts: Vec<usize>,
    text: &'a str,
}
impl<'a> Source<'a> {
    fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        Self {
            lines: AuthoredLines::new(text),
            starts,
            text,
        }
    }

    fn span(&self, span: LuauSpan) -> Result<SourceSpan, String> {
        let source = self
            .lines
            .span(span)
            .ok_or("Invalid authored audio graph span")?;
        if position_key(source.start) >= position_key(source.end) {
            return Err("Empty or reversed authored audio graph span".into());
        }
        Ok(source)
    }

    fn excerpt(&self, span: LuauSpan) -> Result<&'a str, String> {
        self.span(span)?;
        let begin = self.starts[span.start.0 as usize] + span.start.1 as usize;
        let end = self.starts[span.end.0 as usize] + span.end.1 as usize;
        self.text
            .get(begin..end)
            .ok_or_else(|| "Invalid authored audio graph text".into())
    }

    fn item(
        &self,
        fact: &LuauAudioItemFact,
        prefix: &str,
        containing: SourceSpan,
        allow_layers: bool,
        bounds: &mut Bounds,
    ) -> Result<AudioGraphItem, String> {
        if bounds.remaining_items == 0 || !valid_text(&fact.name) {
            return Err("Audio graph item bound/value exceeded".into());
        }
        bounds.remaining_items -= 1;
        let span = self.span(fact.span)?;
        if !encloses(containing, span) {
            return Err("Audio graph key is outside its authored configuration".into());
        }
        let value_span = fact.value_span.map(|span| self.span(span)).transpose()?;
        if value_span.is_some_and(|value| {
            !encloses(containing, value) || position_key(value.start) < position_key(span.end)
        }) || value_span.is_none()
            && (!fact.properties.is_empty() || fact.source.is_some() || !fact.layers.is_empty())
            || !allow_layers && !fact.layers.is_empty()
        {
            return Err("Invalid authored audio graph entry ownership".into());
        }
        let mut properties = BTreeMap::new();
        for property in &fact.properties {
            if bounds.remaining_properties == 0
                || !valid_text(&property.name)
                || property
                    .value
                    .as_deref()
                    .is_some_and(|value| !valid_text(value))
            {
                return Err("Audio graph property bound exceeded".into());
            }
            bounds.remaining_properties -= 1;
            let property_span = self.span(property.span)?;
            if !value_span.is_some_and(|value| encloses(value, property_span)) {
                return Err("Audio graph property is outside its authored option".into());
            }
            let valid = match property.kind {
                LuauAudioPropertyKind::Dynamic => property.value.is_none(),
                LuauAudioPropertyKind::String => property.value.is_some(),
                LuauAudioPropertyKind::Boolean => {
                    matches!(property.value.as_deref(), Some("true" | "false"))
                }
                LuauAudioPropertyKind::Number | LuauAudioPropertyKind::AuthoredExpression => {
                    property.value.as_deref() == Some(self.excerpt(property.span)?)
                }
            };
            if !valid
                || properties
                    .insert(
                        property.name.clone(),
                        AudioGraphProperty {
                            kind: property.kind.label(),
                            value: property.value.clone(),
                        },
                    )
                    .is_some()
            {
                return Err("Invalid or duplicate authored audio graph property".into());
            }
        }

        let source = fact
            .source
            .as_ref()
            .map(|source| -> Result<AudioGraphSource, String> {
                let span = self.span(source.span)?;
                if !value_span.is_some_and(|value| encloses(value, span))
                    || source
                        .asset_path
                        .as_deref()
                        .is_some_and(|path| !valid_text(path))
                    || source.loader.as_deref().is_some_and(|loader| {
                        !matches!(loader, "sound" | "music" | "love.audio.newSource")
                    })
                {
                    return Err("Invalid authored audio source fact".into());
                }
                let valid = match source.kind {
                    LuauAudioSourceKind::Asset => {
                        source.asset_path.is_some() && source.loader.is_some()
                    }
                    LuauAudioSourceKind::Computed => source.asset_path.is_none(),
                    LuauAudioSourceKind::Unknown => {
                        source.asset_path.is_none() && source.loader.is_none()
                    }
                };
                if !valid {
                    return Err("Invalid audio source identity".into());
                }
                Ok(AudioGraphSource {
                    kind: source.kind.label(),
                    asset_path: source.asset_path.clone(),
                    loader: source.loader.clone(),
                    span,
                })
            })
            .transpose()?;
        let id = format!("{prefix}:{}", identity_part(&fact.name));
        let layers = if fact.layers.is_empty() {
            Vec::new()
        } else {
            self.items(
                &fact.layers,
                &format!("{id}:layers"),
                value_span.expect("validated value span"),
                false,
                bounds,
            )?
        };
        Ok(AudioGraphItem {
            id,
            name: fact.name.clone(),
            span,
            properties,
            source,
            layers,
        })
    }

    fn items(
        &self,
        facts: &[LuauAudioItemFact],
        prefix: &str,
        containing: SourceSpan,
        allow_layers: bool,
        bounds: &mut Bounds,
    ) -> Result<Vec<AudioGraphItem>, String> {
        let mut seen = BTreeSet::new();
        facts
            .iter()
            .map(|fact| {
                if !seen.insert(&fact.name) {
                    return Err("Duplicate authored audio graph name".into());
                }
                self.item(fact, prefix, containing, allow_layers, bounds)
            })
            .collect()
    }
}

/// Convert only the exact admitted authored sources to the existing shared
/// Workbench model. Foreign modules, stale/impossible ranges, duplicate IDs
/// or unqualified bounds are rejected, never rendered as invented facts.
pub fn build_luau_audio_graph<'a>(
    facts: &BTreeMap<PathBuf, Vec<LuauAudioSystemFact>>,
    mut source: impl FnMut(&Path) -> Option<&'a str>,
) -> Result<AudioGraph, String> {
    let mut graph = AudioGraph::default();
    let mut bounds = Bounds {
        remaining_items: MAX_ITEMS,
        remaining_properties: MAX_PROPERTIES,
    };
    for (path, systems) in facts {
        let text = source(path).ok_or_else(|| {
            format!(
                "Audio graph has no admitted authored source: {}",
                path.display()
            )
        })?;
        let source = Source::new(text);
        if systems.len().saturating_add(graph.systems.len()) > MAX_SYSTEMS {
            return Err("Audio graph system bound exceeded".into());
        }
        for (ordinal, system) in systems.iter().enumerate() {
            if system.ordinal != ordinal {
                return Err("Invalid/duplicate audio graph declaration ordinal".into());
            }
            let span = source.span(system.span)?;
            let configuration = source.span(system.configuration_span)?;
            let id = format!("{}:audio:{ordinal}", path.display());
            let bus_items = source.items(
                &system.bus_items,
                &format!("{id}:buses"),
                configuration,
                false,
                &mut bounds,
            )?;
            let cue_items = source.items(
                &system.cue_items,
                &format!("{id}:cues"),
                configuration,
                false,
                &mut bounds,
            )?;
            let effect_items = source.items(
                &system.effect_items,
                &format!("{id}:effects"),
                configuration,
                false,
                &mut bounds,
            )?;
            let scene_items = source.items(
                &system.scene_items,
                &format!("{id}:music"),
                configuration,
                true,
                &mut bounds,
            )?;
            let names =
                |items: &[AudioGraphItem]| items.iter().map(|item| item.name.clone()).collect();
            let layers = scene_items
                .iter()
                .flat_map(|item| item.layers.iter().map(|layer| layer.name.clone()))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            graph.systems.push(AudioGraphSystem {
                id,
                path: path.clone(),
                span,
                buses: names(&bus_items),
                cues: names(&cue_items),
                effects: names(&effect_items),
                music_states: names(&scene_items),
                layers,
                bus_items,
                cue_items,
                effect_items,
                scene_items,
            });
        }
    }
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::super::luau_spike::LuauBytePosition;
    use super::*;

    fn span(source: &str, needle: &str) -> LuauSpan {
        let start = source.find(needle).unwrap();
        let position = |at: usize| {
            let prefix = &source[..at];
            LuauBytePosition(
                prefix.bytes().filter(|byte| *byte == b'\n').count() as u32,
                prefix.rsplit('\n').next().unwrap().len() as u32,
            )
        };
        LuauSpan {
            start: position(start),
            end: position(start + needle.len()),
        }
    }

    fn fact(source: &str) -> LuauAudioSystemFact {
        let options =
            "{ source = sound(\"assets/jump.wav\"), volume = gain, fadeIn = { duration = 0.25 } }";
        let configuration = format!("{{\r\n  cues = {{ [\"UI:🎵\"] = {options} }},\r\n}}");
        LuauAudioSystemFact {
            ordinal: 0,
            span: span(source, "audioSystem(settings)"),
            configuration_span: span(source, &configuration),
            bus_items: Vec::new(),
            cue_items: vec![LuauAudioItemFact {
                name: "UI:🎵".into(),
                span: span(source, "\"UI:🎵\""),
                value_span: Some(span(source, options)),
                properties: vec![
                    LuauAudioPropertyFact {
                        name: "volume".into(),
                        kind: LuauAudioPropertyKind::Dynamic,
                        value: None,
                        span: span(source, "gain"),
                    },
                    LuauAudioPropertyFact {
                        name: "fadeIn".into(),
                        kind: LuauAudioPropertyKind::AuthoredExpression,
                        value: Some("{ duration = 0.25 }".into()),
                        span: span(source, "{ duration = 0.25 }"),
                    },
                ],
                source: Some(LuauAudioSourceFact {
                    kind: LuauAudioSourceKind::Asset,
                    asset_path: Some("assets/jump.wav".into()),
                    loader: Some("sound".into()),
                    span: span(source, "sound(\"assets/jump.wav\")"),
                }),
                layers: Vec::new(),
            }],
            effect_items: Vec::new(),
            scene_items: Vec::new(),
        }
    }

    #[test]
    fn audio_graph_keeps_earlier_owned_config_unicode_and_stable_ids() {
        let text = "local settings = {\r\n  cues = { [\"UI:🎵\"] = { source = sound(\"assets/jump.wav\"), volume = gain, fadeIn = { duration = 0.25 } } },\r\n}\r\nlocal audio = audioSystem(settings)\r\n";
        let module = PathBuf::from("src/main.tua");
        let facts = BTreeMap::from([(module.clone(), vec![fact(text)])]);
        let graph =
            build_luau_audio_graph(&facts, |path| (path == module).then_some(text)).unwrap();
        let system = &graph.systems[0];
        assert_eq!(system.cues, ["UI:🎵"]);
        assert_eq!(system.span.start.line, 4);
        let cue = &system.cue_items[0];
        assert_eq!(cue.span.start.line, 2);
        assert_eq!(
            cue.span.end.column - cue.span.start.column,
            "\"UI:🎵\"".chars().count()
        );
        assert_eq!(cue.properties["volume"].kind, "dynamic");
        assert_eq!(cue.properties["volume"].value, None);
        assert_eq!(
            cue.properties["fadeIn"].value.as_deref(),
            Some("{ duration = 0.25 }")
        );
        assert_eq!(
            cue.source.as_ref().unwrap().asset_path.as_deref(),
            Some("assets/jump.wav")
        );
        assert!(cue.id.ends_with(":cues:UI%3A🎵"));
        let overlay = format!("-- unrelated authored edit\r\n{text}");
        let newer = BTreeMap::from([(module.clone(), vec![fact(&overlay)])]);
        let edited =
            build_luau_audio_graph(&newer, |path| (path == module).then_some(overlay.as_str()))
                .unwrap();
        assert_eq!(edited.systems[0].id, system.id);
        assert_eq!(edited.systems[0].cue_items[0].id, cue.id);
        assert_eq!(
            edited.systems[0].cue_items[0].span.start.line,
            cue.span.start.line + 1
        );
    }

    #[test]
    fn audio_graph_rejects_foreign_or_unowned_or_fabricated_facts() {
        let text = "local settings = {\r\n  cues = { [\"UI:🎵\"] = { source = sound(\"assets/jump.wav\"), volume = gain, fadeIn = { duration = 0.25 } } },\r\n}\r\nlocal audio = audioSystem(settings)\r\n";
        let module = PathBuf::from("src/main.tua");
        let initial = BTreeMap::from([(module.clone(), vec![fact(text)])]);
        assert!(build_luau_audio_graph(&initial, |_| None).is_err());

        let mut foreign = initial.clone();
        foreign.get_mut(&module).unwrap()[0].cue_items[0].span =
            span(text, "audioSystem(settings)");
        assert!(build_luau_audio_graph(&foreign, |_| Some(text)).is_err());

        let mut fabricated = initial.clone();
        fabricated.get_mut(&module).unwrap()[0].cue_items[0].properties[1].value =
            Some("{ duration = 99 }".into());
        assert!(build_luau_audio_graph(&fabricated, |_| Some(text)).is_err());

        let mut duplicate = initial;
        let system = &mut duplicate.get_mut(&module).unwrap()[0];
        system.cue_items.push(system.cue_items[0].clone());
        assert!(build_luau_audio_graph(&duplicate, |_| Some(text)).is_err());
    }
}
