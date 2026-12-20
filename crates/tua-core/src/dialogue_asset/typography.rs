//! Resolve project typography from authored identities without loading fonts.
use super::{DialogueName, DialogueSource};
use crate::config::DialogueAuthoringConfig;
use std::path::{Component, Path};

pub fn valid_font(value: &str) -> bool {
    let path = Path::new(value);
    value.len() <= 512
        && !value.contains(['\\', ':'])
        && !value.chars().any(char::is_control)
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf"))
}

pub fn document_key(document: &DialogueSource, path: &Path, root: &Path) -> String {
    document
        .document_id
        .as_ref()
        .map(|id| id.value.clone())
        .unwrap_or_else(|| {
            path.strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/")
        })
}

/// Imported characters use the authored module name, independent of alias.
/// Local speakers are keyed by the document that declares them.
pub fn character_key(document: &DialogueSource, document_key: &str, speaker: &str) -> String {
    if let Some((alias, member)) = speaker.split_once('.') {
        if let Some(import) = document
            .imports
            .iter()
            .find(|import| import.alias.value == alias)
        {
            if !document
                .speakers
                .iter()
                .any(|local| local.id.value == speaker)
            {
                return format!("module:{}#{member}", import.module.value);
            }
        }
    }
    format!("document:{document_key}#{speaker}")
}

pub fn character_font<'a>(
    config: &'a DialogueAuthoringConfig,
    document: &DialogueSource,
    key: &str,
    speaker: Option<&DialogueName>,
) -> Option<&'a str> {
    speaker
        .filter(|_| !config.character_fonts.is_empty())
        .and_then(|speaker| {
            config
                .character_fonts
                .get(&character_key(document, key, &speaker.value))
        })
        .map(String::as_str)
}

pub fn font_for<'a>(
    config: &'a DialogueAuthoringConfig,
    document: &DialogueSource,
    key: &str,
    speaker: Option<&DialogueName>,
    authored_font: Option<&'a str>,
) -> Option<&'a str> {
    character_font(config, document, key, speaker)
        .or(authored_font)
        .or_else(|| config.document_fonts.get(key).map(String::as_str))
        .or_else(|| (!config.font.is_empty()).then_some(config.font.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_document_character_and_project_fonts_with_stable_keys() {
        let document = super::super::parse_dialogue_source("scene.tdialogue", "@dialogue 1\n@document story\n@characters Cast \"characters\"\n[start]\n// @id hello\nCast.Guide: Hello (end)\n").unwrap();
        let mut config = DialogueAuthoringConfig {
            font: "base.ttf".into(),
            ..Default::default()
        };
        config
            .document_fonts
            .insert("story".into(), "story.ttf".into());
        config
            .character_fonts
            .insert("module:characters#Guide".into(), "guide.ttf".into());
        let speaker = document.sections[0].lines[0].speaker.as_ref();
        assert_eq!(
            font_for(&config, &document, "story", speaker, Some("authored.ttf")),
            Some("guide.ttf")
        );
        assert_eq!(
            font_for(&config, &document, "story", None, None),
            Some("story.ttf")
        );
        assert_eq!(
            font_for(&config, &document, "other", None, None),
            Some("base.ttf")
        );
        assert!(!valid_font("../outside.ttf"));
        assert!(valid_font("assets/Fonts/Body.OTF"));
    }
}
