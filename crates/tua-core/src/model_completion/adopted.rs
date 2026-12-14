//! Read-only model context and explicit candidate validation for adopted Luau.
//! Source excerpts are requested by the transport; native query results,
//! not the retired language resolver, provide visible candidate facts.

use super::*;
use crate::analysis::luau_project_config::EffectiveLuauConfig;
use crate::analysis::luau_spike::{
    LuauCancellation, LuauDiagnosticOrigin, LuauDocumentSymbol, LuauDocumentSymbolKind,
    LuauEditorOperation, LuauError, LuauQuery, LuauQueryDetails,
};
use crate::{ProjectSourceKind, ProjectWorkspace};
use std::path::PathBuf;

fn in_function(symbols: &[LuauDocumentSymbol], source: &str, position: SourcePosition) -> bool {
    symbols.iter().any(|symbol| {
        let contains = symbol.range.to_source_span(source).is_some_and(|span| {
            position_key(span.start) <= position_key(position)
                && position_key(position) <= position_key(span.end)
        });
        contains
            && (matches!(
                symbol.kind,
                LuauDocumentSymbolKind::Function | LuauDocumentSymbolKind::Method
            ) || in_function(&symbol.children, source, position))
    })
}

impl AnalysisHost {
    #[allow(clippy::too_many_arguments)]
    pub fn luau_model_completion_context(
        &self,
        workspace: &ProjectWorkspace,
        path: &Path,
        position: SourcePosition,
        requested_budget: usize,
        definitions: &str,
        effective: &EffectiveLuauConfig,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Option<ModelCompletionContext>, LuauError> {
        if workspace.source_classification(path) != ProjectSourceKind::Typed {
            return Ok(None);
        }
        let Some(source) = self.source_text(path) else {
            return Ok(None);
        };
        let Some(cursor) = byte_offset_for_position(source, position) else {
            return Ok(None);
        };
        if cursor_is_in_comment_or_string(source, cursor) {
            return Ok(None);
        }
        let checked = self.luau_editor_analysis(
            workspace,
            path,
            &[
                LuauQuery {
                    id: "visible".into(),
                    position,
                    complete: true,
                    operation: None,
                    options: None,
                },
                LuauQuery {
                    id: "scope".into(),
                    position,
                    complete: false,
                    operation: Some(LuauEditorOperation::DocumentSymbols),
                    options: None,
                },
            ],
            definitions,
            effective,
            cancellation,
        )?;
        let Some(visible) = checked
            .analysis
            .queries
            .iter()
            .find(|query| query.id == "visible")
        else {
            // No qualified upstream result: do not invent semantic context.
            return Ok(None);
        };
        let function = checked.analysis.queries.iter().any(|query| {
            matches!(&query.details, Some(LuauQueryDetails::DocumentSymbols { symbols })
                if in_function(symbols, source, position))
        });
        let completion_scope = if function {
            ModelCompletionScope::Function
        } else {
            ModelCompletionScope::Local
        };
        let budget = requested_budget.clamp(1024, MAX_MODEL_CONTEXT_BYTES);
        let source_fingerprint = stable_hash(&(path, source));
        let mut preamble = String::from(
            "-- TUA INLINE COMPLETION HARNESS. Standard Luau syntax; emitted stock Lua 5.1/LuaJIT, not the Luau VM or Roblox.\n\
             -- Output only the exact inserted source; no Markdown, explanation or repeated suffix.\n\
             -- Preserve upstream inferred types and configured Tua domain APIs. Never invent members or add any/casts to hide errors.\n\
             -- Use field: T?, arrays {T}, structural types, ordinary functions with end and explicit nil defaults.\n",
        );
        if function {
            preamble.push_str(
                "-- Complete the remainder of the current function. Include a closing end when \
                 the suffix does not already close it.\n",
            );
        }
        // Prioritize actual visible authored declarations and upstream
        // expected-type preferences over a large alphabetical host catalog.
        // A document symbol alone is not proof of visibility; it may only
        // prioritize a name that upstream already offered at this cursor.
        let mut authored_names = std::collections::BTreeSet::new();
        fn gather<'a>(
            symbols: &'a [LuauDocumentSymbol],
            names: &mut std::collections::BTreeSet<&'a str>,
        ) {
            for symbol in symbols {
                names.insert(&symbol.name);
                gather(&symbol.children, names);
            }
        }
        for query in &checked.analysis.queries {
            if let Some(LuauQueryDetails::DocumentSymbols { symbols }) = &query.details {
                gather(symbols, &mut authored_names);
            }
        }
        let mut candidates = visible.completions.iter().collect::<Vec<_>>();
        candidates.sort_by_key(|(name, ty)| {
            let meta = visible.completion_metadata.get(*name);
            (
                !authored_names.contains(name.as_str()),
                meta.map_or(2, |meta| meta.ranking_group()),
                meta.is_some_and(|meta| meta.documentation_symbol.is_some()),
                ty.as_ref().map_or(usize::MAX, String::len),
                *name,
            )
        });
        // Render newlines as comments so a type string cannot alter source.
        // Large generated host types cannot use the whole prompt budget.
        for (name, ty) in candidates.into_iter().take(80) {
            if let Some(ty) = ty {
                let line = format!("-- {name}: {}\n", ty.replace(['\r', '\n'], " "));
                if preamble.len().saturating_add(line.len()) <= budget / 2 {
                    preamble.push_str(&line);
                }
            }
        }
        for line in LANGUAGE_CONTRACT
            .lines()
            .filter(|line| !line.trim().is_empty())
        {
            preamble.push_str("-- ");
            preamble.push_str(line);
            preamble.push('\n');
            if preamble.len() >= budget {
                break;
            }
        }
        let suffix = utf8_prefix(&source[cursor..], budget / 4).to_owned();
        let prompt_budget = budget.saturating_sub(suffix.len());
        let preamble = comment_preamble_prefix(&preamble, prompt_budget.saturating_mul(2) / 3);
        let prefix = utf8_suffix(
            &source[..cursor],
            prompt_budget.saturating_sub(preamble.len()),
        );
        let prompt = format!("{preamble}{prefix}");
        let context_id = stable_hash(&(
            self.revision(),
            &source_fingerprint,
            position.line,
            position.column,
            &prompt,
            &suffix,
            completion_scope.as_str(),
        ));
        Ok(Some(ModelCompletionContext {
            context_id,
            analysis_revision: self.revision(),
            context_bytes: budget,
            source_fingerprint,
            position,
            prompt,
            suffix,
            insertion_span: SourceSpan {
                start: position,
                end: position,
            },
            completion_scope,
            max_completion_bytes: completion_scope.max_bytes(),
            max_completion_lines: completion_scope.max_lines(),
        }))
    }

    /// Explicit candidate validation runs a detached upstream session on the
    /// candidate revision. It never changes the retained editor project,
    /// writes source files or executes game code. Ordinary edits/queries do
    /// not incur this opt-in candidate check.
    #[allow(clippy::too_many_arguments)]
    pub fn validate_luau_model_completion(
        &self,
        workspace: &ProjectWorkspace,
        path: &Path,
        request: ModelCompletionValidationRequest<'_>,
        definitions: &str,
        effective: &EffectiveLuauConfig,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<ModelCompletionValidation, LuauError> {
        use ModelCompletionRejectionReason::*;
        let insertion = SourceSpan {
            start: request.position,
            end: request.position,
        };
        let reject = |reason| Ok(ModelCompletionValidation::rejected(reason, insertion));
        // Cheap stale revision check before issuing a native cursor query.
        if self.revision() != request.analysis_revision {
            return reject(Stale);
        }
        let Some(context) = self.luau_model_completion_context(
            workspace,
            path,
            request.position,
            request.context_bytes,
            definitions,
            effective,
            cancellation,
        )?
        else {
            return reject(Stale);
        };
        if context.context_id != request.context_id
            || context.source_fingerprint != request.source_fingerprint
        {
            return reject(Stale);
        }
        let normalized = normalize_candidate(request.candidate, &context.suffix);
        if normalized.is_empty() {
            return reject(Empty);
        }
        if normalized.contains("```") {
            return reject(MarkdownFence);
        }
        if normalized.len() > context.max_completion_bytes {
            return reject(TooLarge);
        }
        if normalized.lines().count() > context.max_completion_lines {
            return reject(TooManyLines);
        }
        let Some(source) = self.source_text(path) else {
            return reject(Stale);
        };
        let Some(cursor) = byte_offset_for_position(source, request.position) else {
            return reject(Stale);
        };
        // The actual Luau parser owns grammar validation (including standard
        // interpolated strings and assertions). Only explicit foreign syntax
        // controls with unambiguous operators are classified here.
        let code = code_without_strings_and_comments(&normalized);
        if ["=>", "===", "!==", "??", "?."]
            .iter()
            .any(|token| code.contains(token))
            && !normalized.contains('`')
        {
            return reject(ForeignSyntax);
        }
        let baseline =
            self.luau_editor_analysis(workspace, path, &[], definitions, effective, cancellation)?;
        let baseline = by_file(self.luau_project_diagnostics(&baseline, workspace));
        let mut edited = String::with_capacity(source.len() + normalized.len());
        edited.push_str(&source[..cursor]);
        edited.push_str(&normalized);
        edited.push_str(&source[cursor..]);
        let mut candidate = self.detached_clone_for_ephemeral_analysis();
        candidate.open_document(path.to_path_buf(), edited);
        let checked = candidate.luau_project_analysis(
            workspace,
            path,
            &[],
            definitions,
            effective,
            cancellation,
        )?;
        let insertion_end = insertion_end_position(request.position, &normalized);
        if source[cursor..].trim().is_empty()
            && candidate.source_text(path).is_some_and(|edited| {
                checked.analysis.diagnostics.iter().any(|diagnostic| {
                    diagnostic.module == path
                        && diagnostic.origin == LuauDiagnosticOrigin::Syntax
                        && diagnostic
                            .span
                            .start
                            .to_source_position(edited)
                            .is_some_and(|start| position_key(start) >= position_key(insertion_end))
                })
            })
        {
            // A new unfinished expression can report the same error after
            // the insertion and map back to the original incomplete cursor.
            return reject(NewError);
        }
        let candidate_diagnostics =
            by_file(candidate.luau_project_diagnostics(&checked, workspace));
        for (file, errors) in candidate_diagnostics {
            let prior = baseline
                .get(&file)
                .cloned()
                .map(baseline_error_multiset)
                .unwrap_or_default();
            let actual = if file == path {
                candidate_error_multiset(errors, request.position, &normalized)
            } else {
                baseline_error_multiset(errors)
            };
            if actual
                .iter()
                .any(|(signature, count)| *count > prior.get(signature).copied().unwrap_or(0))
            {
                return reject(NewError);
            }
        }
        Ok(ModelCompletionValidation::accepted(normalized, insertion))
    }
}

fn by_file(diagnostics: Vec<Diagnostic>) -> BTreeMap<PathBuf, Vec<Diagnostic>> {
    let mut files: BTreeMap<PathBuf, Vec<Diagnostic>> = BTreeMap::new();
    for diagnostic in diagnostics {
        files
            .entry(diagnostic.file.clone())
            .or_default()
            .push(diagnostic);
    }
    files
}
