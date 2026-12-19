//! Prose DSL navigation from the authored parser and actual retained
//! upstream registry interfaces, not an ordinary Luau cursor or legacy engine.
use super::*;
use tua_core::analysis::{luau_dialogue_contracts, luau_spike::LuauCancellation};

impl LspServer {
    /// Pure source proposal based on the current captured document version.
    pub(super) fn dialogue_graph_edit_response(&self, id: Value, message: &Value) -> Value {
        let result = (|| -> Result<Value, String> {
            let document = self
                .document_request(message)
                .ok_or("Open a captured dialogue document")?;
            if document
                .path
                .extension()
                .is_none_or(|extension| extension != "tdialogue")
                || self
                    .analysis
                    .luau_workspace_for_path(&document.path)
                    .is_none()
            {
                return Err("Open a dialogue file in its Tua project".into());
            }
            let version = self.document_versions.get(document.uri).copied();
            if version.is_none() || document.params.get("documentVersion") != Some(&json!(version))
            {
                return Err("Dialogue source changed; refresh the graph and retry".into());
            }
            let edit = serde_json::from_value(
                document
                    .params
                    .get("edit")
                    .cloned()
                    .ok_or("Expected a graph edit")?,
            )
            .map_err(|error| error.to_string())?;
            let reserved = self
                .analysis
                .dialogue_text_ids(&document.path, document.source)
                .ok_or("Could not establish project text identities")?;
            let proposed = tua_core::dialogue_asset::graph_edit::propose(
                &document.path,
                document.source,
                edit,
                &reserved,
            )?;
            let edits = proposed
                .edits
                .into_iter()
                .map(|edit| crate::server::protocol::lsp_text_edit(edit, document.source))
                .collect::<Vec<_>>();
            Ok(json!({"documentVersion": version, "proposedText": proposed.text, "edits": edits}))
        })();
        match result {
            Ok(value) => response(id, value),
            Err(message) => error_response(id, -32602, message),
        }
    }

    pub(super) fn adopted_dialogue_structure(
        &self,
        id: Value,
        document: &DocumentRequest<'_>,
        request: RequestKind,
        positions: &[SourcePosition],
    ) -> Value {
        let result = match request {
            RequestKind::SelectionRange => {
                let ranges = tua_core::selection_range::selection_ranges_dialogue_source(
                    document.source,
                    positions,
                );
                json!(ranges
                    .into_iter()
                    .flatten()
                    .map(|range| { lsp_selection_range_from_core(range, document.source) })
                    .collect::<Vec<_>>())
            }
            RequestKind::SemanticTokensFull | RequestKind::SemanticTokensDelta => {
                let result_id = self.store_semantic_token_result(document.uri, &[]);
                lsp_semantic_tokens(Vec::new(), Some(&result_id))
            }
            RequestKind::SemanticTokensRange => lsp_semantic_tokens(Vec::new(), None),
            // Dialogue highlighting is provided by its own grammar. General
            // Luau symbol/fold/lens queries have no authored targets here.
            _ => json!([]),
        };
        response(id, result)
    }

    pub(super) fn adopted_dialogue_response(
        &self,
        id: Value,
        document: &DocumentRequest<'_>,
        request: RequestKind,
        position: SourcePosition,
        cancellation: &LuauCancellation,
    ) -> Value {
        // Directive names and fixed syntax arguments only need the authored
        // source; there is no imported type query to resolve.
        let directives = &document.source;
        match request {
            RequestKind::Completion => {
                if let Some(items) = tua_core::dialogue_asset::directives::completions(
                    &document.path,
                    directives,
                    position,
                ) {
                    return self.adopted_resolved_completions(id, document, position, items);
                }
            }
            RequestKind::Hover => {
                if let Some(hover) =
                    tua_core::dialogue_asset::directives::hover(directives, position)
                {
                    return response(id, lsp_hover_from_core(hover, document.source));
                }
            }
            _ => {}
        }
        // Authored text IDs are catalog identities, separate from flow
        // labels. The existing source-backed I18n domain owns these edits.
        if document
            .source
            .lines()
            .nth(position.line.saturating_sub(1))
            .is_some_and(|line| line.trim_start().starts_with("// @id "))
        {
            match self
                .analysis
                .luau_analysis(&document.path, &[], cancellation)
            {
                Ok(analysis) => {
                    if let Some(value) = self.adopted_i18n_response(
                        &id,
                        document,
                        request,
                        position,
                        &analysis,
                        cancellation,
                    ) {
                        return value;
                    }
                }
                // An unfinished authored DSL has no checked data module. Its
                // non-localization source tokens may still be navigable.
                Err(tua_core::analysis::luau_spike::LuauError::DomainRejected(_)) => {}
                Err(error) => return adopted_error(id, error),
            }
        }
        let facts =
            match self
                .analysis
                .luau_dialogue_facts(&document.path, Some(position), cancellation)
            {
                Ok(facts) => facts,
                Err(error) => return adopted_error(id, error),
            };
        let location = |path: &Path, span: SourceSpan| {
            let source = self.analysis.luau_source_text(path)?;
            Some(json!({"uri": uri_from_path(path), "range": lsp_range_for_source(source, span)}))
        };
        match request {
            RequestKind::Completion => self.adopted_resolved_completions(
                id,
                document,
                position,
                facts.completions(&document.path, document.source, position),
            ),
            RequestKind::Hover => response(
                id,
                facts
                    .hover(&document.path, document.source, position)
                    .map(|value| lsp_hover_from_core(value, document.source))
                    .unwrap_or(Value::Null),
            ),
            RequestKind::Definition | RequestKind::TypeDefinition => response(
                id,
                facts
                    .definition(&document.path, document.source, position, |path| {
                        self.analysis.luau_source_text(path)
                    })
                    .and_then(|value| location(&value.path, value.span))
                    .unwrap_or(Value::Null),
            ),
            RequestKind::PrepareRename => response(
                id,
                luau_dialogue_contracts::flow_rename_target(
                    &document.path,
                    document.source,
                    position,
                )
                .map(|target| lsp_prepare_rename_from_core(target, document.source))
                .unwrap_or(Value::Null),
            ),
            RequestKind::Rename => {
                let Some(name) = document.params.get("newName").and_then(Value::as_str) else {
                    return error_response(
                        id,
                        -32602,
                        "Expected dialogue rename replacement".into(),
                    );
                };
                let edit = luau_dialogue_contracts::rename_flow(
                    &document.path,
                    document.source,
                    position,
                    name,
                );
                let Some(edit) = edit else {
                    return response(id, Value::Null);
                };
                let mut changes = serde_json::Map::new();
                for item in edit.edits {
                    let uri = uri_from_path(&item.path);
                    let Some(source) = self.analysis.luau_source_text(&item.path) else {
                        return error_response(
                            id,
                            -32603,
                            "Missing current dialogue rename source".into(),
                        );
                    };
                    changes
                        .entry(uri)
                        .or_insert_with(|| json!([]))
                        .as_array_mut()
                        .expect("rename edit list")
                        .push(crate::server::protocol::lsp_text_edit(item, source));
                }
                response(id, json!({"changes": changes}))
            }
            RequestKind::References | RequestKind::DocumentHighlight => {
                let include = request == RequestKind::DocumentHighlight
                    || document
                        .params
                        .pointer("/context/includeDeclaration")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                let references = facts
                    .references(&document.path, document.source, position, include)
                    .unwrap_or_default();
                if request == RequestKind::DocumentHighlight {
                    response(id, json!(references.into_iter().filter(|reference| reference.path == document.path)
                        .map(|reference| json!({"range": lsp_range_for_source(document.source, reference.span)})).collect::<Vec<_>>()))
                } else {
                    response(
                        id,
                        json!(references
                            .into_iter()
                            .filter_map(|reference| location(&reference.path, reference.span))
                            .collect::<Vec<_>>()),
                    )
                }
            }
            RequestKind::Implementation => response(id, json!([])),
            _ => response(id, Value::Null),
        }
    }

    pub(super) fn adopted_dialogue_colors(
        &self,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
        edit: bool,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(request) = self.document_request(message) else {
            return response(id, Value::Null);
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return response(id, Value::Null);
        };
        let version = self.document_versions.get(request.uri).copied();
        if edit
            && (version.is_none() || request.params.get("documentVersion") != Some(&json!(version)))
        {
            return error_response(
                id,
                -32602,
                "Dialogue source changed; refresh its preview".into(),
            );
        }
        let facts = match self
            .analysis
            .luau_dialogue_facts(&request.path, None, cancellation)
        {
            Ok(facts) => facts,
            Err(error) => return adopted_error(id, error),
        };
        if edit {
            let speaker = request
                .params
                .get("speaker")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let color = request
                .params
                .get("color")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(change) =
                facts.color_edit(speaker, color, |path| self.analysis.luau_source_text(path))
            else {
                return error_response(
                    id,
                    -32602,
                    "Choose a valid color for a source-owned character literal".into(),
                );
            };
            let Some(source) = self.analysis.luau_source_text(&change.path) else {
                return response(id, Value::Null);
            };
            return response(
                id,
                json!({
                    "documentVersion": version,
                    "uri": uri_from_path(&change.path),
                    "source": source,
                    "edit": crate::server::protocol::lsp_text_edit(change, source)
                }),
            );
        }
        let colors = facts.preview(&request.path, request.source).map(|preview| {
            preview.characters.iter().filter_map(|(&(section, line), character)| {
                let color = character.color.as_ref()?;
                let speaker = preview.document.sections.get(section)?.lines.get(line)?.speaker.as_ref()?;
                Some(json!({"range": lsp_range_for_source(request.source, speaker.span), "color": color}))
            }).collect::<Vec<_>>()
        }).unwrap_or_default();
        response(id, json!({"documentVersion": version, "colors": colors}))
    }

    pub(super) fn adopted_dialogue_preview(
        &self,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(request) = self.document_request(message) else {
            return response(
                id,
                json!({"analysisRevision": null, "documentVersion": null, "preview": null}),
            );
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate dialogue preview cancellation".into(),
            );
        };
        let facts = match self
            .analysis
            .luau_dialogue_facts(&request.path, None, cancellation)
        {
            Ok(facts) => facts,
            Err(error) => return adopted_error(id, error),
        };
        let mock = request.params.get("mockContext").map(|value| {
            value
                .as_str()
                .ok_or_else(|| "mockContext must be JSON text".to_owned())
                .and_then(tua_core::dialogue_asset::mock::DialogueMockContext::parse)
        });
        let mock_error = mock.as_ref().and_then(|result| result.as_ref().err());
        let mock_context = mock.as_ref().and_then(|result| result.as_ref().ok());
        response(
            id,
            json!({
                "analysisRevision": self.analysis.revision(),
                "documentVersion": self.document_versions.get(request.uri).copied(),
                "initialView": self.analysis.luau_workspace_for_path(&request.path)
                    .map_or("read", |workspace| workspace.config().dialogue.preview_view.as_str()),
                "mockError": mock_error,
                "preview": facts.preview(&request.path, request.source).map(|preview| {
                    let evaluated = mock_context.map(|facts| preview.evaluate_conditions(facts));
                    let text = mock_context.map(|facts| preview.format_texts(facts));
                    let mut output = crate::server::protocol::lsp_dialogue_preview_from_core(preview, request.source);
                    output["mock"] = evaluated.map(|mock| {
                        let mut result = crate::server::protocol::lsp_dialogue_mock_from_core(mock, request.source);
                        result["text"] = text.map(|text| crate::server::protocol::lsp_dialogue_mock_text_from_core(text, request.source)).unwrap_or(Value::Null);
                        result
                    }).unwrap_or(Value::Null);
                    output
                })
            }),
        )
    }
}
