//! Bounded project selection and source edits for standard erased type imports.
//! A cached upstream parse-only symbol is merely an index candidate. Only a
//! checked TypeId identity returned by the native authority qualifies action.
use super::{
    LuauHostModules, LuauRequireOrigin, LuauResolvedRequire, ModulePathIndex, ResolvedRevision,
};
use crate::analysis::luau_definitions::qualified_game_runtime_modules;
use crate::analysis::luau_spike::{
    LuauCancellation, LuauDocumentSymbolKind, LuauError, LuauMissingType, LuauRequireScan,
    LuauRequireScanStatus, LuauSymbolsStatus, LuauTypeImportCandidate,
    LuauTypeImportCompletionContext, MAX_TYPE_IMPORT_CANDIDATES,
};
use crate::{
    AssistEdit, AssistKind, CodeAction, Completion, CompletionKind, ProjectWorkspace, SourceSpan,
    TextEdit,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(in crate::analysis) struct TypeImportTarget {
    pub candidate: LuauTypeImportCandidate,
    literal: String,
}

#[derive(Clone, Copy)]
pub(in crate::analysis) enum TypeImportSelection<'a> {
    Names(&'a BTreeSet<String>),
    Prefix(&'a str),
}

impl TypeImportSelection<'_> {
    fn matches(&self, name: &str) -> bool {
        match self {
            Self::Names(names) => names.contains(name),
            Self::Prefix(prefix) => name.starts_with(prefix),
        }
    }
}

pub(in crate::analysis) struct TypeImportTargets {
    pub candidates: Vec<TypeImportTarget>,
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
    requested: TypeImportSelection<'_>,
    scans: &BTreeMap<PathBuf, LuauRequireScan>,
    resolved: &ResolvedRevision,
    workspace: &ProjectWorkspace,
    modules: &ModulePathIndex,
    host: &LuauHostModules,
    cancellation: Option<&LuauCancellation>,
) -> Result<TypeImportTargets, LuauError> {
    let dependent = reverse_dependents(entry, &resolved.requires);
    let game_keys = qualified_game_runtime_modules(workspace.config())
        .into_iter()
        .filter(|module| module.explicit_qualified)
        .map(|module| module.canonical_runtime_key)
        .collect::<BTreeSet<_>>();
    let mut result = Vec::new();
    for (module, scan) in scans {
        cancelled(cancellation)?;
        if dependent.contains(module)
            || !workspace.source_classification(module).is_typed()
            || resolved
                .overrides
                .iter()
                .any(|source| source.module == *module)
            || scan.status != LuauRequireScanStatus::Checked
            || scan.symbols_status != Some(LuauSymbolsStatus::Checked)
        {
            continue;
        }
        let names = scan
            .symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == LuauDocumentSymbolKind::TypeAlias && requested.matches(&symbol.name)
            })
            .map(|symbol| symbol.name.clone())
            .collect::<BTreeSet<_>>();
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
        let literal = spellings.into_iter().find(|literal| {
            modules
                .resolve_luau_requirement_with_declarations(
                    entry,
                    literal,
                    &workspace.config().extension,
                    workspace.require_path_separator(),
                    None,
                    &resolved.declarations,
                )
                .is_ok_and(|target| {
                    target.analysis_path == *module
                        && !host.modules.contains_key(literal)
                        && !host.modules.contains_key(&target.canonical_runtime_key)
                        && !game_keys.contains(literal.as_str())
                        && !game_keys.contains(target.canonical_runtime_key.as_str())
                })
        });
        let Some(literal) = literal else {
            continue;
        };
        for name in names {
            if result.len() >= MAX_TYPE_IMPORT_CANDIDATES {
                if matches!(requested, TypeImportSelection::Prefix(_)) {
                    return Ok(TypeImportTargets {
                        candidates: result,
                        incomplete: true,
                    });
                }
                return Err(LuauError::InvalidInput(
                    "Too many possible type-import contracts; narrow the code action selection"
                        .into(),
                ));
            }
            result.push(TypeImportTarget {
                candidate: LuauTypeImportCandidate {
                    module: module.clone(),
                    name,
                },
                literal: literal.clone(),
            });
        }
    }
    Ok(TypeImportTargets {
        candidates: result,
        incomplete: false,
    })
}

fn lua_string(text: &str) -> String {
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

fn alias_edit(
    entry: &Path,
    target: &TypeImportTarget,
    source: &str,
    insertion: crate::SourcePosition,
) -> TextEdit {
    let newline = if source
        .split_once('\n')
        .is_some_and(|(first, _)| first.ends_with('\r'))
    {
        "\r\n"
    } else {
        "\n"
    };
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
    targets: &[TypeImportTarget],
    contracts: &[LuauTypeImportCandidate],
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

pub(in crate::analysis) fn compose(
    entry: &Path,
    source: &str,
    missing: &[&LuauMissingType],
    targets: &[TypeImportTarget],
    contracts: &[LuauTypeImportCandidate],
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
        let candidate = LuauTypeImportCandidate {
            module: "src/types.d.tua".into(),
            name: "Node".into(),
        };
        let targets = [TypeImportTarget {
            candidate: candidate.clone(),
            literal: "./my types".into(),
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
