use std::collections::BTreeSet;
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use toml_edit::{Document, InlineTable, Table, Value};

use super::{ConfigParseError, ProjectConfig};
use crate::formatter::{IndentStyle, LineEnding, QuoteStyle};

const CONFIG_SCHEMA_JSON: &str = include_str!("../../../../config/schema.json");

#[derive(Debug, Deserialize)]
struct ConfigSchema {
    settings: Vec<ConfigSetting>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigSettingMetadata {
    pub path: String,
    pub section: Option<String>,
    pub key: String,
    pub type_name: String,
    pub default: serde_json::Value,
    pub template: bool,
    pub description: String,
    pub enum_values: Vec<String>,
    pub minimum: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct ConfigSetting {
    path: String,
    #[serde(rename = "type")]
    type_name: String,
    default: serde_json::Value,
    #[serde(default)]
    template: Option<bool>,
    description: String,
    #[serde(default, rename = "enum")]
    enum_values: Vec<String>,
    #[serde(default)]
    minimum: Option<usize>,
}

pub fn parse_config(input: &str) -> Result<ProjectConfig, ConfigParseError> {
    if input.len() > crate::input_limits::MAX_CONFIG_BYTES {
        return Err(parse_error(
            "",
            None,
            "configuration exceeds 1 MiB input limit",
        ));
    }
    catch_unwind(AssertUnwindSafe(|| parse_config_inner(input))).unwrap_or_else(|_| {
        Err(parse_error(
            input,
            None,
            "configuration parser could not process malformed input",
        ))
    })
}

fn parse_config_inner(input: &str) -> Result<ProjectConfig, ConfigParseError> {
    let document = Document::parse(input)
        .map_err(|error| parse_error(input, error.span(), error.message()))?;

    if let Some(error) = first_unknown_setting(input, document.as_table(), "", config_schema()) {
        return Err(error);
    }

    if let Some(language) = document
        .get("language")
        .filter(|language| language.as_str() == Some("legacy"))
    {
        return Err(parse_error(
            input,
            language.span(),
            "The legacy language selector was retired. Convert and verify your sources before removing the selector, or use Tua 0.12.0 with your original sources. See archive/luau-migration/migrate-to-luau.md in the Tua repository.",
        ));
    }

    let config: ProjectConfig =
        toml::from_str(input).map_err(|error| parse_error(input, error.span(), error.message()))?;
    if config.language == crate::ProjectLanguage::Luau
        && (config.extension.is_empty()
            || matches!(config.extension.as_str(), "lua" | "tdialogue")
            || !config
                .extension
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'))
    {
        return Err(parse_error(
            input,
            document.get("extension").and_then(|item| item.span()),
            "Luau typed extensions must be nonempty ASCII names other than lua or tdialogue; rename formerly typed .lua sources before migration",
        ));
    }
    if config.package_pipelines.len() > 64 {
        return Err(parse_error(
            input,
            None,
            "at most 64 package pipelines are supported",
        ));
    }
    let mut package_names = BTreeSet::new();
    for pipeline in &config.package_pipelines {
        if pipeline.name.is_empty()
            || pipeline.name.len() > 64
            || !pipeline
                .name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(parse_error(
                input,
                None,
                "package pipeline names must use ASCII letters, digits, `-`, or `_`",
            ));
        }
        if !package_names.insert(pipeline.name.as_str()) {
            return Err(parse_error(
                input,
                None,
                "package pipeline names must be unique",
            ));
        }
        if pipeline.label.len() > 100 || pipeline.label.chars().any(char::is_control) {
            return Err(parse_error(
                input,
                None,
                "package pipeline label must be at most 100 characters without controls",
            ));
        }
        if pipeline.command.is_empty()
            || pipeline.command[0].is_empty()
            || pipeline.command.iter().any(|arg| arg.contains('\0'))
        {
            return Err(parse_error(
                input,
                None,
                "package pipeline command needs a program and cannot contain NUL",
            ));
        }
        if pipeline.timeout_ms == 0 || pipeline.timeout_ms > 1_800_000 {
            return Err(parse_error(
                input,
                None,
                "package pipeline timeout_ms must be between 1 and 1800000",
            ));
        }
    }
    if config.test.source.components().any(|part| {
        !matches!(
            part,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return Err(parse_error(
            input,
            None,
            "test.source must be project-relative without `..`",
        ));
    }
    if !config.test.source.as_os_str().is_empty() {
        let test_root = crate::normalize_path(&config.test.source);
        let source_root = crate::normalize_path(&config.source);
        let out_root = crate::normalize_path(&config.out);
        if test_root.starts_with(".tua")
            || test_root.starts_with(&out_root)
            || out_root.starts_with(&test_root)
        {
            return Err(parse_error(
                input,
                None,
                "test.source must not overlap output or .tua state directories",
            ));
        }
        if test_root == std::path::Path::new(".") || source_root.starts_with(&test_root) {
            return Err(parse_error(
                input,
                None,
                "test.source must not contain the production source root",
            ));
        }
    }
    if config.i18n.enabled {
        if config.i18n.catalogs.is_empty() {
            return Err(parse_error(
                input,
                None,
                "enabled i18n needs at least one [[i18n.catalogs]] entry",
            ));
        }
        for locale in [&config.i18n.default_locale, &config.i18n.fallback_locale] {
            if !valid_locale(locale) {
                return Err(parse_error(
                    input,
                    None,
                    "i18n locales must use canonical BCP 47-style tags such as `en` or `pt-BR`",
                ));
            }
        }
        if config.i18n.catalogs.len() > 64 {
            return Err(parse_error(
                input,
                None,
                "at most 64 i18n catalogs are supported",
            ));
        }
        let mut locales = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for catalog in &config.i18n.catalogs {
            if !valid_locale(&catalog.locale) {
                return Err(parse_error(
                    input,
                    None,
                    "i18n catalog locale must use a canonical tag such as `en` or `pt-BR`",
                ));
            }
            if !locales.insert(catalog.locale.to_ascii_lowercase()) {
                return Err(parse_error(
                    input,
                    None,
                    "i18n catalog locales must be unique",
                ));
            }
            if catalog.path.extension().and_then(|ext| ext.to_str()) != Some("lua")
                || catalog
                    .path
                    .components()
                    .any(|part| !matches!(part, std::path::Component::Normal(_)))
                || catalog.path.to_string_lossy().contains('\\')
            {
                return Err(parse_error(
                    input,
                    None,
                    "i18n catalog paths must be source-relative `.lua` files without `..`",
                ));
            }
            if catalog
                .path
                .with_extension("")
                .components()
                .any(|part| part.as_os_str().to_string_lossy().contains('.'))
            {
                return Err(parse_error(
                    input,
                    None,
                    "i18n catalog path components cannot contain dots; rename the file or directory so Lua `require` can load it",
                ));
            }
            if !paths.insert(catalog.path.clone()) {
                return Err(parse_error(
                    input,
                    None,
                    "i18n catalog paths must be unique",
                ));
            }
        }
        if !config.i18n.catalogs.is_empty()
            && !locales.contains(&config.i18n.default_locale.to_ascii_lowercase())
        {
            return Err(parse_error(
                input,
                None,
                "i18n.default_locale needs a configured catalog",
            ));
        }
        if !config.i18n.catalogs.is_empty()
            && !locales.contains(&config.i18n.fallback_locale.to_ascii_lowercase())
        {
            return Err(parse_error(
                input,
                None,
                "i18n.fallback_locale needs a configured catalog",
            ));
        }
    }
    Ok(config)
}

fn valid_locale(locale: &str) -> bool {
    let mut parts = locale.split('-');
    let Some(language) = parts.next() else {
        return false;
    };
    if !(2..=8).contains(&language.len()) || !language.bytes().all(|byte| byte.is_ascii_lowercase())
    {
        return false;
    }
    parts.all(|part| {
        (part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_uppercase()))
            || (part.len() == 4
                && part
                    .bytes()
                    .next()
                    .is_some_and(|byte| byte.is_ascii_uppercase())
                && part.bytes().skip(1).all(|byte| byte.is_ascii_lowercase()))
            || (part.len() == 3 && part.bytes().all(|byte| byte.is_ascii_digit()))
    })
}

pub fn config_settings_metadata() -> Vec<ConfigSettingMetadata> {
    config_schema()
        .settings
        .iter()
        .map(ConfigSetting::metadata)
        .collect()
}

pub fn config_setting_metadata(path: &str) -> Option<ConfigSettingMetadata> {
    config_schema()
        .settings
        .iter()
        .find(|setting| setting.path == path)
        .map(ConfigSetting::metadata)
}

pub fn config_section_names() -> Vec<String> {
    schema_child_names(config_schema(), "")
        .into_iter()
        .filter(|name| schema_has_children(config_schema(), name))
        .map(str::to_owned)
        .collect()
}

pub fn config_settings_in_section(section: Option<&str>) -> Vec<ConfigSettingMetadata> {
    config_schema()
        .settings
        .iter()
        .filter(|setting| setting.section().as_deref() == section)
        .map(ConfigSetting::metadata)
        .collect()
}

pub fn closest_config_child_name(prefix: &str, name: &str) -> Option<String> {
    closest_name(name, schema_child_names(config_schema(), prefix)).map(str::to_owned)
}

pub(super) fn deserialize_quote_style<'de, D>(deserializer: D) -> Result<QuoteStyle, D::Error>
where
    D: Deserializer<'de>,
{
    match String::deserialize(deserializer)?.as_str() {
        "preserve" => Ok(QuoteStyle::Preserve),
        "auto-double" => Ok(QuoteStyle::AutoDouble),
        "double" => Ok(QuoteStyle::Double),
        "single" => Ok(QuoteStyle::Single),
        _ => Err(D::Error::custom(
            "expected quote style \"preserve\", \"auto-double\", \"double\", or \"single\"",
        )),
    }
}

pub(super) fn deserialize_indent_style<'de, D>(deserializer: D) -> Result<IndentStyle, D::Error>
where
    D: Deserializer<'de>,
{
    match String::deserialize(deserializer)?.as_str() {
        "spaces" => Ok(IndentStyle::Spaces),
        "tabs" => Ok(IndentStyle::Tabs),
        _ => Err(D::Error::custom(
            "expected indent style \"spaces\" or \"tabs\"",
        )),
    }
}

pub(super) fn deserialize_line_ending<'de, D>(deserializer: D) -> Result<LineEnding, D::Error>
where
    D: Deserializer<'de>,
{
    match String::deserialize(deserializer)?.as_str() {
        "lf" => Ok(LineEnding::Lf),
        "crlf" => Ok(LineEnding::Crlf),
        "preserve" => Ok(LineEnding::Preserve),
        _ => Err(D::Error::custom(
            "expected line ending \"lf\", \"crlf\", or \"preserve\"",
        )),
    }
}

pub(super) fn deserialize_positive_usize<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    let value = usize::deserialize(deserializer)?;
    if value == 0 {
        Err(D::Error::custom(
            "expected an integer greater than or equal to 1",
        ))
    } else {
        Ok(value)
    }
}

fn config_schema() -> &'static ConfigSchema {
    static SCHEMA: OnceLock<ConfigSchema> = OnceLock::new();

    SCHEMA.get_or_init(|| {
        serde_json::from_str(CONFIG_SCHEMA_JSON).expect("config/schema.json should be valid")
    })
}

impl ConfigSetting {
    fn metadata(&self) -> ConfigSettingMetadata {
        ConfigSettingMetadata {
            path: self.path.clone(),
            section: self.section(),
            key: self.key().to_owned(),
            type_name: self.type_name.clone(),
            default: self.default.clone(),
            template: self.template != Some(false),
            description: self.description.clone(),
            enum_values: self.enum_values.clone(),
            minimum: self.minimum,
        }
    }

    fn section(&self) -> Option<String> {
        self.path
            .rsplit_once('.')
            .map(|(section, _)| section.to_owned())
    }

    fn key(&self) -> &str {
        self.path
            .rsplit_once('.')
            .map_or(self.path.as_str(), |(_, key)| key)
    }
}

fn first_unknown_setting(
    input: &str,
    table: &Table,
    prefix: &str,
    schema: &ConfigSchema,
) -> Option<ConfigParseError> {
    for (name, item) in table.iter() {
        let (key, _) = table
            .get_key_value(name)
            .expect("iterated TOML key should remain available");
        let path = join_path(prefix, name);
        let has_children = schema_has_children(schema, &path);

        if !schema_has_path(schema, &path) && !has_children {
            return Some(unknown_setting_error(
                input,
                prefix,
                name,
                item.is_table(),
                key.span(),
                schema,
            ));
        }

        if !has_children {
            continue;
        }

        if let Some(child_table) = item.as_table() {
            if let Some(error) = first_unknown_setting(input, child_table, &path, schema) {
                return Some(error);
            }
        } else if let Some(inline_table) = item.as_value().and_then(Value::as_inline_table) {
            if let Some(error) = first_unknown_inline_setting(input, inline_table, &path, schema) {
                return Some(error);
            }
        }
    }

    None
}

fn first_unknown_inline_setting(
    input: &str,
    table: &InlineTable,
    prefix: &str,
    schema: &ConfigSchema,
) -> Option<ConfigParseError> {
    for (name, value) in table.iter() {
        let (key, _) = table
            .get_key_value(name)
            .expect("iterated inline TOML key should remain available");
        let path = join_path(prefix, name);
        let has_children = schema_has_children(schema, &path);

        if !schema_has_path(schema, &path) && !has_children {
            return Some(unknown_setting_error(
                input,
                prefix,
                name,
                false,
                key.span(),
                schema,
            ));
        }

        if has_children {
            if let Some(child_table) = value.as_inline_table() {
                if let Some(error) = first_unknown_inline_setting(input, child_table, &path, schema)
                {
                    return Some(error);
                }
            }
        }
    }

    None
}

fn unknown_setting_error(
    input: &str,
    prefix: &str,
    name: &str,
    table: bool,
    span: Option<Range<usize>>,
    schema: &ConfigSchema,
) -> ConfigParseError {
    if prefix == "diagnostics"
        && matches!(
            name,
            "wrong_argument_count" | "parameter_type_mismatches" | "return_type_mismatches"
        )
    {
        let replacement = if name == "wrong_argument_count" {
            "TL1004"
        } else {
            "TL1003"
        };

        return parse_error(
            input,
            span,
            format!(
                "diagnostics.{name} was removed because function contracts are always checked; use `severity = {{ {replacement} = \"warning\" }}` to override its severity"
            ),
        );
    }

    let is_section = prefix.is_empty() && table;
    let mut message = if is_section {
        format!("unknown config section `{name}`")
    } else if prefix.is_empty() {
        format!("unknown config key `{name}`")
    } else {
        format!("unknown {prefix} config key `{name}`")
    };

    if let Some(suggestion) = closest_name(name, schema_child_names(schema, prefix)) {
        if is_section {
            message.push_str(&format!("; did you mean `[{suggestion}]`?"));
        } else {
            message.push_str(&format!("; did you mean `{suggestion}`?"));
        }
    }

    parse_error(input, span, message)
}

fn schema_has_path(schema: &ConfigSchema, path: &str) -> bool {
    schema.settings.iter().any(|setting| setting.path == path)
}

fn schema_has_children(schema: &ConfigSchema, path: &str) -> bool {
    let prefix = format!("{path}.");

    schema
        .settings
        .iter()
        .any(|setting| setting.path.starts_with(&prefix))
}

fn schema_child_names<'a>(schema: &'a ConfigSchema, prefix: &str) -> Vec<&'a str> {
    let nested_prefix = if prefix.is_empty() {
        None
    } else {
        Some(format!("{prefix}."))
    };
    let mut names = BTreeSet::new();

    for setting in &schema.settings {
        let remainder = match &nested_prefix {
            Some(nested_prefix) => setting.path.strip_prefix(nested_prefix),
            None => Some(setting.path.as_str()),
        };
        let Some(remainder) = remainder else {
            continue;
        };

        if let Some(name) = remainder.split('.').next() {
            names.insert(name);
        }
    }

    names.into_iter().collect()
}

fn closest_name<'a>(name: &str, candidates: Vec<&'a str>) -> Option<&'a str> {
    let name_len = name.chars().count();
    let (candidate, distance) = candidates
        .into_iter()
        .map(|candidate| (candidate, edit_distance(name, candidate)))
        .min_by_key(|(candidate, distance)| (*distance, *candidate))?;
    let candidate_len = candidate.chars().count();
    let longest = name_len.max(candidate_len);

    (distance <= 2 && distance.saturating_mul(3) <= longest).then_some(candidate)
}

fn edit_distance(left: &str, right: &str) -> usize {
    let right = right.chars().collect::<Vec<_>>();
    let mut previous = (0..=right.len()).collect::<Vec<_>>();

    for (left_index, left_char) in left.chars().enumerate() {
        let mut current = Vec::with_capacity(right.len() + 1);
        current.push(left_index + 1);

        for (right_index, right_char) in right.iter().enumerate() {
            let substitution = previous[right_index] + usize::from(left_char != *right_char);
            let insertion = current[right_index] + 1;
            let deletion = previous[right_index + 1] + 1;
            current.push(substitution.min(insertion).min(deletion));
        }

        previous = current;
    }

    previous[right.len()]
}

fn join_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}.{name}")
    }
}

fn parse_error(
    input: &str,
    span: Option<Range<usize>>,
    message: impl Into<String>,
) -> ConfigParseError {
    let span = normalized_span(input, span.unwrap_or(0..0));
    let (line, column) = source_position(input, span.start);
    let (end_line, end_column) = source_position(input, span.end);

    ConfigParseError {
        line,
        column,
        end_line,
        end_column,
        message: message.into(),
    }
}

fn normalized_span(input: &str, span: Range<usize>) -> Range<usize> {
    let start = floor_char_boundary(input, span.start.min(input.len()));
    let mut end = floor_char_boundary(input, span.end.min(input.len()));

    if end <= start {
        end = input[start..]
            .chars()
            .next()
            .map_or(start, |character| start + character.len_utf8());
    }

    start..end
}

fn floor_char_boundary(input: &str, mut byte: usize) -> usize {
    while byte > 0 && !input.is_char_boundary(byte) {
        byte -= 1;
    }

    byte
}

fn source_position(input: &str, byte: usize) -> (usize, usize) {
    let prefix = &input[..floor_char_boundary(input, byte.min(input.len()))];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_prefix = prefix.rsplit_once('\n').map_or(prefix, |(_, line)| line);
    let column = line_prefix.encode_utf16().count() + 1;

    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_CONFIG_TEXT;

    #[test]
    fn edit_distance_handles_insertions_deletions_and_substitutions() {
        assert_eq!(edit_distance("missing_requirez", "missing_requires"), 1);
        assert_eq!(edit_distance("format", "form"), 2);
        assert_eq!(edit_distance("source", "target"), 5);
    }

    #[test]
    fn schema_paths_and_defaults_match_default_config_text() {
        let defaults =
            toml::from_str::<toml::Value>(DEFAULT_CONFIG_TEXT).expect("defaults should parse");
        let mut default_paths = BTreeSet::new();

        collect_leaf_paths(&defaults, "", &mut default_paths);

        let schema_paths = config_schema()
            .settings
            .iter()
            .filter(|setting| setting.template != Some(false))
            .map(|setting| setting.path.as_str())
            .collect::<BTreeSet<_>>();

        assert_eq!(
            schema_paths,
            default_paths.iter().map(String::as_str).collect()
        );

        for setting in &config_schema().settings {
            if setting.template == Some(false) {
                continue;
            }
            let value = value_at_path(&defaults, &setting.path)
                .unwrap_or_else(|| panic!("missing default for {}", setting.path));
            let value = serde_json::to_value(value).expect("TOML default should serialize");

            assert_eq!(
                value, setting.default,
                "schema default should match {}",
                setting.path
            );
        }
    }

    #[test]
    fn package_pipelines_require_safe_unique_names_and_commands() {
        let configured = "[[package_pipelines]]\nname = \"switch\"\nlabel = \"Switch homebrew\"\ncommand = [\"python3\", \"scripts/package.py\"]\n";
        let parsed = parse_config(configured).unwrap();
        assert_eq!(parsed.package_pipelines[0].name, "switch");
        assert_eq!(parsed.package_pipelines[0].timeout_ms, 300_000);
        for invalid in [
            "[[package_pipelines]]\nname = \"../escape\"\ncommand = [\"tool\"]\n",
            "[[package_pipelines]]\nname = \"switch\"\ncommand = []\n",
            "[[package_pipelines]]\nname = \"switch\"\ncommand = [\"tool\"]\n[[package_pipelines]]\nname = \"switch\"\ncommand = [\"tool\"]\n",
            "[[package_pipelines]]\nname = \"switch\"\ncommand = [\"tool\"]\ntimeout_ms = 0\n",
        ] {
            assert!(parse_config(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn generated_project_templates_select_luau() {
        const DEFAULT_TEMPLATE: &str = include_str!("../../../../config/templates/default.toml");
        const MINIMAL_TEMPLATE: &str = include_str!("../../../../config/templates/minimal.toml");

        assert_eq!(
            DEFAULT_TEMPLATE.strip_prefix("language = \"luau\"\n"),
            Some(DEFAULT_CONFIG_TEXT)
        );
        for template in [DEFAULT_TEMPLATE, MINIMAL_TEMPLATE] {
            assert_eq!(
                parse_config(template)
                    .expect("generated project template")
                    .language,
                crate::ProjectLanguage::Luau
            );
        }
    }

    #[test]
    fn schema_metadata_exposes_sections_and_settings() {
        assert!(config_section_names().contains(&"diagnostics".to_owned()));

        let diagnostics = config_settings_in_section(Some("diagnostics"));

        assert!(diagnostics
            .iter()
            .any(|setting| setting.key == "missing_requires"
                && setting.path == "diagnostics.missing_requires"
                && setting.type_name == "boolean"));

        let quote_style = config_setting_metadata("format.quote_style")
            .expect("quote style should be schema backed");

        assert_eq!(
            quote_style.enum_values,
            ["preserve", "auto-double", "double", "single"]
        );
        assert_eq!(
            closest_config_child_name("diagnostics", "missing_requirez").as_deref(),
            Some("missing_requires")
        );
    }

    fn collect_leaf_paths(value: &toml::Value, prefix: &str, paths: &mut BTreeSet<String>) {
        let Some(table) = value.as_table() else {
            paths.insert(prefix.to_owned());
            return;
        };

        if table.is_empty() {
            paths.insert(prefix.to_owned());
            return;
        }

        for (name, value) in table {
            collect_leaf_paths(value, &join_path(prefix, name), paths);
        }
    }

    fn value_at_path<'a>(value: &'a toml::Value, path: &str) -> Option<&'a toml::Value> {
        path.split('.')
            .try_fold(value, |value, key| value.as_table()?.get(key))
    }
}
