//! Source-owned recording and graph facts, shared by production exports.
use super::{preview::DialogueRouteKind, project::DialogueProject, DialogueText};
use crate::analysis::luau_i18n::LuauI18nCatalog;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionRow {
    pub id: String,
    pub document_id: Option<String>,
    pub path: String,
    pub line: usize,
    pub section: String,
    pub kind: &'static str,
    pub speaker: Option<String>,
    pub expression: Option<String>,
    pub source: String,
    pub plain_template: String,
    pub voice: Option<Value>,
    pub translations: BTreeMap<String, Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionNode {
    pub id: String,
    pub path: String,
    pub section: String,
    pub kind: &'static str,
    pub external: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionEdge {
    pub from: String,
    pub to: String,
    pub kind: &'static str,
    pub label: String,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DialogueProduction {
    pub locales: Vec<String>,
    pub rows: Vec<ProductionRow>,
    pub nodes: Vec<ProductionNode>,
    pub edges: Vec<ProductionEdge>,
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn section_id(path: &str, label: &str) -> String {
    format!("{path}#{label}")
}

fn template(text: &DialogueText) -> &str {
    text.rich
        .as_ref()
        .map_or(&text.value, |rich| rich.source.as_str())
}

impl DialogueProject {
    pub fn production(
        &self,
        root: &Path,
        selected: Option<&Path>,
        locale: Option<&str>,
        catalog: Option<&LuauI18nCatalog>,
    ) -> Result<DialogueProduction, String> {
        if selected.is_some_and(|path| !self.documents.contains_key(path))
            || (selected.is_none() && !self.invalid.is_empty())
        {
            return Err("Fix invalid dialogue scripts before exporting".into());
        }
        let mut locales = catalog.map_or_else(Vec::new, LuauI18nCatalog::locales);
        if let Some(locale) = locale {
            if !locales.iter().any(|candidate| candidate == locale) {
                return Err(format!("Unknown export locale: {locale}"));
            }
            locales.retain(|candidate| candidate == locale);
        }
        let mut ids = BTreeSet::new();
        let mut result = DialogueProduction {
            locales,
            rows: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        let mut external = BTreeMap::new();
        let selected_paths: BTreeSet<&PathBuf> = self
            .documents
            .keys()
            .filter(|path| selected.is_none_or(|selected| selected == path.as_path()))
            .collect();
        for (path, document) in &self.documents {
            let path_string = relative(root, path);
            for section in &document.sections {
                let include = selected_paths.contains(path);
                if include {
                    result.nodes.push(ProductionNode {
                        id: section_id(&path_string, &section.label.value),
                        path: path_string.clone(),
                        section: section.label.value.clone(),
                        kind: if section.wait.is_some() {
                            "wait"
                        } else if section.branch.is_some() {
                            "branch"
                        } else if section.action.is_some() {
                            "action"
                        } else {
                            "dialogue"
                        },
                        external: false,
                    });
                }
                for line in &section.lines {
                    for (text, kind) in std::iter::once((&line.text, "line")).chain(
                        line.choices.iter().flat_map(|choice| {
                            std::iter::once((&choice.text, "choice"))
                                .chain(choice.reason.iter().map(|reason| (reason, "reason")))
                        }),
                    ) {
                        if !ids.insert(text.id.value.clone()) {
                            return Err(format!("Duplicate dialogue text ID: {}", text.id.value));
                        }
                        if !include {
                            continue;
                        }
                        let translations = result
                            .locales
                            .iter()
                            .map(|locale| {
                                (
                                    locale.clone(),
                                    catalog.map_or(Value::Null, |catalog| {
                                        catalog.production_translation(&text.id.value, locale)
                                    }),
                                )
                            })
                            .collect();
                        result.rows.push(ProductionRow {
                            id: text.id.value.clone(),
                            document_id: document.document_id.as_ref().map(|id| id.value.clone()),
                            path: path_string.clone(),
                            line: text.id.span.start.line,
                            section: section.label.value.clone(),
                            kind,
                            speaker: if kind == "line" {
                                line.speaker.as_ref().map(|speaker| speaker.value.clone())
                            } else {
                                None
                            },
                            expression: if kind == "line" {
                                line.expression
                                    .as_ref()
                                    .map(|expression| expression.value.clone())
                            } else {
                                None
                            },
                            source: template(text).to_owned(),
                            plain_template: text.value.clone(),
                            voice: if kind == "line" {
                                line.voice.clone()
                            } else {
                                None
                            },
                            translations,
                        });
                    }
                }
            }
            if !selected_paths.contains(path) {
                continue;
            }
            let preview = self.preview(path).expect("indexed document");
            for route in preview.routes {
                let section = &document.sections[route.section];
                let from = section_id(&path_string, &section.label.value);
                let (kind, label) = match route.kind {
                    DialogueRouteKind::Choice { line, choice } => {
                        let text = &section.lines[line].choices[choice].text;
                        let localized = locale
                            .and_then(|locale| {
                                catalog.map(|catalog| {
                                    catalog.production_translation(&text.id.value, locale)
                                })
                            })
                            .and_then(|value| {
                                value
                                    .get("value")
                                    .and_then(|value| {
                                        value
                                            .as_str()
                                            .or_else(|| value.get("other").and_then(Value::as_str))
                                    })
                                    .map(str::to_owned)
                            });
                        ("choice", localized.unwrap_or_else(|| text.value.clone()))
                    }
                    DialogueRouteKind::Fallback { .. } => {
                        ("fallback", "No available choices".into())
                    }
                    DialogueRouteKind::Wait => ("wait", "After wait".into()),
                    DialogueRouteKind::BranchTrue => ("branchTrue", "Condition true".into()),
                    DialogueRouteKind::BranchFalse => ("branchFalse", "Condition false".into()),
                    DialogueRouteKind::ActionSuccess => ("actionSuccess", "Action succeeds".into()),
                    DialogueRouteKind::ActionFailure => ("actionFailure", "Action fails".into()),
                };
                let (to, error) = match self.resolve(path, &route.target.value) {
                    Ok((target, label)) => {
                        let target_path = relative(root, target);
                        let id = section_id(&target_path, &label.value);
                        if !selected_paths.contains(&target.to_path_buf()) {
                            external.entry(id.clone()).or_insert(ProductionNode {
                                id: id.clone(),
                                path: target_path,
                                section: label.value.clone(),
                                kind: "external",
                                external: true,
                            });
                        }
                        (id, None)
                    }
                    Err(error) => {
                        let id = format!("unresolved:{path_string}#{}", route.target.value);
                        external.entry(id.clone()).or_insert(ProductionNode {
                            id: id.clone(),
                            path: path_string.clone(),
                            section: route.target.value.clone(),
                            kind: "unresolved",
                            external: true,
                        });
                        (id, Some(error))
                    }
                };
                result.edges.push(ProductionEdge {
                    from,
                    to,
                    kind,
                    label,
                    error,
                });
            }
        }
        result.nodes.extend(external.into_values());
        if result.rows.len() > 8192 || result.nodes.len() > 2048 || result.edges.len() > 8192 {
            return Err(
                "Production export exceeds project limits; select one dialogue file".into(),
            );
        }
        Ok(result)
    }
}
