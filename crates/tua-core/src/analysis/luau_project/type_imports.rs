//! Resolve project import candidates from cached source facts. The retained
//! frontend checks each candidate's exported type or runtime value before
//! it can become an editor edit.
use super::{
    LuauHostModules, LuauRequireOrigin, LuauResolvedRequire, ModulePathIndex, ResolvedRevision,
};
use crate::analysis::luau_definitions::qualified_game_runtime_modules;
use crate::analysis::luau_spike::{
    LuauCancellation, LuauDocumentSymbolKind, LuauError, LuauImportCandidate, LuauMissingType,
    LuauRequireScan, LuauRequireScanStatus, LuauSymbolsStatus, LuauTypeImportCompletionContext,
    LuauValueImport, LuauValueImportCompletionContext, MAX_IMPORT_CANDIDATES,
};
use crate::{
    AssistEdit, AssistKind, CodeAction, Completion, CompletionKind, ProjectWorkspace, SourceSpan,
    TextEdit,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(in crate::analysis) struct ImportTarget {
    pub candidate: LuauImportCandidate,
    literal: String,
    canonical_key: String,
}

#[derive(Clone, Copy)]
pub(in crate::analysis) enum ImportSelection<'a> {
    TypeNames(&'a BTreeSet<String>),
    TypePrefix(&'a str),
    ValuePrefix(&'a str),
}

impl ImportSelection<'_> {
    fn matches(&self, name: &str) -> bool {
        match self {
            Self::TypeNames(names) => names.contains(name),
            Self::TypePrefix(prefix) | Self::ValuePrefix(prefix) => name.starts_with(prefix),
        }
    }
}

pub(in crate::analysis) struct ImportTargets {
    pub candidates: Vec<ImportTarget>,
    pub incomplete: bool,
}

fn cancelled(cancellation: Option<&LuauCancellation>) -> Result<(), LuauError> {
    if cancellation.is_some_and(LuauCancellation::is_cancelled) {
        Err(LuauError::Cancelled)
    } else {
        Ok(())
    }
}

// New require edges (even erased ones) must not introduce an upstream
// circular require. The current resolved graph already owns this information.
fn reverse_dependents(entry: &Path, requires: &[LuauResolvedRequire]) -> BTreeSet<PathBuf> {
    let mut callers = BTreeMap::<&Path, Vec<&Path>>::new();
    for edge in requires {
        if edge.origin == LuauRequireOrigin::Authored {
            callers
                .entry(edge.module.analysis_path.as_path())
                .or_default()
                .push(edge.importer.as_path());
        }
    }
    let mut dependent = BTreeSet::new();
    let mut pending = vec![entry];
    while let Some(path) = pending.pop() {
        if dependent.insert(path.to_path_buf()) {
            pending.extend(callers.get(path).into_iter().flatten().copied());
        }
    }
    dependent
}

#[allow(clippy::too_many_arguments)]
pub(super) fn candidate_targets(
    entry: &Path,
    requested: ImportSelection<'_>,
    scans: &BTreeMap<PathBuf, LuauRequireScan>,
    resolved: &ResolvedRevision,
    workspace: &ProjectWorkspace,
    modules: &ModulePathIndex,
    host: &LuauHostModules,
    cancellation: Option<&LuauCancellation>,
) -> Result<ImportTargets, LuauError> {
    let dependent = reverse_dependents(entry, &resolved.requires);
    let runtime = matches!(requested, ImportSelection::ValuePrefix(_));
    let already_imported = resolved
        .requires
        .iter()
        .filter(|edge| {
            edge.importer == entry && edge.origin == LuauRequireOrigin::Authored && !edge.type_only
        })
        .map(|edge| edge.module.analysis_path.as_path())
        .collect::<BTreeSet<_>>();
    let game_keys = qualified_game_runtime_modules(workspace.config())
        .into_iter()
        .filter(|module| module.explicit_qualified)
        .map(|module| module.canonical_runtime_key)
        .collect::<BTreeSet<_>>();
    let mut result = Vec::new();
    let mut incomplete = false;
    for (module, scan) in scans {
        cancelled(cancellation)?;
        if dependent.contains(module)
            || !workspace.source_classification(module).is_typed()
            || resolved
                .overrides
                .iter()
                .any(|source| source.module == *module)
            || scan.status != LuauRequireScanStatus::Checked
            || runtime
                && (!module.starts_with(workspace.root())
                    || already_imported.contains(module.as_path()))
            || !runtime && scan.symbols_status != Some(LuauSymbolsStatus::Checked)
        {
            continue;
        }
        let names: BTreeSet<&str> = if runtime {
            incomplete |= scan.value_export_candidates_incomplete;
            scan.value_export_candidates
                .iter()
                .filter(|name| requested.matches(name))
                .map(String::as_str)
                .collect()
        } else {
            scan.symbols
                .iter()
                .filter(|symbol| {
                    symbol.kind == LuauDocumentSymbolKind::TypeAlias
                        && requested.matches(&symbol.name)
                })
                .map(|symbol| symbol.name.as_str())
                .collect()
        };
        if names.is_empty() {
            continue;
        }
        // Reuse the shared source-path spelling helper, then prove the
        // literal through the actual adopted resolver with overlays and
        // module ambiguity checks. Prefer local relative spellings.
        let mut spellings = Vec::new();
        spellings.extend(workspace.import_specifier_for_path(entry, module));
        spellings.extend(workspace.module_name_for_path(module));
        spellings.extend(
            resolved
                .declarations
                .iter()
                .filter_map(|(key, paths)| paths.contains(module).then_some(key.clone())),
        );
        let candidate = spellings.into_iter().find_map(|literal| {
            let target = modules
                .resolve_luau_requirement_with_declarations(
                    entry,
                    &literal,
                    &workspace.config().extension,
                    workspace.require_path_separator(),
                    None,
                    &resolved.declarations,
                )
                .ok()?;
            (target.analysis_path == *module
                && (!runtime
                    || target.runtime_path.as_ref().is_some_and(|path| {
                        path.starts_with(workspace.root())
                            && workspace.source_classification(path).has_runtime_module()
                    }))
                && !host.modules.contains_key(&literal)
                && !host.modules.contains_key(&target.canonical_runtime_key)
                && !game_keys.contains(literal.as_str())
                && !game_keys.contains(target.canonical_runtime_key.as_str()))
            .then_some((literal, target.canonical_runtime_key))
        });
        let Some((literal, canonical_key)) = candidate else {
            continue;
        };
        for name in names {
            if result.len() >= MAX_IMPORT_CANDIDATES {
                if !matches!(requested, ImportSelection::TypeNames(_)) {
                    return Ok(ImportTargets {
                        candidates: result,
                        incomplete: true,
                    });
                }
                return Err(LuauError::InvalidInput(
                    "Too many possible type-import contracts; narrow the code action selection"
                        .into(),
                ));
            }
            result.push(ImportTarget {
                candidate: LuauImportCandidate {
                    module: module.clone(),
                    name: name.to_owned(),
                },
                literal: literal.clone(),
                canonical_key: canonical_key.clone(),
            });
        }
    }
    Ok(ImportTargets {
        candidates: result,
        incomplete,
    })
}

pub(super) fn lua_string(text: &str) -> String {
    let mut result = String::from("\"");
    for chr in text.chars() {
        match chr {
            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            chr if chr.is_ascii_control() => result.push_str(&format!("\\{:03}", chr as u32)),
            chr => result.push(chr),
        }
    }
    result.push('"');
    result
}

fn newline(source: &str) -> &'static str {
    if source
        .split_once('\n')
        .is_some_and(|(first, _)| first.ends_with('\r'))
    {
        "\r\n"
    } else {
        "\n"
    }
}

fn alias_edit(
    entry: &Path,
    target: &ImportTarget,
    source: &str,
    insertion: crate::SourcePosition,
) -> TextEdit {
    let newline = newline(source);
    let name = &target.candidate.name;
    let literal = lua_string(&target.literal);
    let key = lua_string(name);
    TextEdit {
        path: entry.to_path_buf(),
        span: SourceSpan {
            start: insertion,
            end: insertion,
        },
        new_text: format!("type {name} = index<typeof(require({literal})), {key}>{newline}"),
    }
}

pub(in crate::analysis) fn completions(
    entry: &Path,
    source: &str,
    context: &LuauTypeImportCompletionContext,
    targets: &[ImportTarget],
    contracts: &[LuauImportCandidate],
) -> Vec<Completion> {
    let Some(insertion) = context.insertion.to_source_position(source) else {
        return Vec::new();
    };
    let mut completions = context
        .existing
        .iter()
        .map(|import| Completion {
            label: import.name.clone(),
            kind: CompletionKind::TypeAlias,
            detail: Some(format!("Use {}", import.qualified_name())),
            documentation: None,
            deprecation: None,
            insert_text: Some(import.qualified_name()),
            filter_text: None,
            is_snippet: false,
            module_path: Some(import.module.clone()),
            source_module: None,
            additional_text_edits: Vec::new(),
        })
        .collect::<Vec<_>>();
    completions.extend(
        targets
            .iter()
            .filter(|target| contracts.contains(&target.candidate))
            .filter(|target| {
                !context.existing.iter().any(|existing| {
                    existing.module == target.candidate.module
                        && existing.name == target.candidate.name
                })
            })
            .map(|target| Completion {
                label: target.candidate.name.clone(),
                kind: CompletionKind::TypeAlias,
                detail: Some(format!("Import type from {}", target.literal)),
                documentation: None,
                deprecation: None,
                insert_text: Some(target.candidate.name.clone()),
                filter_text: None,
                is_snippet: false,
                module_path: Some(target.candidate.module.clone()),
                source_module: Some(target.literal.clone()),
                additional_text_edits: vec![alias_edit(entry, target, source, insertion)],
            }),
    );
    completions
}

pub(in crate::analysis) fn value_completions(
    entry: &Path,
    source: &str,
    context: &LuauValueImportCompletionContext,
    targets: &[ImportTarget],
    contracts: &[LuauValueImport],
) -> Vec<Completion> {
    let Some(insertion) = context.insertion.to_source_position(source) else {
        return Vec::new();
    };
    let mut completions = context.completions().collect::<Vec<_>>();
    for target in targets {
        let Some(contract) = contracts.iter().find(|contract| {
            contract.origin.module == target.candidate.module
                && contract.origin.name == target.candidate.name
        }) else {
            continue;
        };
        let alias = &contract.origin.namespace;
        let literal = lua_string(&target.literal);
        let newline = newline(source);
        let mut completion = contract.completion();
        completion.detail = Some(format!(
            "auto import from {}: {}",
            target.canonical_key, contract.display_type
        ));
        completion.source_module = Some(target.canonical_key.clone());
        completion.additional_text_edits.push(TextEdit {
            path: entry.to_path_buf(),
            span: SourceSpan {
                start: insertion,
                end: insertion,
            },
            new_text: format!("local {alias} = require({literal}){newline}"),
        });
        completions.push(completion);
    }
    completions
}

pub(in crate::analysis) fn compose(
    entry: &Path,
    source: &str,
    missing: &[&LuauMissingType],
    targets: &[ImportTarget],
    contracts: &[LuauImportCandidate],
) -> Vec<CodeAction> {
    let mut actions = missing
        .iter()
        .filter_map(|fact| Some((fact.diagnostic.span.to_source_span(source)?, &fact.existing)))
        .flat_map(|(span, existing)| {
            existing.iter().map(move |import| CodeAction {
                title: format!("Use type '{}'", import.qualified_name()),
                kind: AssistKind::QuickFix,
                edit: AssistEdit {
                    changes: BTreeMap::from([(
                        entry.to_path_buf(),
                        vec![TextEdit {
                            path: entry.to_path_buf(),
                            span,
                            new_text: import.qualified_name(),
                        }],
                    )]),
                    create_files: Vec::new(),
                },
            })
        })
        .collect::<Vec<_>>();
    actions.extend(
        targets
            .iter()
            .filter(|target| contracts.contains(&target.candidate))
            .filter_map(|target| {
                let fact = missing.iter().find(|fact| {
                    fact.name == target.candidate.name
                        && !fact
                            .existing
                            .iter()
                            .any(|import| import.module == target.candidate.module)
                })?;
                let position = fact.insertion.to_source_position(source)?;
                let name = &fact.name;
                Some(CodeAction {
                    title: format!("Import type '{name}' from {}", target.literal),
                    kind: AssistKind::QuickFix,
                    edit: AssistEdit {
                        changes: BTreeMap::from([(
                            entry.to_path_buf(),
                            vec![alias_edit(entry, target, source, position)],
                        )]),
                        create_files: Vec::new(),
                    },
                })
            }),
    );
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn luau_type_import_edit_is_erased_standard_syntax_preserves_crlf() {
        let source = "--!strict\r\nlocal node: Node = {}\r\n";
        let missing: LuauMissingType = serde_json::from_value(serde_json::json!({
            "name":"Node","diagnostic":{"origin":"type","code":null,"message":"Unknown type 'Node'",
                "span":{"start":[1,12],"end":[1,16]}},"insertion":[1,0]
        }))
        .unwrap();
        let candidate = LuauImportCandidate {
            module: "src/types.d.tua".into(),
            name: "Node".into(),
        };
        let targets = [ImportTarget {
            candidate: candidate.clone(),
            literal: "./my types".into(),
            canonical_key: "my types".into(),
        }];
        assert!(compose(
            Path::new("src/main.tua"),
            source,
            &[&missing],
            &targets,
            &[]
        )
        .is_empty());
        let actions = compose(
            Path::new("src/main.tua"),
            source,
            &[&missing],
            &targets,
            &[candidate],
        );
        let edit = &actions[0].edit.changes[Path::new("src/main.tua")][0];
        assert_eq!(
            edit.new_text,
            "type Node = index<typeof(require(\"./my types\")), \"Node\">\r\n"
        );
        assert_eq!(edit.span.start.line, 2);
        assert_eq!(edit.span.start.column, 1);
    }
}
