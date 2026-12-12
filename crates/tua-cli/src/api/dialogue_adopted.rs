//! Read-only API/MCP transport for authored Dialogue source. Registry/character
//! facts come from the shared retained upstream session; no authored Lua runs.
use super::*;

impl AdoptedInputs {
    pub(super) fn dialogue_query(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        source: &str,
        position: SourcePosition,
        complete: bool,
    ) -> Result<Value, ApiError> {
        if !self.diagnostics.is_empty() {
            return Err(ApiError::invalid_params(
                "invalid Luau workspace configuration",
            ));
        }
        // The separate I18n catalog owns explicit authored text IDs. Query
        // the valid source-backed document, not a fabricated Luau cursor.
        if source
            .lines()
            .nth(position.line.saturating_sub(1))
            .is_some_and(|line| line.trim_start().starts_with("// @id "))
        {
            {
                let analysis = self.analyze(host, workspace, path, &[], true)?;
                if let Some(catalog) = analysis.i18n_catalog.as_ref() {
                    if complete {
                        if let Some(items) = catalog.completions(source, position, &[]) {
                            return Ok(dialogue_completions(host, path, items));
                        }
                    } else if let Some(hover) = catalog.hover(path, source, position, &[]) {
                        let definition = catalog.definition(path, source, position, &[]);
                        return Ok(dialogue_hover(
                            workspace, host, path, hover, definition, None,
                        ));
                    }
                }
            }
        }
        let facts = host
            .luau_dialogue_editor_facts(
                workspace,
                path,
                Some(position),
                self.definitions
                    .as_ref()
                    .map_err(|error| ApiError::internal(error.clone()))?,
                self.effective
                    .as_ref()
                    .ok_or_else(|| ApiError::internal("missing native configuration"))?,
                None,
            )
            .map_err(|error| ApiError::internal(error.to_string()))?;
        if complete {
            return Ok(dialogue_completions(
                host,
                path,
                facts.completions(path, source, position),
            ));
        }
        if let Some(hover) = facts.hover(path, source, position) {
            let definition =
                facts.definition(path, source, position, |path| host.source_text(path));
            return Ok(dialogue_hover(
                workspace,
                host,
                path,
                hover,
                definition,
                facts.type_at(path, source, position),
            ));
        }
        Ok(
            json!({"analysisRevision":host.revision(),"path":display_path(path),"type":Value::Null,
            "binding":Value::Null,"documentation":Value::Null,"range":Value::Null,"definitions":[]}),
        )
    }
}

fn dialogue_completions(
    host: &AnalysisHost,
    path: &Path,
    items: Vec<tua_core::Completion>,
) -> Value {
    let items = items
        .into_iter()
        .map(|item| {
            json!({
                "label": item.label, "type": Value::Null, "detail": item.detail,
                "documentation": item.documentation, "insertText": item.insert_text,
            })
        })
        .collect::<Vec<_>>();
    json!({"analysisRevision":host.revision(),"path":display_path(path),"items":items,"isIncomplete":false})
}

fn dialogue_hover(
    workspace: &ProjectWorkspace,
    host: &AnalysisHost,
    path: &Path,
    hover: tua_core::Hover,
    definition: Option<tua_core::Definition>,
    ty: Option<String>,
) -> Value {
    let definitions = definition
        .filter(|definition| definition.path.starts_with(workspace.root()))
        .into_iter()
        .map(|definition| {
            json!({
                "path": display_path(&definition.path), "range": span_json(definition.span)
            })
        })
        .collect::<Vec<_>>();
    json!({"analysisRevision":host.revision(),"path":display_path(path),
        "type":ty,"binding":Value::Null,"documentation":hover.contents,
        "range":hover.span.map(span_json),"definitions":definitions})
}

impl AdoptedInputs {
    pub(super) fn dialogue_references(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        source: &str,
        position: SourcePosition,
        include_declaration: bool,
    ) -> Result<Value, ApiError> {
        if source
            .lines()
            .nth(position.line.saturating_sub(1))
            .is_some_and(|line| line.trim_start().starts_with("// @id "))
        {
            {
                let analysis = self.analyze(host, workspace, path, &[], true)?;
                if let Some(catalog) = analysis.i18n_catalog.as_ref() {
                    if let Some((key, _)) = catalog.key_site(path, source, position, &[]) {
                        let all = self.analyze(
                            host,
                            workspace,
                            path,
                            &[LuauQuery {
                                id: "i18n-uses".into(),
                                position: SourcePosition { line: 1, column: 1 },
                                complete: false,
                                operation: Some(LuauEditorOperation::I18nUses),
                                options: None,
                            }],
                            true,
                        )?;
                        let references = host
                            .luau_i18n_references(&all, workspace, &key, include_declaration)
                            .ok_or_else(|| {
                                ApiError::internal(
                                    "Current Dialogue localization references are unqualified",
                                )
                            })?
                            .into_iter()
                            .filter(|reference| reference.path.starts_with(workspace.root()))
                            .map(super::super::reference_json)
                            .collect::<Vec<_>>();
                        return Ok(
                            json!({"analysisRevision":host.revision(),"references":references,"omittedTargets":0}),
                        );
                    }
                }
            }
        }
        let facts = host
            .luau_dialogue_editor_facts(
                workspace,
                path,
                Some(position),
                self.definitions
                    .as_ref()
                    .map_err(|error| ApiError::internal(error.clone()))?,
                self.effective
                    .as_ref()
                    .ok_or_else(|| ApiError::internal("missing native configuration"))?,
                None,
            )
            .map_err(|error| ApiError::internal(error.to_string()))?;
        let references = facts
            .references(path, source, position, include_declaration)
            .unwrap_or_default()
            .into_iter()
            .filter(|reference| reference.path.starts_with(workspace.root()))
            .map(super::super::reference_json)
            .collect::<Vec<_>>();
        Ok(json!({"analysisRevision":host.revision(),"references":references,"omittedTargets":0}))
    }
}
