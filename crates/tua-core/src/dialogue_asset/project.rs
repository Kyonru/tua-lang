//! Project dialogue identities and cross-document routes, shared by analysis and editors.
use super::{flow, preview::DialoguePreview, DialogueName, DialogueSource};
use crate::{Diagnostic, DiagnosticCode, SourcePosition, SourceSpan};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Default)]
pub struct DialogueProject {
    pub documents: BTreeMap<PathBuf, Arc<DialogueSource>>,
    pub invalid: BTreeMap<PathBuf, Vec<Diagnostic>>,
    identities: BTreeMap<String, Vec<PathBuf>>,
}

impl DialogueProject {
    pub fn new(
        documents: BTreeMap<PathBuf, Arc<DialogueSource>>,
        invalid: BTreeMap<PathBuf, Vec<Diagnostic>>,
    ) -> Self {
        let mut identities = BTreeMap::<String, Vec<PathBuf>>::new();
        for (path, document) in &documents {
            if let Some(id) = &document.document_id {
                identities
                    .entry(id.value.clone())
                    .or_default()
                    .push(path.clone());
            }
        }
        Self {
            documents,
            invalid,
            identities,
        }
    }

    pub fn from_sources<'a>(sources: impl IntoIterator<Item = (&'a Path, &'a str)>) -> Self {
        let mut documents = BTreeMap::new();
        let mut invalid = BTreeMap::new();
        for (path, source) in sources {
            match super::parse_dialogue_source(path, source) {
                Ok(document) => {
                    documents.insert(path.to_path_buf(), Arc::new(document));
                }
                Err(errors) => {
                    invalid.insert(path.to_path_buf(), errors);
                }
            }
        }
        Self::new(documents, invalid)
    }

    /// A document's first section and explicit @entry labels form its public entry surface.
    pub fn entries(document: &DialogueSource) -> impl Iterator<Item = &DialogueName> {
        document
            .sections
            .iter()
            .filter(|section| {
                document
                    .sections
                    .first()
                    .is_some_and(|first| first.label == section.label)
                    || document
                        .external_entries
                        .iter()
                        .any(|entry| entry.value == section.label.value)
            })
            .map(|section| &section.label)
    }

    pub fn resolve<'a>(
        &'a self,
        path: &Path,
        target: &str,
    ) -> Result<(&'a Path, &'a DialogueName), String> {
        let Some((id, label)) = target.split_once('#') else {
            let (path, document) = self
                .documents
                .get_key_value(path)
                .ok_or_else(|| "Dialogue source is unavailable".to_owned())?;
            let section = document
                .sections
                .iter()
                .find(|section| section.label.value == target)
                .ok_or_else(|| format!("Unknown section `{target}`"))?;
            return Ok((path, &section.label));
        };
        let paths = self
            .identities
            .get(id)
            .ok_or_else(|| format!("Unknown dialogue document `{id}`"))?;
        let [destination] = paths.as_slice() else {
            return Err(format!("Ambiguous dialogue document `{id}`"));
        };
        let destination_document = &self.documents[destination];
        let source_document = self
            .documents
            .get(path)
            .ok_or_else(|| "Dialogue source is unavailable".to_owned())?;
        if !compatible(source_document, destination_document) {
            return Err(format!(
                "Dialogue `{id}` must share the same context, bindings, actions and events"
            ));
        }
        let entry = Self::entries(destination_document)
            .find(|entry| entry.value == label)
            .ok_or_else(|| {
                format!("Dialogue `{id}` has no public entry `{label}`; declare @entry {label}")
            })?;
        Ok((destination, entry))
    }

    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.unresolved_routes()
            .into_iter()
            .map(|(_, diagnostic)| diagnostic)
            .collect()
    }

    /// Keep the authored destination with each diagnostic so source proposals
    /// can distinguish pre-existing broken links from newly invalid targets.
    pub fn unresolved_routes(&self) -> Vec<(String, Diagnostic)> {
        let mut diagnostics = Vec::new();
        for (path, document) in &self.documents {
            for route in DialoguePreview::new(document.clone()).routes {
                if route.target.value.contains('#') {
                    if let Err(message) = self.resolve(path, &route.target.value) {
                        diagnostics.push((
                            route.target.value,
                            diagnostic(path, route.target.span, message),
                        ));
                    }
                }
            }
        }
        diagnostics
    }

    pub fn linked_documents(
        &self,
        path: &Path,
    ) -> Result<BTreeMap<String, PathBuf>, Vec<Diagnostic>> {
        let mut result = BTreeMap::new();
        let mut errors = Vec::new();
        if let Some(document) = self.documents.get(path) {
            for route in DialoguePreview::new(document.clone()).routes {
                let Some((id, _)) = route.target.value.split_once('#') else {
                    continue;
                };
                match self.resolve(path, &route.target.value) {
                    Ok((destination, _)) => {
                        result.insert(id.to_owned(), destination.to_path_buf());
                    }
                    Err(message) => errors.push(diagnostic(path, route.target.span, message)),
                }
            }
        }
        if errors.is_empty() {
            Ok(result)
        } else {
            Err(errors)
        }
    }

    pub fn preview(&self, path: &Path) -> Option<DialoguePreview> {
        self.documents.get(path).cloned().map(DialoguePreview::new)
    }

    /// Resolve the exact document-ID or section part of an authored route.
    pub fn symbol_at(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
    ) -> Option<ProjectSymbol> {
        let document = self.documents.get(path)?;
        if let Some(id) = &document.document_id {
            if contains(id.span, position) && self.identities.get(&id.value)?.len() == 1 {
                return Some(ProjectSymbol {
                    path: path.to_path_buf(),
                    label: None,
                    token: id.clone(),
                    definition: id.clone(),
                });
            }
        }
        let mut token = flow::name_at(source, position)?;
        let (destination, label) = self.resolve(path, &token.value).ok()?;
        if let Some((id, target)) = token.value.split_once('#') {
            let separator = token.span.start.column + id.len();
            if position.column <= separator {
                token.span.end.column = separator;
                token.value = id.to_owned();
                return Some(ProjectSymbol {
                    path: destination.to_path_buf(),
                    label: None,
                    token,
                    definition: self.documents[destination].document_id.clone()?,
                });
            }
            token.span.start.column = separator + 1;
            token.value = target.to_owned();
        }
        Some(ProjectSymbol {
            path: destination.to_path_buf(),
            label: Some(label.value.clone()),
            token,
            definition: label.clone(),
        })
    }

    pub fn references(&self, symbol: &ProjectSymbol) -> Vec<(PathBuf, DialogueName, bool)> {
        if let Some(label) = &symbol.label {
            return self
                .occurrences(&symbol.path, label)
                .into_iter()
                .map(|(path, mut name, declaration)| {
                    if let Some((id, target)) = name.value.split_once('#') {
                        name.span.start.column += id.len() + 1;
                        name.value = target.into();
                    }
                    (path.to_path_buf(), name, declaration)
                })
                .collect();
        }
        let Some(id) = &self.documents[&symbol.path].document_id else {
            return Vec::new();
        };
        let mut references = vec![(symbol.path.clone(), id.clone(), true)];
        for (path, document) in &self.documents {
            for route in DialoguePreview::new(document.clone()).routes {
                if let Some((target_id, _)) = route.target.value.split_once('#') {
                    if target_id == id.value {
                        let mut name = route.target.clone();
                        name.span.end.column = name.span.start.column + target_id.len();
                        name.value = target_id.into();
                        references.push((path.clone(), name, false));
                    }
                }
            }
        }
        references
    }

    pub fn rename(
        &self,
        symbol: &ProjectSymbol,
        replacement: &str,
    ) -> Option<Vec<crate::rename::TextEdit>> {
        if !self.invalid.is_empty() || !super::flow::valid_label(replacement) {
            return None;
        }
        if symbol.label.is_some() {
            if replacement != symbol.definition.value
                && self.documents[&symbol.path]
                    .sections
                    .iter()
                    .any(|section| section.label.value == replacement)
            {
                return None;
            }
        } else if replacement != symbol.definition.value
            && self.identities.contains_key(replacement)
        {
            return None;
        }
        Some(
            self.references(symbol)
                .into_iter()
                .map(|(path, name, _)| crate::rename::TextEdit {
                    path,
                    span: name.span,
                    new_text: replacement.to_owned(),
                })
                .collect(),
        )
    }

    /// Section labels referenced by a qualified route, including self-qualified routes.
    pub fn qualified_entry_references(&self, path: &Path) -> std::collections::BTreeSet<String> {
        let Some(id) = self
            .documents
            .get(path)
            .and_then(|document| document.document_id.as_ref())
        else {
            return Default::default();
        };
        if !self
            .identities
            .get(&id.value)
            .is_some_and(|paths| paths.as_slice() == [path])
        {
            return Default::default();
        }
        self.documents
            .values()
            .flat_map(|document| DialoguePreview::new(document.clone()).routes)
            .filter_map(|route| {
                let (target_id, label) = route.target.value.split_once('#')?;
                (target_id == id.value).then(|| label.to_owned())
            })
            .collect()
    }

    pub fn compatible_entries(&self, document: &DialogueSource) -> Vec<String> {
        if document.document_id.is_none() {
            return Vec::new();
        }
        self.identities
            .iter()
            .filter_map(|(id, paths)| {
                let [destination] = paths.as_slice() else {
                    return None;
                };
                let target = self.documents.get(destination)?;
                compatible(document, target).then_some((id, target))
            })
            .flat_map(|(id, target)| {
                Self::entries(target).map(move |entry| format!("{id}#{}", entry.value))
            })
            .collect()
    }

    pub fn target_completions(
        &self,
        path: &Path,
        source: &str,
        position: SourcePosition,
    ) -> Vec<String> {
        let Some(token) = flow::name_at(source, position) else {
            return Vec::new();
        };
        let line = source
            .lines()
            .nth(position.line.saturating_sub(1))
            .unwrap_or("")
            .trim_start();
        if line.starts_with('[') || line.starts_with("@entry ") {
            return Vec::new();
        }
        let prefix: String = token
            .value
            .chars()
            .take(position.column - token.span.start.column)
            .collect();
        // Recovery only substitutes the current route token with an existing local
        // label, so the same parser can establish the compatible contracts.
        let recovered;
        let document = if let Some(document) = self.documents.get(path) {
            document.as_ref()
        } else {
            let Some(label) = flow::labels(source).into_iter().next() else {
                return Vec::new();
            };
            let Some(start) = crate::source_text::byte_for_position(source, token.span.start)
            else {
                return Vec::new();
            };
            let Some(end) = crate::source_text::byte_for_position(source, token.span.end) else {
                return Vec::new();
            };
            let mut text = source.to_owned();
            text.replace_range(start..end, &label.value);
            let Ok(parsed) = super::parse_dialogue_source(path, &text) else {
                return Vec::new();
            };
            recovered = parsed;
            &recovered
        };
        self.compatible_entries(document)
            .into_iter()
            .filter(|target| target.starts_with(&prefix))
            .collect()
    }

    pub fn occurrences<'a>(
        &'a self,
        path: &Path,
        label: &str,
    ) -> Vec<(&'a Path, DialogueName, bool)> {
        let Some(document) = self.documents.get(path) else {
            return Vec::new();
        };
        let id = document.document_id.as_ref().map(|id| id.value.as_str());
        let mut references = Vec::new();
        for (candidate, document) in &self.documents {
            if candidate == path {
                references.extend(
                    document
                        .sections
                        .iter()
                        .filter(|section| section.label.value == label)
                        .map(|section| (candidate.as_path(), section.label.clone(), true)),
                );
                references.extend(
                    document
                        .external_entries
                        .iter()
                        .filter(|entry| entry.value == label)
                        .map(|entry| (candidate.as_path(), entry.clone(), false)),
                );
            }
            for route in DialoguePreview::new(document.clone()).routes {
                let matched =
                    if let Some((target_id, target_label)) = route.target.value.split_once('#') {
                        id == Some(target_id)
                            && target_label == label
                            && self
                                .identities
                                .get(target_id)
                                .is_some_and(|paths| paths.as_slice() == [path])
                    } else {
                        candidate == path && route.target.value == label
                    };
                if matched {
                    references.push((candidate, route.target, false));
                }
            }
        }
        references
            .sort_by_key(|(path, name, _)| (*path, name.span.start.line, name.span.start.column));
        references
    }
}

#[derive(Debug)]
pub struct ProjectSymbol {
    pub path: PathBuf,
    pub label: Option<String>,
    pub token: DialogueName,
    pub definition: DialogueName,
}

fn contains(span: SourceSpan, position: SourcePosition) -> bool {
    span.start.line == position.line
        && position.column >= span.start.column
        && position.column <= span.end.column
}

fn compatible(source: &DialogueSource, destination: &DialogueSource) -> bool {
    fn module(import: &Option<super::CharacterImport>) -> Option<&str> {
        import.as_ref().map(|import| import.module.value.as_str())
    }
    fn bindings(
        document: &DialogueSource,
    ) -> BTreeMap<&str, (&str, &Option<super::DialogueLiteral>)> {
        document
            .bindings
            .iter()
            .map(|binding| {
                (
                    binding.name.value.as_str(),
                    (binding.path.value.as_str(), &binding.fallback),
                )
            })
            .collect()
    }
    module(&source.context) == module(&destination.context)
        && module(&source.actions) == module(&destination.actions)
        && module(&source.events) == module(&destination.events)
        && bindings(source) == bindings(destination)
}

fn diagnostic(path: &Path, span: SourceSpan, message: String) -> Diagnostic {
    Diagnostic::error(path, span.start.line, span.start.column, message)
        .with_range(
            span.start.line,
            span.start.column,
            span.end.line,
            span.end.column,
        )
        .with_code(DiagnosticCode::DOMAIN_DIALOGUE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "@dialogue 1\n@document harbor\n[start]\n// @id harbor.hello\n: Hello\n// @id harbor.go\n-> Sail [target:light#arrival]\n";
    const SECOND: &str = "@dialogue 1\n@document light\n@entry arrival\n[start]\n// @id light.start\n: Closed (end)\n[arrival]\n// @id light.hello\n: Hello\n// @id light.return\n-> Return [target:harbor#start]\n";

    #[test]
    fn cross_file_targets_require_public_unique_compatible_documents() {
        let a = Path::new("harbor.tdialogue");
        let b = Path::new("light.tdialogue");
        let project = DialogueProject::from_sources([(a, FIRST), (b, SECOND)]);
        assert!(project.diagnostics().is_empty());
        assert_eq!(project.resolve(a, "light#arrival").unwrap().0, b);
        assert_eq!(project.resolve(b, "harbor#start").unwrap().0, a);
        assert_eq!(project.resolve(b, "start").unwrap().0, b);
        let missing = DialogueProject::from_sources([(a, FIRST)]);
        assert!(missing.diagnostics()[0]
            .message
            .contains("Unknown dialogue document"));
        let private = SECOND.replace("@entry arrival\n", "");
        let project = DialogueProject::from_sources([(a, FIRST), (b, &private)]);
        assert!(project.diagnostics()[0].message.contains("public entry"));
        let incompatible = SECOND.replace("@document light", "@document light\n@context \"story\"");
        let project = DialogueProject::from_sources([(a, FIRST), (b, &incompatible)]);
        assert!(project.diagnostics()[0].message.contains("same context"));
        let duplicate = Path::new("duplicate.tdialogue");
        let project = DialogueProject::from_sources([(a, FIRST), (b, SECOND), (duplicate, SECOND)]);
        assert!(project.diagnostics()[0]
            .message
            .contains("Ambiguous dialogue document"));
    }

    #[test]
    fn rename_targets_only_the_authored_identity_component() {
        let a = Path::new("harbor.tdialogue");
        let b = Path::new("light.tdialogue");
        let project = DialogueProject::from_sources([(a, FIRST), (b, SECOND)]);
        let route = project.preview(a).unwrap().routes[0].target.clone();
        let document = project.symbol_at(a, FIRST, route.span.start).unwrap();
        assert_eq!(document.token.value, "light");
        assert_eq!(project.rename(&document, "tower").unwrap().len(), 2);
        let label = project.symbol_at(a, FIRST, route.span.end).unwrap();
        assert_eq!(label.token.value, "arrival");
        assert_eq!(project.rename(&label, "welcome").unwrap().len(), 3);
        assert!(project.rename(&label, "start").is_none());
    }
}
