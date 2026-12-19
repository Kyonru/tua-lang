//! Dialogue source defaults share the catalog index, but are not guaranteed I18n.t values.
use super::*;

impl CatalogIndex {
    pub(crate) fn add_dialogue(
        &mut self,
        path: PathBuf,
        source: &crate::dialogue_asset::DialogueSource,
    ) {
        for section in &source.sections {
            for line in &section.lines {
                for (text, kind) in std::iter::once((&line.text, "line")).chain(
                    line.choices.iter().flat_map(|choice| {
                        std::iter::once((&choice.text, "choice"))
                            .chain(choice.reason.iter().map(|reason| (reason, "reason")))
                    }),
                ) {
                    self.dialogue_details
                        .entry(text.id.value.clone())
                        .or_insert_with(|| DialogueLocalizationDetails {
                            document_id: source.document_id.as_ref().map(|id| id.value.clone()),
                            section: section.label.value.clone(),
                            kind,
                            speaker: line.speaker.as_ref().map(|speaker| speaker.value.clone()),
                            expression: line
                                .expression
                                .as_ref()
                                .map(|expression| expression.value.clone()),
                            voice: if kind == "line" {
                                line.voice.clone()
                            } else {
                                None
                            },
                        });
                    let template = text.rich.as_ref().map_or(&text.value, |rich| &rich.source);
                    if let Some(rich) = &text.rich {
                        self.rich_dialogue.insert(text.id.value.clone(), rich.kind);
                    }
                    self.entries.entry(text.id.value.clone()).or_default();
                    self.dialogue_sources
                        .entry(text.id.value.clone())
                        .or_insert_with(|| CatalogEntry {
                            key: text.id.value.clone(),
                            locale: String::new(),
                            path: path.clone(),
                            span: text.id.span,
                            value: CatalogValue::Text(template.clone()),
                            placeholders: dialogue_placeholders(&text.value).unwrap_or_default(),
                        });
                }
            }
        }
    }

    pub(crate) fn check_dialogue_sources(&mut self, config: &I18nConfig) {
        for (key, source) in &self.dialogue_sources {
            let entries = &self.entries[key];
            for catalog in &config.catalogs {
                let Some(entry) = entries.get(&catalog.locale) else {
                    self.diagnostics.entry(source.path.clone()).or_default().push(
                        Diagnostic::new(&source.path, source.span.start.line, source.span.start.column,
                            DiagnosticSeverity::Warning, format!("dialogue text `{key}` has no exact `{}` translation; locale/source fallback applies", catalog.locale))
                            .with_code(DiagnosticCode::DOMAIN_I18N));
                    continue;
                };
                let check = |text: &str| {
                    if let Some(kind) = self.rich_dialogue.get(key) {
                        match crate::dialogue_asset::rich_text::parse(text, *kind) {
                            Ok(template) => {
                                check_text(&template.plain_template, &source.placeholders)
                            }
                            Err(error) => Some(format!(
                                "has invalid rich markup at template bytes {}..{}: {}",
                                error.range.start + 1,
                                error.range.end,
                                error.message
                            )),
                        }
                    } else {
                        check_text(text, &source.placeholders)
                    }
                };
                let invalid = match &entry.value {
                    CatalogValue::Dialogue(_) => {
                        Some("must be scalar text or plural forms, not an array".to_owned())
                    }
                    CatalogValue::Dynamic => None,
                    CatalogValue::Text(text) => check(text),
                    CatalogValue::Plural(forms) => forms.values().find_map(|text| check(text)),
                };
                if let Some(message) = invalid {
                    self.diagnostics
                        .entry(entry.path.clone())
                        .or_default()
                        .push(
                            Diagnostic::error(
                                &entry.path,
                                entry.span.start.line,
                                entry.span.start.column,
                                format!("dialogue text `{key}` {message}"),
                            )
                            .with_code(DiagnosticCode::DOMAIN_I18N),
                        );
                }
                if entry.locale == config.default_locale
                    && matches!(&entry.value, CatalogValue::Text(text) if source.value != CatalogValue::Text(text.clone()))
                {
                    self.diagnostics.entry(entry.path.clone()).or_default().push(
                        Diagnostic::new(&entry.path, entry.span.start.line, entry.span.start.column, DiagnosticSeverity::Warning,
                            format!("dialogue source drift for `{key}`: default-locale text differs from authored prose; review without overwriting translator edits"))
                            .with_code(DiagnosticCode::DOMAIN_I18N));
                }
            }
        }
    }
}

pub(crate) fn dialogue_placeholders(text: &str) -> Result<BTreeSet<String>, String> {
    let mut names = BTreeSet::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            continue;
        }
        match chars.peek() {
            Some('%') => {
                chars.next();
            }
            Some('{') => {
                chars.next();
                let mut name = String::new();
                let mut closed = false;
                for ch in chars.by_ref() {
                    if ch == '}' {
                        closed = true;
                        break;
                    }
                    name.push(ch);
                }
                let name = name.trim();
                if !closed
                    || name.is_empty()
                    || !name.chars().enumerate().all(|(i, ch)| {
                        ch == '_' || ch.is_ascii_alphabetic() || (i > 0 && ch.is_ascii_digit())
                    })
                {
                    return Err("invalid named dialogue placeholder; expected `%{name}`".into());
                }
                names.insert(name.to_owned());
            }
            _ => {}
        }
    }
    Ok(names)
}

fn check_text(text: &str, expected: &BTreeSet<String>) -> Option<String> {
    match dialogue_placeholders(text) {
        Err(message) => Some(message),
        Ok(actual) if &actual != expected => Some(format!(
            "placeholder mismatch: source {expected:?}, translation {actual:?}"
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::I18nCatalogConfig;

    #[test]
    fn dialogue_percent_escaping_and_each_plural_form_are_checked() {
        let expected = BTreeSet::from(["name".to_owned()]);
        assert_eq!(
            dialogue_placeholders("%%%{name} %%{literal}").unwrap(),
            expected
        );
        assert!(check_text("Hello %{name}", &expected).is_none());
        assert!(check_text("Hello", &expected).is_some());
        assert!(check_text("%{broken", &expected).is_some());
        let mut index = CatalogIndex::default();
        let scene = crate::dialogue_asset::parse_dialogue_source(
            "scene.tdialogue",
            "@dialogue 1\n[s]\n// @id hello\n: %%%{name} (end)\n",
        )
        .unwrap();
        index.add_dialogue("scene.tdialogue".into(), &scene);
        let en =
            crate::parse_lua_source("en.lua", "return { en = { hello = '%%%{name}' } }").unwrap();
        let fr =
            crate::parse_lua_source("fr.lua", "return { fr = { hello = '%{name}' } }").unwrap();
        index.add_catalog("en", "en.lua".into(), Some(&en));
        index.add_catalog("fr", "fr.lua".into(), Some(&fr));
        let config = I18nConfig {
            enabled: true,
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
            ..I18nConfig::default()
        };
        index.finish(&config);
        index.check_dialogue_sources(&config);
        assert!(!index
            .diagnostics
            .values()
            .flatten()
            .any(|d| d.severity == DiagnosticSeverity::Error));
    }
}

#[cfg(test)]
mod rich_catalog_tests {}
