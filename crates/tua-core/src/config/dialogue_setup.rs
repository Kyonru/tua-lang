//! Project dialogue defaults and source-preserving configuration proposals.
use super::{parse_config, DialogueAuthoringConfig, I18nCatalogConfig, I18nConfig, ProjectConfig};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSetupValues {
    pub source: PathBuf,
    pub dialogue: DialogueAuthoringConfig,
    pub i18n: I18nConfig,
}

impl From<ProjectConfig> for DialogueSetupValues {
    fn from(config: ProjectConfig) -> Self {
        Self {
            source: config.source,
            dialogue: config.dialogue,
            i18n: config.i18n,
        }
    }
}

pub(super) fn validate_defaults(config: &DialogueAuthoringConfig) -> Result<(), String> {
    for (name, path) in [
        ("directory", &config.directory),
        ("export_directory", &config.export_directory),
    ] {
        if path.as_os_str().is_empty()
            || path.to_string_lossy().contains('\\')
            || (path != Path::new(".")
                && path
                    .components()
                    .any(|part| !matches!(part, Component::Normal(_))))
        {
            return Err(format!(
                "dialogue.{name} must be a relative directory without '..'"
            ));
        }
    }
    for (name, module) in [
        ("characters", &config.characters),
        ("context", &config.context),
        ("actions", &config.actions),
        ("events", &config.events),
    ] {
        if !module.is_empty() && !crate::dialogue_asset::valid_module_name(module) {
            return Err(format!(
                "dialogue.{name} must be an extensionless project module name"
            ));
        }
    }
    if !crate::dialogue_asset::identifier(&config.character_alias)
        || config.character_alias.contains(['.', '-'])
    {
        return Err("dialogue.character_alias must be a simple identifier".into());
    }
    if !matches!(config.preview_view.as_str(), "read" | "flow") {
        return Err("dialogue.preview_view must be 'read' or 'flow'".into());
    }
    if !config.font.is_empty() && !crate::dialogue_asset::typography::valid_font(&config.font) {
        return Err("dialogue.font must be a source-relative .ttf or .otf file".into());
    }
    for (name, fonts) in [
        ("document_fonts", &config.document_fonts),
        ("character_fonts", &config.character_fonts),
        ("style_fonts", &config.style_fonts),
    ] {
        for (key, font) in fonts {
            if key.is_empty()
                || key.len() > 512
                || key.chars().any(char::is_control)
                || !crate::dialogue_asset::typography::valid_font(font)
            {
                return Err(format!(
                    "dialogue.{name} needs nonempty keys and source-relative .ttf or .otf files"
                ));
            }
        }
    }
    Ok(())
}

pub fn inspect(source: &str) -> Result<DialogueSetupValues, String> {
    parse_config(source)
        .map(Into::into)
        .map_err(|error| error.to_string())
}

/// Configuration keys explicitly present in the supplied document. The form
/// can distinguish project choices from inherited defaults without a TOML parser.
pub fn explicit_fields(source: &str) -> Result<Vec<String>, String> {
    let document = source
        .parse::<DocumentMut>()
        .map_err(|error| error.to_string())?;
    let mut fields = Vec::new();
    if document.get("source").is_some() {
        fields.push("source".into());
    }
    for name in ["dialogue", "i18n"] {
        if let Some(table) = document.get(name).and_then(Item::as_table_like) {
            fields.extend(table.iter().map(|(key, _)| format!("{name}.{key}")));
        }
    }
    Ok(fields)
}

// Replace only a changed value, retaining its existing key and comment trivia.
fn set(table: &mut dyn TableLike, key: &str, mut value: Value) {
    if let Some(item) = table.get_mut(key) {
        if let Some(old) = item.as_value() {
            *value.decor_mut() = old.decor().clone();
        }
        *item = Item::Value(value);
    } else {
        table.insert(key, Item::Value(value));
    }
}

fn section<'a>(document: &'a mut DocumentMut, name: &str) -> Result<&'a mut dyn TableLike, String> {
    if !document.as_table().contains_key(name) {
        document.insert(name, Item::Table(Table::new()));
    }
    document
        .get_mut(name)
        .and_then(Item::as_table_like_mut)
        .ok_or_else(|| format!("Expected a table for [{name}]"))
}

fn update_catalog_table(table: &mut dyn TableLike, catalog: &I18nCatalogConfig) {
    if table.get("locale").and_then(Item::as_str) != Some(catalog.locale.as_str()) {
        set(table, "locale", Value::from(catalog.locale.as_str()));
    }
    let path = catalog.path.to_string_lossy();
    if table.get("path").and_then(Item::as_str) != Some(path.as_ref()) {
        set(table, "path", Value::from(path.as_ref()));
    }
}

fn catalog_index<T: TableLike>(
    rows: &[T],
    catalog: &I18nCatalogConfig,
    used: &[usize],
) -> Option<usize> {
    let path = catalog.path.to_string_lossy();
    let find = |key: &str, value: &str| {
        rows.iter()
            .enumerate()
            .find(|(index, row)| {
                !used.contains(index) && row.get(key).and_then(Item::as_str) == Some(value)
            })
            .map(|(index, _)| index)
    };
    find("locale", &catalog.locale).or_else(|| find("path", &path))
}

fn update_catalogs(table: &mut dyn TableLike, catalogs: &[I18nCatalogConfig], inline: bool) {
    let item = table.get("catalogs");
    let mut used = Vec::new();
    if inline || item.and_then(Item::as_array).is_some() {
        let existing = item.and_then(Item::as_array);
        let previous: Vec<InlineTable> = existing
            .into_iter()
            .flat_map(Array::iter)
            .filter_map(Value::as_inline_table)
            .cloned()
            .collect();
        let mut array = Array::new();
        if let Some(existing) = existing {
            *array.decor_mut() = existing.decor().clone();
        }
        for catalog in catalogs {
            let mut row = catalog_index(&previous, catalog, &used)
                .map(|index| {
                    used.push(index);
                    previous[index].clone()
                })
                .unwrap_or_default();
            update_catalog_table(&mut row, catalog);
            array.push(Value::InlineTable(row));
        }
        set(table, "catalogs", Value::Array(array));
    } else {
        let previous: Vec<Table> = item
            .and_then(Item::as_array_of_tables)
            .into_iter()
            .flat_map(ArrayOfTables::iter)
            .cloned()
            .collect();
        if catalogs.is_empty() {
            set(table, "catalogs", Value::Array(Array::new()));
            return;
        }
        let mut array = ArrayOfTables::new();
        let mut positions: Vec<_> = previous.iter().filter_map(Table::position).collect();
        positions.sort_unstable();
        for (index, catalog) in catalogs.iter().enumerate() {
            let mut row = catalog_index(&previous, catalog, &used)
                .map(|index| {
                    used.push(index);
                    previous[index].clone()
                })
                .unwrap_or_default();
            if let Some(position) = positions.get(index).or_else(|| positions.last()) {
                row.set_position(*position);
            }
            update_catalog_table(&mut row, catalog);
            array.push(row);
        }
        table.insert("catalogs", Item::ArrayOfTables(array));
    }
}

/// Return proposed TOML without touching the project or its existing document.
pub fn propose(source: &str, values: &DialogueSetupValues) -> Result<String, String> {
    let current = parse_config(source).map_err(|error| error.to_string())?;
    let mut expected = current.clone();
    expected.source = values.source.clone();
    expected.dialogue = values.dialogue.clone();
    expected.i18n = values.i18n.clone();
    if expected == current {
        return Ok(source.into());
    }
    let mut document = source
        .parse::<DocumentMut>()
        .map_err(|error| error.to_string())?;
    if current.source != values.source {
        set(
            document.as_table_mut(),
            "source",
            Value::from(values.source.to_string_lossy().as_ref()),
        );
    }
    if current.dialogue != values.dialogue {
        let inline = document
            .get("dialogue")
            .and_then(Item::as_inline_table)
            .is_some();
        let table = section(&mut document, "dialogue")?;
        let before = &current.dialogue;
        let after = &values.dialogue;
        for (key, old, new) in [
            (
                "directory",
                before.directory.to_string_lossy().as_ref(),
                after.directory.to_string_lossy().as_ref(),
            ),
            (
                "characters",
                before.characters.as_str(),
                after.characters.as_str(),
            ),
            (
                "character_alias",
                before.character_alias.as_str(),
                after.character_alias.as_str(),
            ),
            ("context", before.context.as_str(), after.context.as_str()),
            ("actions", before.actions.as_str(), after.actions.as_str()),
            ("events", before.events.as_str(), after.events.as_str()),
            ("font", before.font.as_str(), after.font.as_str()),
            (
                "preview_view",
                before.preview_view.as_str(),
                after.preview_view.as_str(),
            ),
            (
                "export_directory",
                before.export_directory.to_string_lossy().as_ref(),
                after.export_directory.to_string_lossy().as_ref(),
            ),
        ] {
            if old != new {
                set(table, key, Value::from(new));
            }
        }
        for (key, old, new) in [
            (
                "document_fonts",
                &before.document_fonts,
                &after.document_fonts,
            ),
            (
                "character_fonts",
                &before.character_fonts,
                &after.character_fonts,
            ),
            ("style_fonts", &before.style_fonts, &after.style_fonts),
        ] {
            if old == new {
                continue;
            }
            if table.get(key).is_none() {
                if inline {
                    table.insert(key, Item::Value(Value::InlineTable(InlineTable::new())));
                } else {
                    table.insert(key, Item::Table(Table::new()));
                }
            }
            let fonts = table
                .get_mut(key)
                .and_then(Item::as_table_like_mut)
                .ok_or_else(|| format!("Expected a table for dialogue.{key}"))?;
            for name in old.keys().filter(|name| !new.contains_key(*name)) {
                fonts.remove(name);
            }
            for (name, value) in new {
                if old.get(name) != Some(value) {
                    set(fonts, name, Value::from(value.as_str()));
                }
            }
        }
        if before.rich_text != after.rich_text {
            set(table, "rich_text", Value::from(after.rich_text));
        }
    }
    if current.i18n != values.i18n {
        let inline = document
            .get("i18n")
            .and_then(Item::as_inline_table)
            .is_some();
        let table = section(&mut document, "i18n")?;
        let before = &current.i18n;
        let after = &values.i18n;
        if before.enabled != after.enabled {
            set(table, "enabled", Value::from(after.enabled));
        }
        for (key, old, new) in [
            (
                "default_locale",
                before.default_locale.as_str(),
                after.default_locale.as_str(),
            ),
            (
                "fallback_locale",
                before.fallback_locale.as_str(),
                after.fallback_locale.as_str(),
            ),
        ] {
            if old != new {
                set(table, key, Value::from(new));
            }
        }
        if before.catalogs != after.catalogs {
            update_catalogs(table, &after.catalogs, inline);
        }
    }
    let result = document.to_string();
    let checked = parse_config(&result).map_err(|error| error.to_string())?;
    if checked != expected {
        return Err(
            "Proposed configuration did not preserve the requested and existing settings".into(),
        );
    }
    Ok(result)
}

/// Create a valid initial source document from explicitly selected defaults.
pub fn starter(defaults: &DialogueAuthoringConfig, document_id: &str) -> Result<String, String> {
    validate_defaults(defaults)?;
    if !crate::dialogue_asset::identifier(document_id) {
        return Err("Document ID must start with a letter or underscore and use letters, digits, underscores, dots or hyphens".into());
    }
    let mut source = String::from("@dialogue 1\n");
    if defaults.rich_text {
        source.push_str("@text rich\n");
    }
    source.push_str(&format!("@document {document_id}\n"));
    if !defaults.characters.is_empty() {
        source.push_str(&format!(
            "@characters {} \"{}\"\n",
            defaults.character_alias, defaults.characters
        ));
    }
    for (directive, module) in [
        ("context", &defaults.context),
        ("actions", &defaults.actions),
        ("events", &defaults.events),
    ] {
        if !module.is_empty() {
            source.push_str(&format!("@{directive} \"{module}\"\n"));
        }
    }
    source.push_str(&format!(
        "\n[start]\n// @id {document_id}.welcome\n: Welcome. (end)\n"
    ));
    crate::dialogue_asset::parse_dialogue_source("starter.tdialogue", &source).map_err(
        |errors| {
            errors
                .first()
                .map(|error| error.message.clone())
                .unwrap_or_default()
        },
    )?;
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposals_preserve_unrelated_configuration_and_catalog_comments() {
        let source = "# project comment\nsource = \"game\" # source note\nmain = \"main.tua\"\n\n[format]\nindent_width = 4 # keep\n\n[i18n]\nenabled = true\n\n[[i18n.catalogs]] # english\nlocale = \"en\"\npath = \"locales/en.lua\" # path note\n";
        let mut values = inspect(source).unwrap();
        assert_eq!(propose(source, &values).unwrap(), source);
        values.dialogue.characters = "cast.characters".into();
        assert_eq!(values.dialogue.preview_view, "flow");
        values.dialogue.preview_view = "read".into();
        values.i18n.catalogs[0].path = PathBuf::from("text/en.lua");
        values.i18n.catalogs.push(I18nCatalogConfig {
            locale: "fr".into(),
            path: PathBuf::from("text/fr.lua"),
        });
        let updated = propose(source, &values).unwrap();
        for text in [
            "# project comment",
            "source = \"game\" # source note",
            "indent_width = 4 # keep",
            "# english",
            "# path note",
        ] {
            assert!(updated.contains(text), "lost {text}: {updated}");
        }
        assert_eq!(inspect(&updated).unwrap(), values);
        assert_eq!(parse_config(&updated).unwrap().format.indent_width, 4);
        let mut swapped = values.clone();
        swapped.i18n.catalogs.reverse();
        assert_eq!(
            inspect(&propose(&updated, &swapped).unwrap()).unwrap(),
            swapped
        );
    }

    #[test]
    fn inline_settings_are_edited_without_replacing_other_keys() {
        let source = "source = 'src'\ni18n = { enabled = true, catalogs = [{ locale = 'en', path = 'en.lua' }] } # keep\ndialogue = { directory = 'scenes', rich_text = false }\n";
        let mut values = inspect(source).unwrap();
        values.dialogue.context = "story".into();
        values
            .dialogue
            .style_fonts
            .insert("thought".into(), "fonts/thought.ttf".into());
        values.i18n.catalogs[0].path = "text/en.lua".into();
        let changed = propose(source, &values).unwrap();
        assert!(changed.contains("# keep"));
        assert_eq!(inspect(&changed).unwrap(), values);
        values.dialogue.directory = "../outside".into();
        assert!(propose(source, &values).is_err());
    }

    #[test]
    fn starter_uses_actual_typed_directives_and_is_parseable() {
        let defaults = DialogueAuthoringConfig {
            characters: "story.cast".into(),
            character_alias: "People".into(),
            context: "story.context".into(),
            actions: "story.actions".into(),
            events: "story.events".into(),
            rich_text: false,
            ..Default::default()
        };
        let source = starter(&defaults, "harbor.arrival").unwrap();
        assert!(source.contains("@characters People \"story.cast\""));
        assert!(source.contains("@context \"story.context\""));
        assert!(source.contains("@actions \"story.actions\""));
        assert!(source.contains("@events \"story.events\""));
        assert!(source.contains("// @id harbor.arrival.welcome"));
        assert!(!source.contains("@text rich"));
        assert!(starter(&defaults, "harbor\n[bad]").is_err());
    }
}
