//! Source-owned localization catalog facts for the adopted Luau Frontend.
//! Only configured plain Lua data modules and independent authored dialogue
//! assets are parsed here. No game source is executed or checked again.
use crate::i18n::{CatalogEntry, CatalogIndex, CatalogValue};
use crate::vfs::{normalize_path, VfsSnapshot, VfsSourceVersion};
use crate::{Diagnostic, I18nConfig, LocalizationPage, ParsedSource, SourcePosition, SourceSpan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::luau_spike::{AuthoredLines, LuauSpan};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LuauI18nShape {
    Text,
    Dialogue,
    Dynamic,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LuauI18nKeyContract {
    pub shape: LuauI18nShape,
    pub placeholders: BTreeSet<String>,
    pub plural: bool,
}

/// Type-affecting facts, separately versioned from stable host declarations
/// and from prose/source locations used by editor requests. Text-only edits
/// never dirty the upstream Frontend.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct LuauI18nWire {
    pub locales: BTreeSet<String>,
    pub keys: BTreeMap<String, LuauI18nKeyContract>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LuauI18nUseKind {
    Key,
    Locale,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauI18nUse {
    pub kind: LuauI18nUseKind,
    pub value: String,
    pub span: LuauSpan,
    pub call_span: Option<LuauSpan>,
    pub arguments_span: Option<LuauSpan>,
    pub translation: Option<bool>,
    pub locale: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauI18nUseSite {
    pub kind: LuauI18nUseKind,
    pub value: String,
    pub span: SourceSpan,
    pub call_span: Option<SourceSpan>,
    pub arguments_span: Option<SourceSpan>,
    pub translation: bool,
    pub locale: Option<String>,
}

fn contains(outer: SourceSpan, inner: SourceSpan) -> bool {
    (outer.start.line, outer.start.column) <= (inner.start.line, inner.start.column)
        && (outer.end.line, outer.end.column) >= (inner.end.line, inner.end.column)
}

impl LuauI18nUse {
    /// Validate original upstream spans against the exact source revision.
    /// No display positions or generated offsets are accepted from a worker.
    pub fn authored(&self, source: &str) -> Option<LuauI18nUseSite> {
        if self.value.len() > 4096 {
            return None;
        }
        let lines = AuthoredLines::new(source);
        let span = lines.span(self.span)?;
        let call_span = match self.call_span {
            Some(call) => {
                let call = lines.span(call)?;
                if !contains(call, span) {
                    return None;
                }
                Some(call)
            }
            None => None,
        };
        let arguments_span = match self.arguments_span {
            Some(arguments) => {
                let arguments = lines.span(arguments)?;
                if !contains(call_span?, arguments) || contains(arguments, span) {
                    return None;
                }
                Some(arguments)
            }
            None => None,
        };
        Some(LuauI18nUseSite {
            kind: self.kind,
            value: self.value.clone(),
            span,
            call_span,
            arguments_span,
            translation: self.translation.unwrap_or(false),
            locale: self.locale.clone(),
        })
    }
}

/// Owned source-aware catalog, editor and native type views from the same
/// immutable revision. The literal parser's full values remain in core.
#[derive(Clone, Debug)]
pub struct LuauI18nCatalog {
    config: I18nConfig,
    index: Arc<CatalogIndex>,
    dialogue_id_counts: BTreeMap<String, usize>,
    invalid_dialogue: bool,
    pub wire: Arc<LuauI18nWire>,
}

impl LuauI18nCatalog {
    /// Only literal catalog values cross into the isolated dialogue player.
    pub(crate) fn dialogue_playtest_catalog(
        &self,
        keys: &BTreeSet<String>,
    ) -> crate::dialogue_asset::playtest::PlaytestCatalog {
        use crate::i18n::CatalogValue;
        let mut entries = BTreeMap::<String, BTreeMap<String, serde_json::Value>>::new();
        let mut unavailable = BTreeSet::new();
        for key in keys {
            if self.index.duplicate_keys.contains(key) {
                unavailable.insert(key.clone());
                continue;
            }
            if self
                .config
                .catalogs
                .iter()
                .any(|catalog| self.index.ambiguous_translation(key, &catalog.locale))
            {
                unavailable.insert(key.clone());
            }
            if let Some(locales) = self.index.entries.get(key) {
                for (locale, entry) in locales {
                    let value = match &entry.value {
                        CatalogValue::Text(text) => serde_json::json!(text),
                        CatalogValue::Plural(forms) => serde_json::json!(forms),
                        _ => {
                            unavailable.insert(key.clone());
                            continue;
                        }
                    };
                    entries
                        .entry(locale.clone())
                        .or_default()
                        .insert(key.clone(), value);
                }
            }
        }
        crate::dialogue_asset::playtest::PlaytestCatalog {
            enabled: true,
            default_locale: self.config.default_locale.clone(),
            fallback_locale: self.config.fallback_locale.clone(),
            locales: self
                .config
                .catalogs
                .iter()
                .map(|catalog| catalog.locale.clone())
                .collect(),
            entries,
            unavailable,
        }
    }

    /// Literal localized templates for the authored reader. Source identities and
    /// ranges remain in the original preview. Plural entries show their other
    /// form explicitly; the runtime playtest performs actual plural selection.
    pub fn dialogue_reader_locale(
        &self,
        document: &crate::dialogue_asset::DialogueSource,
        requested: Option<&str>,
        mock: Option<&crate::dialogue_asset::mock::DialogueMockContext>,
    ) -> serde_json::Value {
        use crate::dialogue_asset::{
            mock_text::DialogueMockTextArguments,
            preview::{rich_run_bytes, rich_runs},
            rich_text, DialogueText,
        };
        use serde_json::json;
        let locale = requested.unwrap_or(&self.config.default_locale);
        let locales: Vec<_> = self
            .config
            .catalogs
            .iter()
            .map(|catalog| &catalog.locale)
            .collect();
        let args = mock.and_then(|facts| DialogueMockTextArguments::resolve(document, facts).ok());
        let mut fields = BTreeMap::new();
        let mut bytes = 0usize;
        let mut truncated = false;
        let mut add = |source: &DialogueText| {
            if fields.len() == 4096 || bytes >= 1024 * 1024 {
                truncated = true;
                return;
            }
            let key = &source.id.value;
            if self.index.duplicate_keys.contains(key) {
                return;
            }
            let Some(entry) = self
                .index
                .resolved_entry(key, locale, &self.config.fallback_locale)
            else {
                return;
            };
            let (template, plural) = match &entry.value {
                CatalogValue::Text(text) => (text, false),
                CatalogValue::Plural(forms) => match forms.get("other") {
                    Some(text) => (text, true),
                    None => return,
                },
                _ => return,
            };
            if template.len() > 65536 {
                truncated = true;
                return;
            }
            let mut translated = source.clone();
            translated.value = template.clone();
            if let Some(rich) = &mut translated.rich {
                let Ok(parsed) = rich_text::parse(template, rich.kind) else {
                    return;
                };
                rich.source = template.clone();
                translated.value = parsed.plain_template;
            }
            let formatted = args.as_ref().and_then(|args| args.format(&translated).ok());
            let runs = rich_runs(&translated, formatted.as_ref().and(args.as_ref()));
            let value = formatted.as_ref().unwrap_or(&translated.value);
            let size =
                key.len() + value.len() + runs.as_ref().map_or(0, |runs| rich_run_bytes(runs));
            if size > (1024 * 1024usize).saturating_sub(bytes) {
                truncated = true;
                return;
            }
            bytes += size;
            fields.insert(
                key.clone(),
                json!({"value":value,"rich":runs,"locale":entry.locale,"plural":plural}),
            );
        };
        if !locale.is_empty() && locales.iter().any(|candidate| candidate.as_str() == locale) {
            for section in &document.sections {
                for line in &section.lines {
                    add(&line.text);
                    for choice in &line.choices {
                        add(&choice.text);
                        if let Some(reason) = &choice.reason {
                            add(reason);
                        }
                    }
                }
            }
        }
        json!({"locale":locale,"locales":locales,"fields":fields,"truncated":truncated})
    }

    pub fn translation_proposals(
        &self,
        source_root: &Path,
        snapshot: &VfsSnapshot,
        changes: &[crate::TranslationChange],
    ) -> Result<Vec<crate::TranslationProposal>, String> {
        use crate::TranslationValue;
        if changes.is_empty() || changes.len() > 2048 {
            return Err("Submit between 1 and 2,048 translation changes".into());
        }
        let mut proposals = BTreeMap::<PathBuf, crate::TranslationProposal>::new();
        let mut seen = BTreeSet::new();
        for change in changes {
            let key = &change.key;
            let locale = &change.locale;
            if !seen.insert((key, locale))
                || self.index.duplicate_keys.contains(key)
                || self
                    .dialogue_id_counts
                    .get(key)
                    .is_some_and(|count| *count != 1)
            {
                return Err(format!(
                    "Duplicate or ambiguous translation identity: {key} ({locale})"
                ));
            }
            if key.len() > 1024
                || key
                    .split('.')
                    .any(|part| part.is_empty() || part == "_formats")
            {
                return Err(format!("Invalid translation key: {key}"));
            }
            let catalog = self
                .config
                .catalogs
                .iter()
                .find(|catalog| catalog.locale == *locale)
                .ok_or_else(|| format!("Unknown locale: {locale}"))?;
            if self.index.ambiguous_translation(key, locale) {
                return Err(format!(
                    "Computed or ambiguous catalog namespace: {key} ({locale})"
                ));
            }
            let entries = self
                .index
                .entries
                .get(key)
                .ok_or_else(|| format!("Unknown translation key: {key}"))?;
            let authored = self.index.dialogue_sources.get(key);
            let source_text = authored.and_then(|entry| match &entry.value {
                CatalogValue::Text(text) => Some(text),
                _ => None,
            });
            if source_text != change.expected_source.as_ref()
                || (authored.is_some() && self.invalid_dialogue)
            {
                return Err(format!("Authored dialogue changed or is invalid: {key}"));
            }
            let exact = entries.get(locale);
            let actual = exact.and_then(|entry| TranslationValue::from_catalog(&entry.value));
            if (exact.is_some() && actual.is_none()) || actual != change.expected {
                return Err(format!(
                    "Translation changed or is dynamic: {key} ({locale})"
                ));
            }
            if let TranslationValue::Plural(forms) = &change.value {
                if !forms.contains_key("other")
                    || forms.keys().any(|key| {
                        !matches!(
                            key.as_str(),
                            "zero" | "one" | "two" | "few" | "many" | "other"
                        )
                    })
                {
                    return Err(format!(
                        "Plural translation {key} needs valid categories including other"
                    ));
                }
            }
            let expected = authored.or_else(|| {
                self.index
                    .resolved_entry(key, locale, &self.config.fallback_locale)
            });
            let expected = expected.map(|entry| &entry.placeholders);
            let mut generic_names = BTreeSet::new();
            for text in change.value.texts() {
                if text.len() > 65536 {
                    return Err(format!("Translation exceeds 64 KiB: {key}"));
                }
                if authored.is_some() {
                    let plain = if let Some(kind) = self.index.rich_dialogue.get(key) {
                        crate::dialogue_asset::rich_text::parse(text, *kind)
                            .map_err(|error| {
                                format!("Invalid rich translation {key}: {}", error.message)
                            })?
                            .plain_template
                    } else {
                        text.to_owned()
                    };
                    let names = crate::i18n::dialogue_placeholders(&plain)?;
                    if expected.is_some_and(|expected| *expected != names) {
                        return Err(format!("Placeholder mismatch in {key}"));
                    }
                } else {
                    generic_names.extend(crate::i18n::placeholders(text));
                }
            }
            if authored.is_none() {
                if matches!(change.value, TranslationValue::Plural(_)) {
                    generic_names.insert("count".into());
                }
                if expected.is_some_and(|expected| *expected != generic_names) {
                    return Err(format!("Placeholder mismatch in {key}"));
                }
            }
            let path = normalize_path(source_root.join(&catalog.path));
            if !path.starts_with(source_root) {
                return Err("Catalog path outside source root".into());
            }
            let proposed = proposals.entry(path.clone()).or_insert_with(|| {
                let source = snapshot.source(&path).unwrap_or_default().to_owned();
                crate::TranslationProposal {
                    path: path.clone(),
                    proposed: source.clone(),
                    source,
                }
            });
            if proposed.source.is_empty() {
                return Err(format!("Catalog unavailable: {locale}"));
            }
            proposed.proposed =
                crate::i18n::edit::apply_translation(&path, &proposed.proposed, change)?;
        }
        Ok(proposals.into_values().collect())
    }

    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.index.diagnostics.values().flatten().cloned().collect()
    }

    pub fn page(&self, search: &str, offset: usize, limit: usize) -> LocalizationPage {
        self.index.page(&self.config, search, offset, limit)
    }

    pub fn workspace_page(
        &self,
        search: &str,
        offset: usize,
        limit: usize,
        options: &crate::LocalizationOptions,
    ) -> LocalizationPage {
        self.index
            .filtered_page(&self.config, search, offset, limit, options)
    }

    pub fn locales(&self) -> Vec<String> {
        self.config
            .catalogs
            .iter()
            .map(|catalog| catalog.locale.clone())
            .collect()
    }

    pub fn production_translation(&self, key: &str, locale: &str) -> serde_json::Value {
        let exact = self
            .index
            .entries
            .get(key)
            .and_then(|entries| entries.get(locale));
        if self.index.ambiguous_translation(key, locale) {
            return serde_json::json!({"exact":null,"value":null,"resolvedLocale":null,"dynamic":true,"editable":false});
        }
        let resolved = self
            .index
            .resolved_entry(key, locale, &self.config.fallback_locale);
        serde_json::json!({"exact":exact.and_then(|entry| crate::TranslationValue::from_catalog(&entry.value)),
            "value":resolved.and_then(|entry| crate::TranslationValue::from_catalog(&entry.value)),
            "resolvedLocale":resolved.map(|entry| &entry.locale),
            "dynamic":resolved.is_some_and(|entry| crate::TranslationValue::from_catalog(&entry.value).is_none()),
            "editable":self.index.editable_translation(key, locale)})
    }

    pub(crate) fn entry(&self, key: &str, selected: Option<&str>) -> Option<&CatalogEntry> {
        self.index.resolved_entry(
            key,
            selected.unwrap_or(&self.config.default_locale),
            &self.config.fallback_locale,
        )
    }

    pub fn key_at(&self, path: &Path, position: SourcePosition) -> Option<&str> {
        self.index
            .entry_at(path, position)
            .or_else(|| {
                self.index.dialogue_sources.values().find(|entry| {
                    entry.path == path
                        && contains(
                            entry.span,
                            SourceSpan {
                                start: position,
                                end: position,
                            },
                        )
                })
            })
            .map(|entry| entry.key.as_str())
    }

    pub fn definition_sites(&self, key: &str) -> Vec<(PathBuf, SourceSpan)> {
        self.index
            .entries
            .get(key)
            .into_iter()
            .flat_map(BTreeMap::values)
            .chain(self.index.dialogue_sources.get(key))
            .map(|entry| (entry.path.clone(), entry.span))
            .collect()
    }

    pub fn use_at(
        &self,
        source: &str,
        position: SourcePosition,
        uses: &[LuauI18nUse],
    ) -> Option<LuauI18nUseSite> {
        uses.iter()
            .filter_map(|usage| usage.authored(source))
            .find(|usage| {
                contains(
                    usage.span,
                    SourceSpan {
                        start: position,
                        end: position,
                    },
                )
            })
    }

    pub fn key_site(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        uses: &[LuauI18nUse],
    ) -> Option<(String, SourceSpan)> {
        if let Some(usage) = self
            .use_at(source, position, uses)
            .filter(|usage| usage.kind == LuauI18nUseKind::Key)
        {
            return Some((usage.value, usage.span));
        }
        let key = self.key_at(path, position)?;
        self.definition_sites(key)
            .into_iter()
            .find(|(origin, span)| {
                origin == path
                    && contains(
                        *span,
                        SourceSpan {
                            start: position,
                            end: position,
                        },
                    )
            })
            .map(|(_, span)| (key.to_owned(), span))
    }

    pub fn hover(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        uses: &[LuauI18nUse],
    ) -> Option<crate::Hover> {
        let usage = self
            .use_at(source, position, uses)
            .filter(|usage| usage.kind == LuauI18nUseKind::Key);
        let (key, span) = self.key_site(path, source, position, uses)?;
        if let Some(entry) = self
            .index
            .dialogue_sources
            .get(&key)
            .filter(|entry| usage.is_none() && entry.path == path && entry.span == span)
        {
            if let CatalogValue::Text(text) = &entry.value {
                return Some(crate::Hover {
                    is_markdown: false,
                    contents: format!("dialogue text: {key}\n{text}"),
                    span: Some(span),
                    documentation: None,
                    context: vec![
                        "Localization Explorer shows translations and fallback coverage".into(),
                    ],
                });
            }
        }
        let entry = if let Some(usage) = &usage {
            self.entry(&key, usage.locale.as_deref())
                .or_else(|| self.index.dialogue_sources.get(&key))?
        } else {
            self.index
                .entry_at(path, position)
                .or_else(|| self.index.dialogue_sources.get(&key))?
        };
        let preview = match &entry.value {
            CatalogValue::Text(value) => format!("`{}`", value.replace('`', r"\`")),
            CatalogValue::Dialogue(lines) => format!("{} dialogue lines", lines.len()),
            CatalogValue::Plural(forms) => format!(
                "plural forms: {}",
                forms.keys().cloned().collect::<Vec<_>>().join(", ")
            ),
            CatalogValue::Dynamic => "calculated at game runtime".into(),
        };
        Some(crate::Hover {
            is_markdown: true,
            contents: format!(
                "**{key}** · {preview}\n\nCatalog: `{}` · locale `{}`",
                entry.path.display(),
                entry.locale
            ),
            span: Some(span),
            documentation: (!entry.placeholders.is_empty()).then(|| {
                format!(
                    "Required arguments: {}",
                    entry
                        .placeholders
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }),
            context: Vec::new(),
        })
    }

    pub fn definition(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        uses: &[LuauI18nUse],
    ) -> Option<crate::Definition> {
        let (key, _) = self.key_site(path, source, position, uses)?;
        let usage = self.use_at(source, position, uses);
        let entry = self
            .entry(
                &key,
                usage.as_ref().and_then(|usage| usage.locale.as_deref()),
            )
            .or_else(|| self.index.dialogue_sources.get(&key))?;
        Some(crate::Definition {
            path: entry.path.clone(),
            span: entry.span,
            kind: crate::DefinitionKind::TableField,
        })
    }

    pub fn completions(
        &self,
        source: &str,
        position: SourcePosition,
        uses: &[LuauI18nUse],
    ) -> Option<Vec<crate::Completion>> {
        use crate::completion::context::{completion_context, CompletionContext};
        use crate::{Completion, CompletionKind};
        let completion =
            |label: String, kind: CompletionKind, detail: String, insert: String, documentation| {
                Completion {
                    label,
                    kind,
                    detail: Some(detail),
                    documentation,
                    deprecation: None,
                    insert_text: Some(insert),
                    filter_text: None,
                    is_snippet: false,
                    module_path: None,
                    source_module: None,
                    additional_text_edits: Vec::new(),
                }
            };
        if let CompletionContext::StringArgument { prefix, .. } =
            completion_context(source, position)?
        {
            let usage = self.use_at(source, position, uses)?;
            let keys = usage.kind == LuauI18nUseKind::Key;
            let values = if keys {
                self.wire.keys.keys().collect::<Vec<_>>()
            } else {
                self.wire.locales.iter().collect::<Vec<_>>()
            };
            return Some(
                values
                    .into_iter()
                    .filter(|value| value.starts_with(&prefix))
                    .take(256)
                    .map(|value| {
                        completion(
                            value.clone(),
                            CompletionKind::Value,
                            if keys {
                                "translation key".into()
                            } else {
                                "configured locale".into()
                            },
                            crate::completion::escape_completion_string(source, position, value),
                            keys.then(|| self.entry(value, None))
                                .flatten()
                                .map(|entry| format!("Default: {:?}", entry.value)),
                        )
                    })
                    .collect(),
            );
        }
        // The actual resolved call gives the source-owned arguments table.
        // Parse only its active top-level field prefix for presentation.
        // No semantic inference or raw callee-name guess is involved.
        let usage = uses
            .iter()
            .filter_map(|usage| usage.authored(source))
            .find(|usage| {
                usage.translation
                    && usage.arguments_span.is_some_and(|span| {
                        contains(
                            span,
                            SourceSpan {
                                start: position,
                                end: position,
                            },
                        )
                    })
            })?;
        let args = usage.arguments_span?;
        let start = crate::source_text::byte_for_position(source, args.start)?;
        let cursor = crate::source_text::byte_for_position(source, position)?;
        let fields = source.get(start..cursor)?.strip_prefix('{')?;
        if fields.contains(['{', '}']) {
            return None;
        }
        let mut segments = fields.split(',').collect::<Vec<_>>();
        let prefix = segments.pop()?.trim_start();
        if !prefix
            .chars()
            .all(|c| c == '_' || c.is_ascii_alphanumeric())
        {
            return None;
        }
        let used = segments
            .into_iter()
            .filter_map(|segment| segment.split_once('=').map(|(name, _)| name.trim()))
            .collect::<BTreeSet<_>>();
        let contract = self.wire.keys.get(&usage.value)?;
        Some(
            contract
                .placeholders
                .iter()
                .filter(|name| name.starts_with(prefix) && !used.contains(name.as_str()))
                .map(|name| {
                    completion(
                        name.clone(),
                        CompletionKind::Field,
                        if contract.plural && name == "count" {
                            format!("numeric plural argument for `{}`", usage.value)
                        } else {
                            format!("argument for `{}`", usage.value)
                        },
                        if crate::is_valid_rename_identifier(name) {
                            format!("{name} = ")
                        } else {
                            format!(
                                "[{}] = ",
                                serde_json::to_string(name).expect("string serialization")
                            )
                        },
                        None,
                    )
                })
                .collect(),
        )
    }

    pub fn prepare_rename(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
        uses: &[LuauI18nUse],
    ) -> Option<SourceSpan> {
        let (key, span) = self.key_site(path, source, position, uses)?;
        self.renameable(&key).then_some(span)
    }

    fn renameable(&self, key: &str) -> bool {
        self.index.entries.contains_key(key)
            && !self.index.duplicate_keys.contains(key)
            && !self
                .config
                .catalogs
                .iter()
                .any(|catalog| self.index.ambiguous_translation(key, &catalog.locale))
            && !self.invalid_dialogue
            && self.dialogue_id_counts.get(key).copied().unwrap_or(0) <= 1
    }

    /// Callers first check the bounded relevant-module closure with the one
    /// upstream Frontend. Never perform partial edits from a stale subset.
    pub fn references(
        &self,
        key: &str,
        snapshot: &VfsSnapshot,
        uses: &BTreeMap<PathBuf, Vec<LuauI18nUse>>,
        declaration: bool,
    ) -> Option<Vec<crate::Reference>> {
        if self.dialogue_id_counts.get(key).copied().unwrap_or(0) > 1 {
            return Some(Vec::new());
        }
        let mut sites = if declaration {
            self.definition_sites(key)
        } else {
            Vec::new()
        };
        for (path, usages) in uses {
            let source = snapshot.source(path)?;
            for usage in usages
                .iter()
                .filter(|usage| usage.kind == LuauI18nUseKind::Key && usage.value == key)
            {
                sites.push((path.clone(), usage.authored(source)?.span));
            }
        }
        sites.sort_by_key(|(path, span)| {
            (
                path.clone(),
                span.start.line,
                span.start.column,
                span.end.line,
                span.end.column,
            )
        });
        sites.dedup();
        Some(
            sites
                .into_iter()
                .map(|(path, span)| crate::Reference {
                    path,
                    span,
                    kind: crate::ReferenceKind::TableField,
                })
                .collect(),
        )
    }

    pub fn rename(
        &self,
        key: &str,
        new_leaf: &str,
        snapshot: &VfsSnapshot,
        uses: &BTreeMap<PathBuf, Vec<LuauI18nUse>>,
    ) -> Option<crate::RenameEdit> {
        if !self.renameable(key) || !crate::is_valid_rename_identifier(new_leaf) {
            return None;
        }
        let new_key = Self::renamed_key(key, new_leaf);
        if new_key != key && self.index.entries.contains_key(&new_key) {
            return None;
        }
        let mut edits = Vec::new();
        let text = |path: &Path, span: SourceSpan| -> Option<&str> {
            let source = snapshot.source(path)?;
            source.get(
                crate::source_text::byte_for_position(source, span.start)?
                    ..crate::source_text::byte_for_position(source, span.end)?,
            )
        };
        let quoted = |old: &str, value: &str| {
            let quote = if old.starts_with('\'') { '\'' } else { '"' };
            let mut text = String::new();
            text.push(quote);
            for character in value.chars() {
                if character == quote || character == '\\' {
                    text.push('\\');
                    text.push(character);
                } else if (character as u32) < 32 || character == '\u{7f}' {
                    text.push_str(&format!("\\{:03}", character as u32));
                } else {
                    text.push(character);
                }
            }
            text.push(quote);
            text
        };
        for entry in self.index.entries.get(key)?.values() {
            let old = text(&entry.path, entry.span)?;
            edits.push(crate::TextEdit {
                path: entry.path.clone(),
                span: entry.span,
                new_text: if old.starts_with(['"', '\'', '[']) {
                    quoted(old, new_leaf)
                } else {
                    new_leaf.to_owned()
                },
            });
        }
        if let Some(source) = self.index.dialogue_sources.get(key) {
            edits.push(crate::TextEdit {
                path: source.path.clone(),
                span: source.span,
                new_text: new_key.clone(),
            });
        }
        for (path, usages) in uses {
            let source = snapshot.source(path)?;
            for usage in usages
                .iter()
                .filter(|usage| usage.kind == LuauI18nUseKind::Key && usage.value == key)
            {
                let span = usage.authored(source)?.span;
                edits.push(crate::TextEdit {
                    path: path.clone(),
                    span,
                    new_text: quoted(text(path, span)?, &new_key),
                });
            }
        }
        edits.sort_by_key(|edit| {
            (
                edit.path.clone(),
                edit.span.start.line,
                edit.span.start.column,
            )
        });
        edits.dedup();
        Some(crate::RenameEdit { edits })
    }

    fn renamed_key(key: &str, leaf: &str) -> String {
        key.rsplit_once('.')
            .map_or_else(|| leaf.to_owned(), |(parent, _)| format!("{parent}.{leaf}"))
    }

    /// The editor metadata is keyed by the same authored dialogue identity as
    /// the catalog and source refactoring. Preserve unrelated metadata.
    pub fn rename_dialogue_metadata(
        &self,
        key: &str,
        new_leaf: &str,
        source: &str,
    ) -> Result<Option<String>, String> {
        if !self.index.dialogue_sources.contains_key(key) {
            return Ok(None);
        }
        let new_key = Self::renamed_key(key, new_leaf);
        if new_key == key {
            return Ok(None);
        }
        let mut metadata: serde_json::Value = serde_json::from_str(source)
            .map_err(|error| format!("Invalid dialogue-localization.json: {error}"))?;
        if metadata
            .get("schemaVersion")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
        {
            return Err("Invalid dialogue-localization.json schema".into());
        }
        let mut changed = false;
        for name in ["associations", "reviewed"] {
            let Some(value) = metadata.get_mut(name) else {
                if name == "reviewed" {
                    continue;
                }
                return Err("Missing dialogue localization associations".into());
            };
            let records = value
                .as_object_mut()
                .ok_or("Invalid dialogue localization records")?;
            if records.contains_key(&new_key) {
                return Err(format!(
                    "Dialogue localization metadata already contains '{new_key}'"
                ));
            }
            if let Some(record) = records.remove(key) {
                records.insert(new_key.clone(), record);
                changed = true;
            }
        }
        if changed {
            Ok(Some(
                serde_json::to_string_pretty(&metadata).map_err(|error| error.to_string())? + "\n",
            ))
        } else {
            Ok(None)
        }
    }

    pub fn has_dialogue_source(&self, key: &str) -> bool {
        self.index.dialogue_sources.contains_key(key)
    }

    /// Literal and dynamic catalog entries reserve their identities even when
    /// the original dialogue source was removed or temporarily unavailable.
    pub fn catalog_keys(&self) -> impl Iterator<Item = &str> {
        self.index
            .entries
            .iter()
            .filter(|(_, entries)| !entries.is_empty())
            .map(|(key, _)| key.as_str())
    }

    pub fn missing_key_edit(
        &self,
        snapshot: &VfsSnapshot,
        source_root: &Path,
        key: &str,
    ) -> Option<crate::TextEdit> {
        if self.index.entries.contains_key(key)
            || self
                .index
                .ambiguous_translation(key, &self.config.fallback_locale)
        {
            return None;
        }
        let catalog = self
            .config
            .catalogs
            .iter()
            .find(|catalog| catalog.locale == self.config.fallback_locale)?;
        let path = normalize_path(source_root.join(&catalog.path));
        let source = snapshot.source(&path)?;
        let parsed = plain_catalog(&path, source)?;
        crate::i18n::missing_key_stub(&parsed, &self.config.fallback_locale, key)
    }
}

pub(crate) fn plain_catalog(path: &Path, source: &str) -> Option<ParsedSource> {
    // This is the existing restricted literal-table parser's data input,
    // not LuaCATS extraction and not the legacy project language checker.
    (source.len() <= 1_048_576)
        .then(|| crate::parse_raw_lua_source(path, source).ok())
        .flatten()
        .map(|raw| ParsedSource::with_docs(raw, crate::LuaDocParseResult::default()))
}

fn shape(value: &CatalogValue) -> LuauI18nShape {
    match value {
        CatalogValue::Text(_) | CatalogValue::Plural(_) => LuauI18nShape::Text,
        CatalogValue::Dialogue(_) => LuauI18nShape::Dialogue,
        CatalogValue::Dynamic => LuauI18nShape::Dynamic,
    }
}

fn make_wire(config: &I18nConfig, index: &CatalogIndex) -> Result<LuauI18nWire, String> {
    const MAX_KEYS: usize = 32_768;
    const MAX_PLACEHOLDERS: usize = 131_072;
    let mut wire = LuauI18nWire {
        locales: config
            .catalogs
            .iter()
            .map(|catalog| catalog.locale.clone())
            .collect(),
        keys: BTreeMap::new(),
    };
    let mut placeholders = 0;
    if index.entries.len() > MAX_KEYS {
        return Err("I18n catalog exceeds the project's static key qualification bound".into());
    }
    for (key, entries) in &index.entries {
        let fallback = entries.get(&config.fallback_locale);
        let guaranteed = fallback
            .map(|fallback| shape(&fallback.value))
            .filter(|shape_| entries.values().all(|entry| shape(&entry.value) == *shape_))
            .unwrap_or(LuauI18nShape::Dynamic);
        let placeholders_for_key = fallback
            .or_else(|| entries.values().next())
            .filter(|entry| !matches!(entry.value, CatalogValue::Dynamic))
            .map(|entry| entry.placeholders.clone())
            .unwrap_or_default();
        placeholders += placeholders_for_key.len();
        if key.is_empty()
            || key.len() > 4096
            || placeholders_for_key.len() > 128
            || placeholders > MAX_PLACEHOLDERS
            || placeholders_for_key.iter().any(|name| name.len() > 4096)
        {
            return Err(
                "I18n catalog exceeds the project's static key/placeholder qualification bound"
                    .into(),
            );
        }
        wire.keys.insert(
            key.clone(),
            LuauI18nKeyContract {
                shape: guaranteed,
                placeholders: placeholders_for_key,
                plural: entries
                    .values()
                    .any(|entry| matches!(entry.value, CatalogValue::Plural(_))),
            },
        );
    }
    Ok(wire)
}

#[derive(Clone, Debug)]
struct CatalogFile {
    locale: String,
    version: Option<VfsSourceVersion>,
    index: Arc<CatalogIndex>,
}

#[derive(Clone, Debug)]
struct DialogueFile {
    version: VfsSourceVersion,
    source: Option<Arc<crate::dialogue_asset::DialogueSource>>,
}

/// Retained per-project domain index. Only effective VFS source versions
/// whose catalog or authored dialogue bytes changed are parsed. Unrelated
/// .tua/.luau revisions perform neither catalog parsing nor model rebuilding.
#[derive(Debug, Default)]
pub struct LuauI18nCatalogCache {
    catalogs: BTreeMap<PathBuf, CatalogFile>,
    dialogues: BTreeMap<PathBuf, DialogueFile>,
    current: Option<Arc<LuauI18nCatalog>>,
    #[cfg(test)]
    parses: usize,
}

impl LuauI18nCatalogCache {
    pub fn synchronize(
        &mut self,
        snapshot: &VfsSnapshot,
        source_root: &Path,
        config: &I18nConfig,
        dialogue_paths: &[PathBuf],
    ) -> Result<Option<Arc<LuauI18nCatalog>>, String> {
        if !config.enabled {
            self.catalogs.clear();
            self.dialogues.clear();
            self.current = None;
            return Ok(None);
        }
        let catalog_paths = config
            .catalogs
            .iter()
            .map(|catalog| (normalize_path(source_root.join(&catalog.path)), catalog))
            .collect::<BTreeMap<_, _>>();
        let dialogue_paths = dialogue_paths
            .iter()
            .filter(|path| path.starts_with(source_root))
            .collect::<BTreeSet<_>>();
        let mut changed = self
            .current
            .as_ref()
            .is_none_or(|prior| prior.config != *config)
            || self.catalogs.len() != catalog_paths.len()
            || self.dialogues.len() != dialogue_paths.len();
        self.catalogs
            .retain(|path, _| catalog_paths.contains_key(path));
        self.dialogues
            .retain(|path, _| dialogue_paths.contains(path));
        for (path, catalog) in catalog_paths {
            let version = snapshot.source_version(&path);
            if self
                .catalogs
                .get(&path)
                .is_some_and(|prior| prior.version == version && prior.locale == catalog.locale)
            {
                continue;
            }
            changed = true;
            let mut index = CatalogIndex::default();
            let parsed = snapshot
                .source(&path)
                .and_then(|source| plain_catalog(&path, source));
            index.add_catalog(&catalog.locale, path.clone(), parsed.as_ref());
            #[cfg(test)]
            {
                self.parses += usize::from(version.is_some());
            }
            self.catalogs.insert(
                path,
                CatalogFile {
                    locale: catalog.locale.clone(),
                    version,
                    index: Arc::new(index),
                },
            );
        }
        for path in dialogue_paths {
            let Some(version) = snapshot.source_version(path) else {
                if self.dialogues.remove(path).is_some() {
                    changed = true;
                }
                continue;
            };
            if self
                .dialogues
                .get(path)
                .is_some_and(|prior| prior.version == version)
            {
                continue;
            }
            changed = true;
            let source = snapshot
                .source(path)
                .and_then(|source| crate::dialogue_asset::parse_dialogue_source(path, source).ok())
                .map(Arc::new);
            #[cfg(test)]
            {
                self.parses += 1;
            }
            self.dialogues
                .insert(path.clone(), DialogueFile { version, source });
        }
        if !changed {
            return Ok(self.current.clone());
        }

        let mut index = CatalogIndex::default();
        // Configuration validation guarantees one file per configured locale.
        // Preserve the original literal parser's same-file duplicate facts.
        for file in self.catalogs.values() {
            for (key, entries) in &file.index.entries {
                index.entries.entry(key.clone()).or_default().extend(
                    entries
                        .iter()
                        .map(|(locale, entry)| (locale.clone(), entry.clone())),
                );
            }
            index.diagnostics.extend(file.index.diagnostics.clone());
            index
                .duplicate_keys
                .extend(file.index.duplicate_keys.iter().cloned());
            index
                .ambiguous_namespaces
                .extend(file.index.ambiguous_namespaces.clone());
        }
        let mut dialogue_id_counts = BTreeMap::new();
        let mut invalid_dialogue = false;
        for (path, file) in &self.dialogues {
            if let Some(source) = &file.source {
                index.add_dialogue(path.clone(), source);
                for section in &source.sections {
                    for line in &section.lines {
                        for text in std::iter::once(&line.text).chain(line.choices.iter().flat_map(
                            |choice| std::iter::once(&choice.text).chain(choice.reason.iter()),
                        )) {
                            *dialogue_id_counts.entry(text.id.value.clone()).or_insert(0) += 1;
                        }
                    }
                }
            } else {
                invalid_dialogue = true;
            }
        }
        index.finish(config);
        index.check_dialogue_sources(config);
        let wire = make_wire(config, &index)?;
        // Retain identity for prose-only edits and for equal effective
        // contracts; the Rust session sends no native catalog delta.
        let wire = self
            .current
            .as_ref()
            .filter(|prior| *prior.wire == wire)
            .map(|prior| Arc::clone(&prior.wire))
            .unwrap_or_else(|| Arc::new(wire));
        let catalog = Arc::new(LuauI18nCatalog {
            config: config.clone(),
            index: Arc::new(index),
            dialogue_id_counts,
            invalid_dialogue,
            wire,
        });
        self.current = Some(Arc::clone(&catalog));
        Ok(Some(catalog))
    }
}

impl super::AnalysisHost {
    /// Source-only Localization Explorer uses the same per-project cache as
    /// native call contracts. Catalogs can also belong to a plain Lua project.
    pub fn luau_localization_catalog(
        &self,
        workspace: &crate::ProjectWorkspace,
    ) -> Result<Option<Arc<LuauI18nCatalog>>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        let snapshot = self.vfs.snapshot();
        let modules = self.module_path_index(&snapshot);
        self.luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".into()))?
            .entry(workspace.root().to_path_buf())
            .or_default()
            .localization_catalog(self.revision, &snapshot, workspace, &modules)
    }

    pub fn luau_translation_proposals(
        &self,
        workspace: &crate::ProjectWorkspace,
        changes: &[crate::TranslationChange],
    ) -> Result<Vec<crate::TranslationProposal>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        let catalog = self
            .luau_localization_catalog(workspace)?
            .ok_or_else(|| LuauError::InvalidInput("Localization is disabled".into()))?;
        catalog
            .translation_proposals(
                workspace.primary_source_root(),
                &self.vfs.snapshot(),
                changes,
            )
            .map_err(LuauError::InvalidInput)
    }

    pub fn luau_i18n_references(
        &self,
        analysis: &super::luau_project::LuauProjectAnalysis,
        workspace: &crate::ProjectWorkspace,
        key: &str,
        include_declaration: bool,
    ) -> Option<Vec<crate::Reference>> {
        let snapshot = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &snapshot)
            || analysis.analysis.status != super::luau_spike::LuauStatus::Checked
        {
            return None;
        }
        let mut references = analysis.i18n_catalog.as_ref()?.references(
            key,
            &snapshot,
            &analysis.analysis.i18n_uses,
            include_declaration,
        )?;
        references.retain(|item| item.path.starts_with(workspace.root()));
        Some(references)
    }

    pub fn luau_i18n_rename(
        &self,
        analysis: &super::luau_project::LuauProjectAnalysis,
        workspace: &crate::ProjectWorkspace,
        key: &str,
        new_name: &str,
    ) -> Option<crate::RenameEdit> {
        let snapshot = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &snapshot)
            || analysis.analysis.status != super::luau_spike::LuauStatus::Checked
        {
            return None;
        }
        let edit = analysis.i18n_catalog.as_ref()?.rename(
            key,
            new_name,
            &snapshot,
            &analysis.analysis.i18n_uses,
        )?;
        edit.edits
            .iter()
            .all(|item| item.path.starts_with(workspace.root()))
            .then_some(edit)
    }

    pub fn luau_i18n_quick_fixes(
        &self,
        analysis: &super::luau_project::LuauProjectAnalysis,
        workspace: &crate::ProjectWorkspace,
        selection: SourceSpan,
    ) -> Vec<crate::CodeAction> {
        let snapshot = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &snapshot) {
            return Vec::new();
        }
        let path = &analysis.analysis.entry;
        let (Some(catalog), Some(source), Some(uses)) = (
            analysis.i18n_catalog.as_ref(),
            snapshot.source(path),
            analysis.analysis.i18n_uses.get(path),
        ) else {
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        uses.iter()
            .filter_map(|usage| {
                let usage = usage.authored(source)?;
                let intersects = (usage.span.start.line, usage.span.start.column)
                    <= (selection.end.line, selection.end.column)
                    && (selection.start.line, selection.start.column)
                        <= (usage.span.end.line, usage.span.end.column);
                if usage.kind != LuauI18nUseKind::Key
                    || !intersects
                    || !seen.insert(usage.value.clone())
                {
                    return None;
                }
                let edit = catalog.missing_key_edit(
                    &snapshot,
                    workspace.primary_source_root(),
                    &usage.value,
                )?;
                if !edit.path.starts_with(workspace.root()) {
                    return None;
                }
                Some(crate::CodeAction {
                    title: format!("Add `{}` to fallback catalog", usage.value),
                    kind: crate::AssistKind::QuickFix,
                    edit: crate::AssistEdit {
                        changes: BTreeMap::from([(edit.path.clone(), vec![edit])]),
                        create_files: Vec::new(),
                    },
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{I18nCatalogConfig, VfsSourceKind, VirtualFileSystem};

    fn config() -> I18nConfig {
        I18nConfig {
            enabled: true,
            default_locale: "fr".into(),
            fallback_locale: "en".into(),
            catalogs: vec![
                I18nCatalogConfig {
                    locale: "en".into(),
                    path: "en.lua".into(),
                },
                I18nCatalogConfig {
                    locale: "fr".into(),
                    path: "fr.lua".into(),
                },
            ],
        }
    }

    #[test]
    fn catalog_prose_and_source_versions_are_independent_of_type_contracts() {
        let root = Path::new("/game/src");
        let en = root.join("en.lua");
        let fr = root.join("fr.lua");
        let main = root.join("main.luau");
        let mut vfs = VirtualFileSystem::new();
        let english = r#"return { en = { greeting = "Hi %{name}", lines = {"hello", "world"},
            coins = { one = "%{count} coin", other = "%{count} coins" },
            mixed = "text", computed = some_call() } }"#;
        let french = r#"return { fr = { greeting = "Bonjour %{name}", lines = {"salut"},
            mixed = {"ligne"} } }"#;
        vfs.set_disk_file(&en, english, VfsSourceKind::Lua);
        vfs.set_disk_file(&fr, french, VfsSourceKind::Lua);
        vfs.set_disk_file(&main, "return I18n.t(\"greeting\")\n", VfsSourceKind::Tua);
        let config = config();
        let mut cache = LuauI18nCatalogCache::default();
        let first = cache
            .synchronize(&vfs.snapshot(), root, &config, &[])
            .unwrap()
            .unwrap();
        assert_eq!(cache.parses, 2);
        assert_eq!(first.wire.keys["greeting"].shape, LuauI18nShape::Text);
        assert_eq!(first.wire.keys["lines"].shape, LuauI18nShape::Dialogue);
        assert_eq!(first.wire.keys["mixed"].shape, LuauI18nShape::Dynamic);
        assert_eq!(first.wire.keys["computed"].shape, LuauI18nShape::Dynamic);
        assert!(first.wire.keys["coins"].plural);
        assert_eq!(first.entry("greeting", Some("fr-CA")).unwrap().path, fr);
        assert_eq!(
            first.page("greeting", 0, 10).rows[0].cells[1]
                .preview
                .as_deref(),
            Some("Bonjour %{name}")
        );
        assert_eq!(first.definition_sites("greeting").len(), 2);

        vfs.set_disk_file(&main, "return 2\n", VfsSourceKind::Tua);
        let second = cache
            .synchronize(&vfs.snapshot(), root, &config, &[])
            .unwrap()
            .unwrap();
        assert_eq!(cache.parses, 2);
        assert!(Arc::ptr_eq(&first, &second));
        vfs.set_disk_file(
            &fr,
            french.replace("Bonjour", "Salut 😀"),
            VfsSourceKind::Lua,
        );
        let prose = cache
            .synchronize(&vfs.snapshot(), root, &config, &[])
            .unwrap()
            .unwrap();
        assert_eq!(cache.parses, 3);
        assert!(!Arc::ptr_eq(&second, &prose));
        assert!(Arc::ptr_eq(&first.wire, &prose.wire));

        vfs.set_disk_file(
            &en,
            english.replace("Hi %{name}", "Hi %{player}"),
            VfsSourceKind::Lua,
        );
        let edit = cache
            .synchronize(&vfs.snapshot(), root, &config, &[])
            .unwrap()
            .unwrap();
        assert_eq!(cache.parses, 4);
        assert!(!Arc::ptr_eq(&prose.wire, &edit.wire));
        assert!(edit.wire.keys["greeting"].placeholders.contains("player"));
        assert!(edit
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message.contains("placeholders")));
    }
}
