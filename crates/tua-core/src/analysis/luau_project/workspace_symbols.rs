//! Parse-only workspace symbol search over the shared upstream source scans.
//! LuaCATS interface projections contribute only their actual authored origins;
//! generated scaffolding is not a workspace declaration.

use crate::analysis::luau_luacats::LuaCatsOriginKind;
use crate::analysis::luau_sources::SourcePlan;
use crate::analysis::luau_spike::{
    AuthoredLines, LuauCancellation, LuauDocumentSymbol, LuauDocumentSymbolKind, LuauError,
    LuauRequireScan, LuauSymbolsStatus,
};
use crate::source_text::SourcePositionIndex;
use crate::workspace_symbol::{symbol_name_score, symbol_score};
use crate::{
    ProjectWorkspace, SourcePosition, SourceSpan, VfsSnapshot, WorkspaceSymbol, WorkspaceSymbolKind,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_WORKSPACE_RESULTS: usize = 8192;

struct Search<'a> {
    query: &'a str,
    matches: Vec<(usize, WorkspaceSymbol)>,
    cancellation: Option<&'a LuauCancellation>,
}

impl Search<'_> {
    fn cancelled(&self) -> Result<(), LuauError> {
        if self
            .cancellation
            .is_some_and(LuauCancellation::is_cancelled)
        {
            Err(LuauError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn add(&mut self, symbol: WorkspaceSymbol) -> Result<(), LuauError> {
        if let Some(score) = symbol_score(&symbol, self.query) {
            self.add_scored(score, symbol)?;
        }
        Ok(())
    }

    fn add_scored(&mut self, score: usize, symbol: WorkspaceSymbol) -> Result<(), LuauError> {
        if self.matches.len() >= MAX_WORKSPACE_RESULTS {
            return Err(LuauError::InvalidInput(
                "Workspace symbol query exceeds 8192 matching declarations; use a narrower query"
                    .into(),
            ));
        }
        self.matches.push((score, symbol));
        Ok(())
    }

    fn native_symbols<'source>(
        &mut self,
        module: &Path,
        source: &'source str,
        lines: &mut Option<AuthoredLines<'source>>,
        symbols: &[LuauDocumentSymbol],
        container: Option<&str>,
    ) -> Result<(), LuauError> {
        for symbol in symbols {
            self.cancelled()?;
            if symbol.kind == LuauDocumentSymbolKind::ExportTable {
                self.native_symbols(module, source, lines, &symbol.children, container)?;
                continue;
            }
            let kind = match symbol.kind {
                LuauDocumentSymbolKind::Function | LuauDocumentSymbolKind::Method => {
                    Some(WorkspaceSymbolKind::Function)
                }
                LuauDocumentSymbolKind::TypeAlias => Some(WorkspaceSymbolKind::TypeAlias),
                LuauDocumentSymbolKind::Field => Some(WorkspaceSymbolKind::Field),
                LuauDocumentSymbolKind::Variable => Some(WorkspaceSymbolKind::Local),
                LuauDocumentSymbolKind::Parameter | LuauDocumentSymbolKind::ExportTable => None,
            };
            if let Some((kind, score)) =
                kind.zip(symbol_name_score(&symbol.name, container, self.query))
            {
                let lines = lines.get_or_insert_with(|| AuthoredLines::new(source));
                let range = lines.span(symbol.range).ok_or_else(|| {
                    LuauError::Transport("Invalid cached workspace symbol range".into())
                })?;
                let selection_range = lines.span(symbol.selection_range).ok_or_else(|| {
                    LuauError::Transport("Invalid cached workspace symbol selection".into())
                })?;
                self.add_scored(
                    score,
                    WorkspaceSymbol {
                        name: symbol.name.clone(),
                        kind,
                        path: module.to_path_buf(),
                        range,
                        selection_range,
                        container_name: container.map(str::to_owned),
                    },
                )?;
            }
            self.native_symbols(module, source, lines, &symbol.children, Some(&symbol.name))?;
        }
        Ok(())
    }
}

pub(super) fn workspace_symbol_facts(
    snapshot: &VfsSnapshot,
    workspace: &ProjectWorkspace,
    plan: &SourcePlan,
    scans: &BTreeMap<PathBuf, LuauRequireScan>,
    query: &str,
    cancellation: Option<&LuauCancellation>,
) -> Result<Vec<WorkspaceSymbol>, LuauError> {
    let mut search = Search {
        query,
        matches: Vec::new(),
        cancellation,
    };
    for (module, scan) in scans {
        search.cancelled()?;
        if plan.paired_lua.contains(module) {
            continue;
        }
        if let Some(projection) = plan.dialogues.get(module) {
            let container = workspace.module_name_for_path(module);
            for section in &projection.document.sections {
                search.cancelled()?;
                search.add(WorkspaceSymbol {
                    name: section.label.value.clone(),
                    kind: WorkspaceSymbolKind::Field,
                    path: module.clone(),
                    range: section.label.span,
                    selection_range: section.label.span,
                    container_name: container.clone(),
                })?;
            }
            continue;
        }
        if let Some(projection) = plan.projections.get(module) {
            // The interface writer already records source-backed origins
            // for the public contract. No synthetic LuaCATS helper names or
            // interpolated generated positions may enter the search index.
            let path = &projection.declaration_path;
            let source = snapshot.source(path).ok_or_else(|| {
                LuauError::Transport("Missing authored LuaCATS symbol source".into())
            })?;
            let index = SourcePositionIndex::new(source);
            let module_name = projection.module.canonical_runtime_key.clone();
            for origin in &projection.origins {
                search.cancelled()?;
                let kind = match origin.kind {
                    LuaCatsOriginKind::Alias => WorkspaceSymbolKind::TypeAlias,
                    LuaCatsOriginKind::Class => WorkspaceSymbolKind::Class,
                    LuaCatsOriginKind::Field => WorkspaceSymbolKind::Field,
                    LuaCatsOriginKind::Function => WorkspaceSymbolKind::Function,
                    _ => continue,
                };
                if origin.name.is_empty()
                    || origin.source.is_empty()
                    || source.get(origin.source.clone()).is_none()
                {
                    return Err(LuauError::Transport(
                        "Invalid LuaCATS workspace symbol origin".into(),
                    ));
                }
                let range = SourceSpan {
                    start: index.position(origin.source.start),
                    end: index.position(origin.source.end),
                };
                search.add(WorkspaceSymbol {
                    name: origin.name.clone(),
                    kind,
                    path: path.clone(),
                    range,
                    selection_range: range,
                    container_name: Some(module_name.clone()),
                })?;
            }
            if let Some(mapping) = &projection.mapping {
                let range = SourceSpan {
                    start: index.position(mapping.meta_source.start),
                    end: index.position(mapping.meta_source.end),
                };
                search.add(WorkspaceSymbol {
                    name: module_name,
                    kind: WorkspaceSymbolKind::Module,
                    path: path.clone(),
                    range,
                    selection_range: range,
                    container_name: None,
                })?;
            }
            continue;
        }
        match scan.symbols_status {
            Some(LuauSymbolsStatus::Checked) => {}
            Some(LuauSymbolsStatus::Unqualified) => {
                return Err(LuauError::InvalidInput(format!(
                    "Workspace symbols for {} are unqualified: {}",
                    module.display(),
                    scan.symbols_message
                        .as_deref()
                        .unwrap_or("unknown structural limit")
                )));
            }
            None => {
                return Err(LuauError::Transport(
                    "Native AST scan lacks structural-symbol facts".into(),
                ));
            }
        }
        let source = snapshot.source(module).ok_or_else(|| {
            LuauError::Transport("Missing authored workspace symbol source".into())
        })?;
        let module_name = workspace.module_name_for_path(module);
        if let Some(name) = &module_name {
            // A module's source file is its actual identity (as for a
            // direct require target), not an invented declaration token.
            let range = SourceSpan {
                start: SourcePosition { line: 1, column: 1 },
                end: SourcePosition { line: 1, column: 1 },
            };
            search.add(WorkspaceSymbol {
                name: name.clone(),
                kind: WorkspaceSymbolKind::Module,
                path: module.clone(),
                range,
                selection_range: SourceSpan {
                    start: range.start,
                    end: range.start,
                },
                container_name: None,
            })?;
        }
        search.native_symbols(
            module,
            source,
            &mut None,
            &scan.symbols,
            module_name.as_deref(),
        )?;
    }
    search.cancelled()?;
    search
        .matches
        .sort_by(|(left_score, left), (right_score, right)| {
            left_score
                .cmp(right_score)
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| {
                    (
                        left.selection_range.start.line,
                        left.selection_range.start.column,
                    )
                        .cmp(&(
                            right.selection_range.start.line,
                            right.selection_range.start.column,
                        ))
                })
                .then_with(|| left.name.cmp(&right.name))
        });
    search.matches.dedup_by(|left, right| left.1 == right.1);
    Ok(search
        .matches
        .into_iter()
        .map(|(_, symbol)| symbol)
        .collect())
}
