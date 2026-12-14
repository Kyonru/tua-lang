//! Exact upstream missing-type and checked type-only import contracts.
//! Candidate discovery/require resolution belongs to the shared project
//! model; native facts qualify actual exported TypeId identity.
use super::super::{
    transport, AuthoredLines, LuauBytePosition, LuauDiagnosticOrigin, LuauError, LuauProjectInput,
    LuauSnapshotStamp, LuauSpan,
};
use super::LuauCodeActionDiagnostic;
use crate::{Diagnostic, SourcePosition, SourceSpan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) const MAX_IMPORT_CANDIDATES: usize = 16;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct LuauImportCandidate {
    pub module: PathBuf,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauMissingType {
    pub name: String,
    pub diagnostic: LuauCodeActionDiagnostic,
    pub insertion: LuauBytePosition,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub existing: Vec<LuauImportNamespace>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct LuauImportNamespace {
    pub module: PathBuf,
    pub name: String,
    pub namespace: String,
}

impl LuauImportNamespace {
    pub(crate) fn qualified_name(&self) -> String {
        format!("{}.{}", self.namespace, self.name)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauTypeImportCompletionContext {
    pub prefix: String,
    pub replace: LuauSpan,
    pub insertion: LuauBytePosition,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub existing: Vec<LuauImportNamespace>,
    #[serde(default, rename = "existingIncomplete")]
    pub existing_incomplete: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauValueImportCompletionContext {
    pub prefix: String,
    pub replace: LuauSpan,
    pub insertion: LuauBytePosition,
    pub existing: Vec<LuauValueImport>,
    #[serde(default, rename = "existingIncomplete")]
    pub existing_incomplete: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauValueImport {
    #[serde(flatten)]
    pub origin: LuauImportNamespace,
    #[serde(rename = "type")]
    pub display_type: String,
    pub function: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<String>,
}

impl LuauValueImportCompletionContext {
    pub fn completions(&self) -> impl Iterator<Item = crate::Completion> + '_ {
        self.existing.iter().map(LuauValueImport::completion)
    }
}

impl LuauValueImport {
    pub(crate) fn completion(&self) -> crate::Completion {
        crate::Completion {
            label: self.origin.name.clone(),
            kind: if self.function {
                crate::CompletionKind::Function
            } else {
                crate::CompletionKind::Field
            },
            detail: Some(self.display_type.clone()),
            documentation: self.documentation.clone(),
            deprecation: None,
            insert_text: Some(self.origin.qualified_name()),
            filter_text: None,
            is_snippet: false,
            module_path: Some(self.origin.module.clone()),
            source_module: None,
            additional_text_edits: Vec::new(),
        }
    }
}

pub(super) fn validate_existing_type_imports(
    candidates: &[LuauImportNamespace],
    accepts_name: impl Fn(&str) -> bool,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
    allow_interface: bool,
) -> Result<(), LuauError> {
    if candidates.len() > MAX_IMPORT_CANDIDATES
        || candidates.iter().collect::<BTreeSet<_>>().len() != candidates.len()
        || candidates.iter().any(|candidate| {
            !identifier(&candidate.name)
                || !identifier(&candidate.namespace)
                || !accepts_name(&candidate.name)
                || candidate.module == input.entry
                || stamp.source_version(&candidate.module).is_none()
                || stamp.source_version(&candidate.module)
                    != input.snapshot.source_version(&candidate.module)
                || !allow_interface
                    && input
                        .source_overrides
                        .iter()
                        .any(|source| source.module == candidate.module)
        })
    {
        return Err(transport("Invalid native existing type namespace"));
    }
    Ok(())
}

pub(super) fn validate_type_import_completion_context(
    context: Option<&LuauTypeImportCompletionContext>,
    requested: bool,
    position: SourcePosition,
    source: &str,
) -> Result<(), LuauError> {
    let Some(context) = context else {
        return Ok(());
    };
    validate_import_completion_edit(
        &context.prefix,
        context.replace,
        context.insertion,
        requested,
        position,
        source,
    )
}

fn validate_import_completion_edit(
    prefix: &str,
    range: LuauSpan,
    insertion: LuauBytePosition,
    requested: bool,
    position: SourcePosition,
    source: &str,
) -> Result<(), LuauError> {
    let cursor = LuauBytePosition::from_source_position(source, position)
        .ok_or_else(|| transport("Invalid native import completion cursor"))?;
    let lines = AuthoredLines::new(source);
    let token = lines
        .0
        .get(range.start.0 as usize)
        .and_then(|line| line.get(range.start.1 as usize..range.end.1 as usize));
    if !requested
        || cursor.0 != range.start.0
        || range.start.0 != range.end.0
        || cursor <= range.start
        || cursor > range.end
        || insertion > range.start
        || lines.position(insertion).is_none()
        || prefix.len() < 2
        || token.is_none_or(|token| {
            !identifier(token)
                || token.get(..cursor.1.saturating_sub(range.start.1) as usize) != Some(prefix)
        })
    {
        return Err(transport("Invalid authored import completion context"));
    }
    Ok(())
}

pub(super) fn validate_value_import_context(
    context: &LuauValueImportCompletionContext,
    requested: bool,
    position: SourcePosition,
    source: &str,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    validate_import_completion_edit(
        &context.prefix,
        context.replace,
        context.insertion,
        requested,
        position,
        source,
    )?;
    if context.existing.is_empty() {
        return Ok(());
    }
    let origins = context
        .existing
        .iter()
        .map(|value| value.origin.clone())
        .collect::<Vec<_>>();
    validate_existing_type_imports(
        &origins,
        |name| name.starts_with(&context.prefix),
        input,
        stamp,
        true,
    )?;
    let targets = input
        .edges
        .iter()
        .filter(|edge| {
            edge.importer == input.entry
                && input
                    .settings
                    .runtime_require_edges
                    .contains(&(edge.importer.clone(), edge.literal.clone()))
        })
        .map(|edge| edge.target.as_path())
        .collect::<BTreeSet<_>>();
    if context.existing.iter().any(|value| {
        !valid_value_import_type(value) || !targets.contains(value.origin.module.as_path())
    }) {
        return Err(transport("Invalid checked runtime namespace completion"));
    }
    Ok(())
}

fn valid_value_import_type(value: &LuauValueImport) -> bool {
    !value.display_type.is_empty()
        && value.display_type.len() <= 8192
        && value.documentation.as_ref().is_none_or(|text| {
            !text.is_empty()
                && text.len() <= 65536
                && !text
                    .bytes()
                    .any(|byte| byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n'))
        })
}

fn identifier(name: &str) -> bool {
    let mut chars = name.bytes();
    name.len() <= 1024
        && chars
            .next()
            .is_some_and(|first| first == b'_' || first.is_ascii_alphabetic())
        && chars.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
}

pub(in crate::analysis::luau_spike::session) fn validate_value_export_candidates(
    names: &[String],
) -> Result<(), LuauError> {
    if names.len() > 256
        || names.iter().any(|name| !identifier(name))
        || names.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(transport("Invalid native value export candidate names"));
    }
    Ok(())
}

pub(super) fn valid_import_candidates(candidates: &[LuauImportCandidate]) -> bool {
    !candidates.is_empty()
        && candidates.len() <= MAX_IMPORT_CANDIDATES
        && candidates.iter().all(|candidate| {
            identifier(&candidate.name) && super::super::validate_path(&candidate.module).is_ok()
        })
        && candidates.iter().collect::<BTreeSet<_>>().len() == candidates.len()
}

pub(super) fn validate_type_import_contracts(
    contracts: &[LuauImportCandidate],
    requested: &[LuauImportCandidate],
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if !valid_import_candidates(requested)
        || contracts.len() > requested.len()
        || contracts.iter().collect::<BTreeSet<_>>().len() != contracts.len()
        || contracts.iter().any(|contract| {
            !requested.contains(contract)
                || contract.module == input.entry
                || stamp.source_version(&contract.module).is_none()
                || stamp.source_version(&contract.module)
                    != input.snapshot.source_version(&contract.module)
                || input
                    .source_overrides
                    .iter()
                    .any(|source| source.module == contract.module)
        })
    {
        return Err(transport("Invalid native type-only import identity"));
    }
    Ok(())
}

pub(super) fn validate_value_import_contracts(
    contracts: &[LuauValueImport],
    requested: &[LuauImportCandidate],
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if contracts.iter().any(|contract| {
        !identifier(&contract.origin.namespace) || !valid_value_import_type(contract)
    }) {
        return Err(transport("Invalid native runtime value import"));
    }
    let identities = contracts
        .iter()
        .map(|contract| LuauImportCandidate {
            module: contract.origin.module.clone(),
            name: contract.origin.name.clone(),
        })
        .collect::<Vec<_>>();
    validate_type_import_contracts(&identities, requested, input, stamp)
}

pub(super) fn validate_missing_types(
    missing: &[LuauMissingType],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    let lines = AuthoredLines::new(source);
    if missing.len() > 64 || (omission.is_some() && !missing.is_empty()) {
        return Err(transport("Invalid native missing-type fact count"));
    }
    for fact in missing {
        let diagnostic = &fact.diagnostic;
        if !identifier(&fact.name)
            || diagnostic.origin != LuauDiagnosticOrigin::Type
            || diagnostic.code.is_some()
            || diagnostic.message.is_empty()
            || diagnostic.message.len() > 8192
            || diagnostic.span.start >= diagnostic.span.end
            || diagnostic.span.start.0 != diagnostic.span.end.0
            || !lines.contains(diagnostic.span)
            || fact.insertion > diagnostic.span.start
            || !lines.contains(LuauSpan {
                start: fact.insertion,
                end: fact.insertion,
            })
            || lines
                .0
                .get(diagnostic.span.start.0 as usize)
                .and_then(|line| {
                    line.get(diagnostic.span.start.1 as usize..diagnostic.span.end.1 as usize)
                })
                != Some(fact.name.as_str())
        {
            return Err(transport(
                "Invalid native missing-type identity or insertion",
            ));
        }
    }
    Ok(())
}

impl LuauMissingType {
    /// Apply only a real active diagnostic at the requested editor range.
    /// Suppressed type errors cannot create an automatic import action.
    pub(crate) fn applies(
        &self,
        path: &Path,
        source: &str,
        selection: SourceSpan,
        diagnostics: &[Diagnostic],
    ) -> bool {
        let Some(reason) = self.diagnostic.span.to_source_span(source) else {
            return false;
        };
        let key = |position: crate::SourcePosition| (position.line, position.column);
        key(reason.start) <= key(selection.end)
            && key(selection.start) <= key(reason.end)
            && diagnostics.iter().any(|diagnostic| {
                diagnostic.file == path
                    && diagnostic.message == self.diagnostic.message
                    && (
                        diagnostic.line,
                        diagnostic.column,
                        diagnostic.end_line,
                        diagnostic.end_column,
                    ) == (
                        reason.start.line,
                        reason.start.column,
                        reason.end.line,
                        reason.end.column,
                    )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn luau_editor_missing_type_rejects_wrong_name_and_future_insertion() {
        let source = "--!strict\r\nlocal node: Node = {}\r\n";
        let mut fact: LuauMissingType = serde_json::from_value(serde_json::json!({
            "name":"Node","diagnostic":{"origin":"type","code":null,"message":"Unknown type 'Node'",
                "span":{"start":[1,12],"end":[1,16]}},"insertion":[1,0]
        }))
        .unwrap();
        assert!(validate_missing_types(&[fact.clone()], None, source).is_ok());
        fact.name = "Peer".into();
        assert!(validate_missing_types(&[fact.clone()], None, source).is_err());
        fact.name = "Node".into();
        fact.insertion = LuauBytePosition(1, 17);
        assert!(validate_missing_types(&[fact], None, source).is_err());
    }
}
