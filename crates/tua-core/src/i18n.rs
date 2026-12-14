use crate::ast_utils::string_literal_runtime_bytes;
use crate::{
    Diagnostic, DiagnosticCode, DiagnosticSeverity, I18nConfig, ParsedSource, SourcePosition,
    SourceSpan,
};
use full_moon::ast::{Expression, Field, LastStmt, TableConstructor};
use full_moon::node::Node;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(crate) const MODULE_NAME: &str = "I18n";
pub(crate) const RUNTIME_MODULE: &str = "tuai18n";
pub fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuai18n.lua")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CatalogValue {
    Text(String),
    Dialogue(Vec<String>),
    Plural(BTreeMap<String, String>),
    Dynamic,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CatalogEntry {
    pub locale: String,
    pub key: String,
    pub path: PathBuf,
    pub span: SourceSpan,
    pub value: CatalogValue,
    pub placeholders: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CatalogIndex {
    pub entries: BTreeMap<String, BTreeMap<String, CatalogEntry>>,
    pub diagnostics: BTreeMap<PathBuf, Vec<Diagnostic>>,
    pub duplicate_keys: BTreeSet<String>,
    pub dialogue_sources: BTreeMap<String, CatalogEntry>,
    pub rich_dialogue: BTreeMap<String, crate::dialogue_asset::rich_text::FieldKind>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalizationCell {
    pub locale: String,
    pub status: &'static str,
    pub preview: Option<String>,
    pub forms: Vec<(String, String)>,
    pub placeholders: Vec<String>,
    pub path: Option<PathBuf>,
    pub span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalizationRow {
    pub key: String,
    pub source: Option<LocalizationCell>,
    pub cells: Vec<LocalizationCell>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalizationPage {
    pub enabled: bool,
    pub locales: Vec<String>,
    pub total: usize,
    pub rows: Vec<LocalizationRow>,
}

mod dialogue;
pub(crate) use dialogue::dialogue_placeholders;

impl CatalogIndex {
    pub(crate) fn page(
        &self,
        config: &crate::I18nConfig,
        search: &str,
        offset: usize,
        limit: usize,
    ) -> crate::LocalizationPage {
        if !config.enabled {
            return crate::LocalizationPage {
                enabled: false,
                locales: Vec::new(),
                total: 0,
                rows: Vec::new(),
            };
        }
        let locales = config
            .catalogs
            .iter()
            .map(|catalog| catalog.locale.clone())
            .collect::<Vec<_>>();
        let search = search
            .trim()
            .chars()
            .take(100)
            .collect::<String>()
            .to_lowercase();
        let matching = self
            .entries
            .iter()
            .filter(|(key, _)| key.to_lowercase().contains(&search))
            .collect::<Vec<_>>();
        let total = matching.len();
        let rows = matching
            .into_iter()
            .skip(offset)
            .take(limit.min(200))
            .map(|(key, entries)| {
                let cells = locales
                    .iter()
                    .map(|locale| {
                        let exact = entries.get(locale);
                        let resolved = self.resolved_entry(key, locale, &config.fallback_locale);
                        let status = match (exact, resolved) {
                            (Some(entry), _)
                                if matches!(entry.value, crate::i18n::CatalogValue::Dynamic) =>
                            {
                                "dynamic"
                            }
                            (Some(_), _) => "translated",
                            (None, Some(entry))
                                if matches!(entry.value, crate::i18n::CatalogValue::Dynamic) =>
                            {
                                "dynamic"
                            }
                            (None, Some(_)) => "fallback",
                            (None, None) => "missing",
                        };
                        let (preview, forms) = match resolved.map(|entry| &entry.value) {
                            Some(crate::i18n::CatalogValue::Text(value)) => {
                                (Some(value.clone()), Vec::new())
                            }
                            Some(crate::i18n::CatalogValue::Dialogue(lines)) => {
                                (Some(format!("{} dialogue lines", lines.len())), Vec::new())
                            }
                            Some(crate::i18n::CatalogValue::Plural(forms)) => (
                                None,
                                forms
                                    .iter()
                                    .map(|(name, text)| (name.clone(), text.clone()))
                                    .collect(),
                            ),
                            _ => (None, Vec::new()),
                        };
                        crate::LocalizationCell {
                            locale: locale.clone(),
                            status,
                            preview,
                            forms,
                            placeholders: resolved.map_or_else(Vec::new, |entry| {
                                entry.placeholders.iter().cloned().collect()
                            }),
                            path: resolved.map(|entry| entry.path.clone()),
                            span: resolved.map(|entry| entry.span),
                        }
                    })
                    .collect();
                crate::LocalizationRow {
                    key: key.clone(),
                    source: self
                        .dialogue_sources
                        .get(key)
                        .map(|source| crate::LocalizationCell {
                            locale: "source".into(),
                            status: "source",
                            preview: match &source.value {
                                crate::i18n::CatalogValue::Text(text) => Some(text.clone()),
                                _ => None,
                            },
                            forms: Vec::new(),
                            placeholders: source.placeholders.iter().cloned().collect(),
                            path: Some(source.path.clone()),
                            span: Some(source.span),
                        }),
                    cells,
                }
            })
            .collect();
        crate::LocalizationPage {
            enabled: true,
            locales,
            total,
            rows,
        }
    }

    /// Return only result types that are safe for every configured locale.
    /// Dynamic or mixed-shape entries keep the public gradual return type.
    pub(crate) fn add_catalog(
        &mut self,
        locale: &str,
        path: PathBuf,
        parsed: Option<&ParsedSource>,
    ) {
        let Some(parsed) = parsed else {
            self.diagnostics.entry(path.clone()).or_default().push(
                Diagnostic::error(
                    &path,
                    1,
                    1,
                    "configured i18n catalog is missing or cannot be parsed",
                )
                .with_code(DiagnosticCode::DOMAIN_I18N),
            );
            return;
        };
        if parsed.source.len() > 1_048_576 {
            self.diagnostics.entry(path.clone()).or_default().push(
                Diagnostic::error(
                    &path,
                    1,
                    1,
                    "i18n catalog exceeds the 1 MiB static-index limit",
                )
                .with_code(DiagnosticCode::DOMAIN_I18N),
            );
            return;
        }
        let Some(LastStmt::Return(statement)) = parsed.ast.nodes().last_stmt() else {
            self.bad_shape(&path, "i18n catalog must return a literal table");
            return;
        };
        let Some(Expression::TableConstructor(root)) = statement.returns().iter().next() else {
            self.bad_shape(&path, "i18n catalog must return a literal table");
            return;
        };
        let mut found_root = false;
        for field in root.fields().iter() {
            let Some((name, _, value)) = field_key(field) else {
                continue;
            };
            if name == locale {
                found_root = true;
                if let Expression::TableConstructor(table) = value {
                    self.walk_table(locale, &path, "", table, 0);
                } else {
                    self.bad_shape(&path, "i18n locale root must be a literal table");
                }
            }
        }
        if !found_root {
            self.bad_shape(&path, format!("i18n catalog root must contain `{locale}`"));
        }
    }

    fn bad_shape(&mut self, path: &PathBuf, message: impl Into<String>) {
        self.diagnostics
            .entry(path.clone())
            .or_default()
            .push(Diagnostic::error(path, 1, 1, message).with_code(DiagnosticCode::DOMAIN_I18N));
    }

    fn walk_table(
        &mut self,
        locale: &str,
        path: &PathBuf,
        prefix: &str,
        table: &TableConstructor,
        depth: usize,
    ) {
        if depth >= 16 || self.entries.len() >= 32_768 {
            let diagnostics = self.diagnostics.entry(path.clone()).or_default();
            if !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("static-index limit"))
            {
                diagnostics.push(Diagnostic::new(path, 1, 1, DiagnosticSeverity::Warning,
                    "i18n catalog reached the static-index limit; remaining entries are available only at game runtime")
                    .with_code(DiagnosticCode::DOMAIN_I18N));
            }
            return;
        }
        for field in table.fields().iter() {
            let Some((name, span, value)) = field_key(field) else {
                continue;
            };
            if name == "_formats" {
                continue;
            }
            let key = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}.{name}")
            };
            match value {
                Expression::TableConstructor(child) if plural_table(child) => {
                    let mut forms = BTreeMap::new();
                    let mut all_literal = true;
                    let mut has_other = false;
                    for form in child.fields().iter() {
                        if let Some((category, _, value)) = field_key(form) {
                            has_other |= category == "other";
                            if let Expression::String(text) = value {
                                if let Some(text) = string_value(text) {
                                    forms.insert(category, text);
                                    continue;
                                }
                            }
                            all_literal = false;
                        }
                    }
                    if !has_other {
                        self.diagnostics.entry(path.clone()).or_default().push(
                            Diagnostic::error(
                                path,
                                span.start.line,
                                span.start.column,
                                format!("plural key `{key}` needs an `other` form"),
                            )
                            .with_code(DiagnosticCode::DOMAIN_I18N),
                        );
                    }
                    self.add_entry(
                        locale,
                        path,
                        key,
                        span,
                        if all_literal && has_other {
                            CatalogValue::Plural(forms)
                        } else {
                            CatalogValue::Dynamic
                        },
                    );
                }
                Expression::TableConstructor(child) if dialogue_table(child) => {
                    let values = child
                        .fields()
                        .iter()
                        .map(|field| match field {
                            Field::NoKey(Expression::String(text)) => string_value(text),
                            _ => None,
                        })
                        .collect::<Option<Vec<_>>>();
                    self.add_entry(
                        locale,
                        path,
                        key,
                        span,
                        values.map_or(CatalogValue::Dynamic, CatalogValue::Dialogue),
                    );
                }
                Expression::TableConstructor(child) if child.fields().is_empty() => {
                    self.add_entry(locale, path, key, span, CatalogValue::Dynamic);
                }
                Expression::TableConstructor(child) => {
                    self.walk_table(locale, path, &key, child, depth + 1)
                }
                Expression::String(text) => self.add_entry(
                    locale,
                    path,
                    key,
                    span,
                    string_value(text)
                        .map(CatalogValue::Text)
                        .unwrap_or(CatalogValue::Dynamic),
                ),
                _ => self.add_entry(locale, path, key, span, CatalogValue::Dynamic),
            }
        }
    }

    fn add_entry(
        &mut self,
        locale: &str,
        path: &PathBuf,
        key: String,
        span: SourceSpan,
        value: CatalogValue,
    ) {
        let placeholders = match &value {
            CatalogValue::Text(text) => placeholders(text),
            CatalogValue::Dialogue(lines) => {
                lines.iter().flat_map(|line| placeholders(line)).collect()
            }
            CatalogValue::Plural(forms) => forms
                .values()
                .flat_map(|text| placeholders(text))
                .chain(["count".to_owned()])
                .collect(),
            CatalogValue::Dynamic => BTreeSet::new(),
        };
        let entry = CatalogEntry {
            locale: locale.to_owned(),
            key: key.clone(),
            path: path.clone(),
            span,
            value,
            placeholders,
        };
        if self
            .entries
            .entry(key.clone())
            .or_default()
            .insert(locale.to_owned(), entry)
            .is_some()
        {
            self.duplicate_keys.insert(key.clone());
            self.diagnostics.entry(path.clone()).or_default().push(
                Diagnostic::error(
                    path,
                    span.start.line,
                    span.start.column,
                    format!("duplicate i18n key `{key}`"),
                )
                .with_code(DiagnosticCode::DOMAIN_I18N),
            );
        }
    }

    pub(crate) fn finish(&mut self, config: &I18nConfig) {
        let fallback_locale = &config.fallback_locale;
        let mut missing_by_locale = BTreeMap::<String, usize>::new();
        for (key, by_locale) in &self.entries {
            let Some(fallback) = by_locale.get(fallback_locale) else {
                if let Some(entry) = by_locale.values().next() {
                    self.diagnostics.entry(entry.path.clone()).or_default().push(
                        Diagnostic::new(&entry.path, entry.span.start.line, entry.span.start.column,
                            if self.dialogue_sources.contains_key(key) { DiagnosticSeverity::Warning } else { DiagnosticSeverity::Error },
                            format!("i18n key `{key}` is missing from fallback locale `{fallback_locale}`"))
                            .with_code(DiagnosticCode::DOMAIN_I18N),
                    );
                }
                continue;
            };
            for entry in by_locale.values() {
                if entry.locale != *fallback_locale
                    && !self.dialogue_sources.contains_key(key)
                    && entry.placeholders != fallback.placeholders
                    && !matches!(entry.value, CatalogValue::Dynamic)
                    && !matches!(fallback.value, CatalogValue::Dynamic)
                {
                    self.diagnostics.entry(entry.path.clone()).or_default().push(
                        Diagnostic::error(&entry.path, entry.span.start.line, entry.span.start.column,
                            format!("i18n key `{key}` uses placeholders {:?}; fallback `{fallback_locale}` uses {:?}", entry.placeholders, fallback.placeholders))
                            .with_code(DiagnosticCode::DOMAIN_I18N),
                    );
                }
            }
            for catalog in &config.catalogs {
                if catalog.locale != *fallback_locale && !by_locale.contains_key(&catalog.locale) {
                    *missing_by_locale.entry(catalog.locale.clone()).or_default() += 1;
                }
            }
        }
        for catalog in &config.catalogs {
            let Some(missing) = missing_by_locale.get(&catalog.locale) else {
                continue;
            };
            let path = self
                .entries
                .values()
                .filter_map(|entries| entries.get(&catalog.locale))
                .next()
                .map(|entry| entry.path.clone());
            if let Some(path) = path {
                self.diagnostics.entry(path.clone()).or_default().push(
                    Diagnostic::new(
                        &path,
                        1,
                        1,
                        DiagnosticSeverity::Warning,
                        format!(
                            "i18n catalog `{}` is missing {missing} key{} from fallback `{fallback_locale}`; open the Localization Explorer for details",
                            catalog.locale,
                            if *missing == 1 { "" } else { "s" }
                        ),
                    )
                    .with_code(DiagnosticCode::DOMAIN_I18N),
                );
            }
        }
    }

    pub(crate) fn resolved_entry(
        &self,
        key: &str,
        selected: &str,
        fallback: &str,
    ) -> Option<&CatalogEntry> {
        let by_locale = self.entries.get(key)?;
        fn ancestor<'a>(
            entries: &'a BTreeMap<String, CatalogEntry>,
            locale: &str,
        ) -> Option<&'a CatalogEntry> {
            let mut candidate = locale;
            loop {
                if let Some(entry) = entries.get(candidate) {
                    return Some(entry);
                }
                candidate = candidate.rsplit_once('-')?.0;
            }
        }
        ancestor(by_locale, selected).or_else(|| ancestor(by_locale, fallback))
    }

    pub(crate) fn entry_at(
        &self,
        path: &std::path::Path,
        position: SourcePosition,
    ) -> Option<&CatalogEntry> {
        self.entries
            .values()
            .flat_map(BTreeMap::values)
            .find(|entry| entry.path == path && contains(entry.span, position))
    }
}

/// Prepare a stub only when every parent table already exists literally in
/// the configured fallback catalog. Dynamic parents or missing paths are not
/// safe destinations for an automatic edit.
pub(crate) fn missing_key_stub(
    parsed: &ParsedSource,
    fallback_locale: &str,
    key: &str,
) -> Option<crate::TextEdit> {
    let segments = key.split('.').collect::<Vec<_>>();
    if segments.is_empty()
        || !segments
            .iter()
            .all(|part| crate::is_valid_rename_identifier(part))
    {
        return None;
    }
    let LastStmt::Return(statement) = parsed.ast.nodes().last_stmt()? else {
        return None;
    };
    let Expression::TableConstructor(root_table) = statement.returns().iter().next()? else {
        return None;
    };
    let mut table = root_table;
    for segment in
        std::iter::once(fallback_locale).chain(segments.iter().copied().take(segments.len() - 1))
    {
        let value = table.fields().iter().find_map(|field| {
            let (name, _, value) = field_key(field)?;
            (name == segment).then_some(value)
        })?;
        let Expression::TableConstructor(next) = value else {
            return None;
        };
        table = next;
    }
    let leaf = segments.last()?;
    if table
        .fields()
        .iter()
        .any(|field| field_key(field).is_some_and(|(name, _, _)| name == *leaf))
    {
        return None;
    }
    let (_, end) = table.range()?;
    let end = SourcePosition::from_full_moon(end);
    let closing = crate::source_text::byte_for_position(&parsed.source, end)?.checked_sub(1)?;
    (parsed.source.as_bytes().get(closing) == Some(&b'}')).then_some(())?;
    let previous = parsed.source[..closing]
        .trim_end()
        .as_bytes()
        .last()
        .copied();
    let separator = if matches!(previous, Some(b'{' | b',' | b';')) {
        ""
    } else {
        ","
    };
    let position = crate::source_text::SourcePositionIndex::new(&parsed.source).position(closing);
    Some(crate::TextEdit {
        path: parsed.path.clone(),
        span: SourceSpan {
            start: position,
            end: position,
        },
        new_text: format!("{separator} {leaf} = \"TODO\" "),
    })
}

fn contains(span: SourceSpan, position: SourcePosition) -> bool {
    (span.start.line, span.start.column) <= (position.line, position.column)
        && (position.line, position.column) <= (span.end.line, span.end.column)
}

fn field_key(field: &Field) -> Option<(String, SourceSpan, &Expression)> {
    match field {
        Field::NameKey { key, value, .. } => {
            let (start, end) = key.range()?;
            Some((
                key.token().to_string().trim().to_owned(),
                SourceSpan::from_range(start, end),
                value,
            ))
        }
        Field::ExpressionKey { key, value, .. } => {
            let Expression::String(text) = key.as_ref() else {
                return None;
            };
            let (start, end) = text.range()?;
            Some((
                string_value(text)?,
                SourceSpan::from_range(start, end),
                value,
            ))
        }
        _ => None,
    }
}

fn string_value(token: &full_moon::tokenizer::TokenReference) -> Option<String> {
    String::from_utf8(string_literal_runtime_bytes(token)?).ok()
}

fn plural_table(table: &TableConstructor) -> bool {
    let mut any = false;
    for field in table.fields().iter() {
        let Some((name, _, _)) = field_key(field) else {
            return false;
        };
        if !matches!(
            name.as_str(),
            "zero" | "one" | "two" | "few" | "many" | "other"
        ) {
            return false;
        }
        any = true;
    }
    any
}

fn dialogue_table(table: &TableConstructor) -> bool {
    !table.fields().is_empty()
        && table
            .fields()
            .iter()
            .all(|field| matches!(field, Field::NoKey(_)))
}

pub(crate) fn placeholders(text: &str) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    for marker in ["%{", "%<"] {
        let mut rest = text;
        while let Some(start) = rest.find(marker) {
            let after = &rest[start + marker.len()..];
            let end_char = if marker == "%{" { '}' } else { '>' };
            let Some(end) = after.find(end_char) else {
                break;
            };
            if start == 0 || !rest[..start].ends_with('%') {
                let name = after[..end].trim();
                if !name.is_empty() {
                    result.insert(name.to_owned());
                }
            }
            rest = &after[end + 1..];
        }
    }
    result
}
