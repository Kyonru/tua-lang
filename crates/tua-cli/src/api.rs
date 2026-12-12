use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};

use serde_json::{json, Value};
use tua_core::{
    format_tua_source, AnalysisHost, AnalysisSourceKind, Assist, AssistKind, AssistRange,
    Diagnostic, DocumentSymbol, ModelCompletionValidation, ModelCompletionValidationRequest,
    ProjectLanguage, ProjectWorkspace, Reference, RequireResolution, SourcePosition, SourceSpan,
    DEFAULT_MODEL_CONTEXT_BYTES,
};

use crate::error::CliError;
use crate::source::{discover_build_files, load_type_libraries, read_source_file, SourceKind};

#[cfg(feature = "luau-migration-spike")]
mod adopted;

const API_PROTOCOL_VERSION: &str = "1";
const MCP_PROTOCOL_VERSION: &str = "2025-11-25";
const MAX_PROTOCOL_LINE_BYTES: usize = 8 * 1024 * 1024;

pub fn run_api_command(workspace: impl AsRef<Path>) -> Result<(), CliError> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    run_api_stdio(stdin.lock(), stdout.lock(), workspace.as_ref())
}

pub fn run_mcp_command(workspace: impl AsRef<Path>) -> Result<(), CliError> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    run_mcp_stdio(stdin.lock(), stdout.lock(), workspace.as_ref())
}

fn run_api_stdio(reader: impl Read, writer: impl Write, workspace: &Path) -> Result<(), CliError> {
    let mut session = ApiSession::load(workspace)?;
    run_json_lines(reader, writer, |message| session.handle_api(message))
}

fn run_mcp_stdio(reader: impl Read, writer: impl Write, workspace: &Path) -> Result<(), CliError> {
    let mut session = ApiSession::load(workspace)?;
    session.source_context = true;
    run_json_lines(reader, writer, |message| session.handle_mcp(message))
}

fn run_json_lines(
    reader: impl Read,
    mut writer: impl Write,
    mut handle: impl FnMut(Value) -> ProtocolOutcome,
) -> Result<(), CliError> {
    let mut reader = BufReader::new(reader);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let read = (&mut reader)
            .take(MAX_PROTOCOL_LINE_BYTES.saturating_add(2) as u64)
            .read_until(b'\n', &mut bytes)
            .map_err(|error| CliError::usage(format!("failed to read stdio: {error}")))?;
        if read == 0 {
            break;
        }
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        }
        if bytes.len() > MAX_PROTOCOL_LINE_BYTES {
            return Err(CliError::usage(format!(
                "protocol request exceeds {MAX_PROTOCOL_LINE_BYTES} bytes"
            )));
        }
        let line = std::str::from_utf8(&bytes)
            .map_err(|error| CliError::usage(format!("failed to read stdio: {error}")))?;
        if line.trim().is_empty() {
            continue;
        }
        let outcome = match serde_json::from_str::<Value>(line) {
            Ok(message) => handle(message),
            Err(error) => ProtocolOutcome::response(json_rpc_error(
                Value::Null,
                -32700,
                format!("parse error: {error}"),
            )),
        };
        if let Some(response) = outcome.response {
            let mut bytes = serde_json::to_vec(&response).map_err(|error| {
                CliError::usage(format!("failed to write protocol response: {error}"))
            })?;
            if bytes.len() > MAX_PROTOCOL_LINE_BYTES {
                bytes = serde_json::to_vec(&json_rpc_error(
                    response.get("id").cloned().unwrap_or(Value::Null),
                    -32012,
                    "protocol response exceeds the 8 MiB bound",
                ))
                .expect("fixed-bound JSON response");
                if bytes.len() > MAX_PROTOCOL_LINE_BYTES {
                    bytes = serde_json::to_vec(&json_rpc_error(
                        Value::Null,
                        -32012,
                        "protocol response exceeds the 8 MiB bound",
                    ))
                    .expect("fixed-bound JSON response");
                }
            }
            writer.write_all(&bytes).map_err(|error| {
                CliError::usage(format!("failed to write protocol response: {error}"))
            })?;
            writer.write_all(b"\n").map_err(|error| {
                CliError::usage(format!("failed to write protocol response: {error}"))
            })?;
            writer.flush().map_err(|error| {
                CliError::usage(format!("failed to flush protocol response: {error}"))
            })?;
        }
        if outcome.shutdown {
            break;
        }
    }
    Ok(())
}

fn dispatch_envelope(
    message: Value,
    handle: impl FnOnce(Value) -> ProtocolOutcome,
) -> ProtocolOutcome {
    let valid_id = message
        .get("id")
        .is_none_or(|id| id.is_null() || id.is_string() || id.is_number());
    if !message.is_object()
        || message.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
        || !message.get("method").is_some_and(Value::is_string)
        || !valid_id
        || message
            .get("params")
            .is_some_and(|params| !params.is_object() && !params.is_array())
    {
        return ProtocolOutcome::response(json_rpc_error(Value::Null, -32600, "invalid request"));
    }
    let notification = message.get("id").is_none();
    let mut outcome = handle(message);
    if notification {
        outcome.response = None;
    }
    outcome
}

struct ProtocolOutcome {
    response: Option<Value>,
    shutdown: bool,
}

impl ProtocolOutcome {
    fn response(response: Value) -> Self {
        Self {
            response: Some(response),
            shutdown: false,
        }
    }

    fn notification() -> Self {
        Self {
            response: None,
            shutdown: false,
        }
    }

    fn shutdown(response: Value) -> Self {
        Self {
            response: Some(response),
            shutdown: true,
        }
    }
}

struct ApiSession {
    workspace_root: PathBuf,
    workspace: ProjectWorkspace,
    host: AnalysisHost,
    indexed_paths: Vec<PathBuf>,
    overlays: BTreeMap<PathBuf, String>,
    source_context: bool,
    initialized: bool,
    #[cfg(feature = "luau-migration-spike")]
    adopted: Option<adopted::AdoptedInputs>,
}

impl ApiSession {
    fn load(workspace_root: &Path) -> Result<Self, CliError> {
        let workspace_root = if workspace_root.is_absolute() {
            normalize_path(workspace_root)
        } else {
            let cwd = std::env::current_dir().map_err(|error| {
                CliError::usage(format!("failed to resolve API workspace: {error}"))
            })?;
            normalize_path(&cwd.join(workspace_root))
        };
        let (workspace, host, indexed_paths) = load_analysis(&workspace_root)?;
        #[cfg(feature = "luau-migration-spike")]
        let adopted = (workspace.config().language == ProjectLanguage::Luau)
            .then(|| adopted::AdoptedInputs::capture(&workspace, &host, &BTreeMap::new()));
        Ok(Self {
            workspace_root,
            workspace,
            host,
            indexed_paths,
            overlays: BTreeMap::new(),
            source_context: false,
            initialized: false,
            #[cfg(feature = "luau-migration-spike")]
            adopted,
        })
    }

    fn refresh(&mut self) -> Result<(), CliError> {
        let mut refreshed = self.host.clone();
        let (workspace, indexed_paths) = refresh_analysis(
            &self.workspace_root,
            &mut refreshed,
            Some(self.workspace.config().language),
        )?;
        for (path, source) in &self.overlays {
            #[cfg(feature = "luau-migration-spike")]
            if workspace.config().language == ProjectLanguage::Luau {
                adopted::open_overlay(&workspace, &mut refreshed, path, source)
                    .map_err(|error| CliError::usage(error.message))?;
                continue;
            }
            refreshed.open_document(path, source);
        }
        #[cfg(feature = "luau-migration-spike")]
        {
            self.adopted = (workspace.config().language == ProjectLanguage::Luau)
                .then(|| adopted::AdoptedInputs::capture(&workspace, &refreshed, &self.overlays));
        }
        self.host = refreshed;
        self.workspace = workspace;
        self.indexed_paths = indexed_paths;
        Ok(())
    }

    fn handle_api(&mut self, message: Value) -> ProtocolOutcome {
        dispatch_envelope(message, |message| self.handle_api_request(message))
    }

    fn handle_api_request(&mut self, message: Value) -> ProtocolOutcome {
        let id = message.get("id").cloned();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            return ProtocolOutcome::response(json_rpc_error(
                id.unwrap_or(Value::Null),
                -32600,
                "invalid request",
            ));
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);

        if method == "tua.api/initialize" || method == "initialize" {
            self.initialized = true;
            self.source_context = params
                .get("capabilities")
                .and_then(|value| value.get("sourceContext"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let result = json!({
                "protocolVersion": API_PROTOCOL_VERSION,
                "serverInfo": {"name": "tua-api", "version": tua_core::VERSION},
                "capabilities": {
                    "sourceContext": self.source_context,
                    "overlays": true,
                    "refresh": "explicit",
                    "readOnly": true
                }
            });
            #[cfg(feature = "luau-migration-spike")]
            let result = if self.adopted.is_some() {
                let mut result = result;
                result["capabilities"]["language"] = json!("luau");
                result["capabilities"]["supportedMethods"] = json!(adopted::METHODS);
                result
            } else {
                result
            };
            return ProtocolOutcome::response(json_rpc_result(id.unwrap_or(Value::Null), result));
        }
        if !self.initialized {
            return ProtocolOutcome::response(json_rpc_error(
                id.unwrap_or(Value::Null),
                -32002,
                "tua.api/initialize must be called first",
            ));
        }
        if method == "shutdown" || method == "tua.api/shutdown" {
            return ProtocolOutcome::shutdown(json_rpc_result(
                id.unwrap_or(Value::Null),
                Value::Null,
            ));
        }

        let result = self.dispatch_api(method, &params);
        if id.is_none() {
            return ProtocolOutcome::notification();
        }
        match result {
            Ok(value) => ProtocolOutcome::response(json_rpc_result(id.unwrap(), value)),
            Err(error) => {
                ProtocolOutcome::response(json_rpc_error(id.unwrap(), error.code, error.message))
            }
        }
    }

    fn dispatch_api(&mut self, method: &str, params: &Value) -> Result<Value, ApiError> {
        let method = method.strip_prefix("tua.api/").unwrap_or(method);
        #[cfg(feature = "luau-migration-spike")]
        if let Some(inputs) = &self.adopted {
            if !matches!(
                method,
                "refresh" | "setOverlay" | "clearOverlay" | "projectSummary"
            ) {
                return self.dispatch_adopted_query(inputs, method, params);
            }
        }
        match method {
            "refresh" => {
                self.refresh()
                    .map_err(|error| ApiError::internal(error.format_stderr()))?;
                Ok(self.project_summary())
            }
            "setOverlay" => {
                let path = self.required_path(params)?;
                let source = required_string(params, "source")?.to_owned();
                #[cfg(feature = "luau-migration-spike")]
                if let Some(inputs) = &mut self.adopted {
                    adopted::validate_overlay_collection(&self.overlays, &path, &source)?;
                    adopted::open_overlay(&self.workspace, &mut self.host, &path, &source)?;
                    self.overlays.insert(path.clone(), source);
                    inputs.recompute(&self.workspace, &self.host, &self.overlays);
                    return Ok(json!({"path": display_path(&path), "overlay": true}));
                }
                self.host.open_document(&path, &source);
                self.overlays.insert(path.clone(), source);
                Ok(json!({"path": display_path(&path), "overlay": true}))
            }
            "clearOverlay" => {
                let path = self.required_path(params)?;
                #[cfg(feature = "luau-migration-spike")]
                if let Some(inputs) = &mut self.adopted {
                    if self.overlays.remove(&path).is_some() {
                        if adopted::is_luaurc(&path) {
                            self.host.invalidate_luau_project_inputs();
                        } else if adopted::is_shader_input(&path) {
                            self.host.set_shader_source_overlay(&path, None);
                        } else {
                            self.host.close_document(&path);
                        }
                        inputs.recompute(&self.workspace, &self.host, &self.overlays);
                    }
                    return Ok(json!({"path": display_path(&path), "overlay": false}));
                }
                self.overlays.remove(&path);
                self.refresh()
                    .map_err(|error| ApiError::internal(error.format_stderr()))?;
                Ok(json!({"path": display_path(&path), "overlay": false}))
            }
            "projectSummary" => Ok(self.project_summary()),
            "languageContract" => Ok(json!({
                "format": "text/plain",
                "content": tua_core::legacy_language_contract()
            })),
            "diagnostics" => Ok(self.diagnostics(params)?),
            "semanticFacts" => Ok(self.semantic_facts(params)?),
            "moduleGraph" => Ok(self.module_graph()),
            "references" => Ok(self.references(params)?),
            "assetMetadata" => Ok(self.asset_metadata()),
            "completionContext" => Ok(self.completion_context(params)?),
            "validateCompletion" => Ok(self.validate_completion(params)?),
            "formatPreview" => Ok(self.format_preview(params)?),
            "codeActions" => Ok(self.code_actions(params)?),
            _ => Err(ApiError::method_not_found(method)),
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn dispatch_adopted_query(
        &self,
        inputs: &adopted::AdoptedInputs,
        method: &str,
        params: &Value,
    ) -> Result<Value, ApiError> {
        match method {
            "diagnostics" => {
                let requested = self.optional_path(params)?;
                let paths = requested.as_ref().map_or_else(
                    || {
                        self.indexed_paths
                            .iter()
                            .chain(self.overlays.keys())
                            .cloned()
                            .collect::<BTreeSet<_>>()
                            .into_iter()
                            .collect()
                    },
                    |path| vec![path.clone()],
                );
                inputs.diagnostics(&self.workspace, &self.host, &paths, requested.as_deref())
            }
            "hover" | "completion" => inputs.query(
                &self.workspace,
                &self.host,
                &self.required_path(params)?,
                required_position(params)?,
                method == "completion",
            ),
            "formatPreview" => self.format_preview(params),
            "codeActions" => {
                self.require_source_context()?;
                let range = optional_range(params).unwrap_or(AssistRange {
                    start: SourcePosition { line: 1, column: 1 },
                    end: SourcePosition {
                        line: usize::MAX,
                        column: usize::MAX,
                    },
                });
                inputs.code_actions(
                    &self.workspace,
                    &self.host,
                    &self.required_path(params)?,
                    SourceSpan {
                        start: range.start,
                        end: range.end,
                    },
                )
            }
            "completionContext" => {
                self.require_source_context()?;
                let context = inputs.model_context(
                    &self.workspace,
                    &self.host,
                    &self.required_path(params)?,
                    required_position(params)?,
                )?;
                Ok(json!({
                    "contextId": context.context_id, "analysisRevision": context.analysis_revision,
                    "contextBytes": context.context_bytes, "sourceFingerprint": context.source_fingerprint,
                    "position": position_json(context.position), "prompt": context.prompt,
                    "suffix": context.suffix, "completionScope": context.completion_scope.as_str(),
                    "maxCompletionBytes": context.max_completion_bytes,
                    "maxCompletionLines": context.max_completion_lines,
                    "range": span_json(context.insertion_span),
                }))
            }
            "assetMetadata" => inputs.asset_inventory(&self.workspace, &self.host),
            "semanticFacts" => {
                inputs.semantic_facts(&self.workspace, &self.host, &self.required_path(params)?)
            }
            "moduleGraph" => inputs.module_graph(&self.workspace, &self.host),
            "references" => inputs.references(
                &self.workspace,
                &self.host,
                &self.required_path(params)?,
                required_position(params)?,
                params
                    .get("includeDeclaration")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            ),
            "languageContract" => {
                Ok(json!({"format": "text/plain", "content": tua_core::language_contract()}))
            }
            "validateCompletion" => {
                let position = required_position(params)?;
                let validation = inputs.validate_model(
                    &self.workspace,
                    &self.host,
                    &self.required_path(params)?,
                    ModelCompletionValidationRequest {
                        context_id: required_string(params, "contextId")?,
                        analysis_revision: required_u64(params, "analysisRevision")?,
                        context_bytes: required_u64(params, "contextBytes")? as usize,
                        source_fingerprint: required_string(params, "sourceFingerprint")?,
                        position,
                        candidate: required_string(params, "candidate")?,
                    },
                )?;
                Ok(validation_json(validation))
            }
            _ => Err(ApiError::method_not_found(method)),
        }
    }

    fn project_summary(&self) -> Value {
        json!({
            "workspace": display_path(&self.workspace_root),
            "cliPath": std::env::current_exe().ok().map(|path| display_path(&path)),
            "analysisRevision": self.host.revision(),
            "target": self.workspace.config().target,
            "language": if self.workspace.config().language == ProjectLanguage::Luau {"luau"} else {"legacy"},
            "extension": self.workspace.config().extension,
            "sourceRoots": self.workspace.source_roots().iter().map(|path| display_path(path)).collect::<Vec<_>>(),
            "files": self.indexed_paths.iter().map(|path| display_path(path)).collect::<Vec<_>>(),
            "overlays": self.overlays.keys().map(|path| display_path(path)).collect::<Vec<_>>(),
            "readOnly": true
        })
    }

    fn diagnostics(&self, params: &Value) -> Result<Value, ApiError> {
        let snapshot = self.host.snapshot();
        let paths = self.optional_path(params)?.map_or_else(
            || {
                self.indexed_paths
                    .iter()
                    .chain(self.overlays.keys())
                    .cloned()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect()
            },
            |path| vec![path],
        );
        let diagnostics = paths
            .iter()
            .flat_map(|path| snapshot.diagnostics(path))
            .map(diagnostic_json)
            .collect::<Vec<_>>();
        Ok(json!({
            "analysisRevision": snapshot.revision(),
            "diagnostics": diagnostics
        }))
    }

    fn semantic_facts(&self, params: &Value) -> Result<Value, ApiError> {
        let path = self.required_path(params)?;
        let snapshot = self.host.snapshot();
        let symbols = snapshot
            .document_symbols(&path)
            .iter()
            .map(document_symbol_json)
            .collect::<Vec<_>>();
        let bindings = snapshot
            .type_environment(&path)
            .map(|environment| {
                environment
                    .locals()
                    .map(|(name, ty)| json!({"name": name, "type": ty.to_string()}))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(json!({
            "analysisRevision": snapshot.revision(),
            "path": display_path(&path),
            "symbols": symbols,
            "bindings": bindings
        }))
    }

    fn module_graph(&self) -> Value {
        let snapshot = self.host.snapshot();
        let modules = snapshot
            .module_graph()
            .modules()
            .map(|module| {
                let requires = module
                    .require_edges
                    .iter()
                    .map(|edge| {
                        let (status, path) = match &edge.resolution {
                            RequireResolution::Resolved { path } => {
                                ("resolved", Some(display_path(path)))
                            }
                            RequireResolution::Missing { .. } => ("missing", None),
                            RequireResolution::Invalid { .. } => ("invalid", None),
                            RequireResolution::Duplicate { selected, .. } => {
                                ("duplicate", Some(display_path(selected)))
                            }
                        };
                        json!({
                            "module": edge.module,
                            "status": status,
                            "path": path,
                            "range": span_json(edge.span)
                        })
                    })
                    .collect::<Vec<_>>();
                json!({
                    "path": display_path(&module.path),
                    "requires": requires,
                    "exports": module.exports.iter().map(|entry| entry.public_name.clone()).collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        json!({"analysisRevision": snapshot.revision(), "modules": modules})
    }

    fn references(&self, params: &Value) -> Result<Value, ApiError> {
        let path = self.required_path(params)?;
        let position = required_position(params)?;
        let include_declaration = params
            .get("includeDeclaration")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let snapshot = self.host.snapshot();
        let references = snapshot
            .references(&path, position, include_declaration)
            .into_iter()
            .map(reference_json)
            .collect::<Vec<_>>();
        Ok(json!({
            "analysisRevision": snapshot.revision(),
            "references": references
        }))
    }

    fn asset_metadata(&self) -> Value {
        let snapshot = self.host.snapshot();
        let inventory = snapshot.asset_inventory();
        let assets = inventory
            .assets
            .into_iter()
            .map(|asset| {
                json!({
                    "path": display_path(&asset.path),
                    "relativePath": asset.relative_path,
                    "category": asset.category.name(),
                    "extension": asset.extension,
                    "dimensions": asset.dimensions.map(|(width, height)| json!({"width": width, "height": height})),
                    "references": asset.references.into_iter().map(|reference| json!({
                        "path": display_path(&reference.path),
                        "range": span_json(reference.span)
                    })).collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        json!({
            "analysisRevision": snapshot.revision(),
            "assets": assets,
            "diagnostics": inventory.diagnostics.into_iter().map(diagnostic_json).collect::<Vec<_>>()
        })
    }

    fn completion_context(&self, params: &Value) -> Result<Value, ApiError> {
        self.require_source_context()?;
        let path = self.required_path(params)?;
        let position = required_position(params)?;
        let snapshot = self.host.snapshot();
        let context = snapshot
            .model_completion_context(&path, position, DEFAULT_MODEL_CONTEXT_BYTES)
            .ok_or_else(|| ApiError::invalid_params("no completion context at this position"))?;
        Ok(json!({
            "contextId": context.context_id,
            "analysisRevision": context.analysis_revision,
            "contextBytes": context.context_bytes,
            "sourceFingerprint": context.source_fingerprint,
            "position": position_json(context.position),
            "prompt": context.prompt,
            "suffix": context.suffix,
            "completionScope": context.completion_scope.as_str(),
            "maxCompletionBytes": context.max_completion_bytes,
            "maxCompletionLines": context.max_completion_lines,
            "range": span_json(context.insertion_span)
        }))
    }

    fn validate_completion(&self, params: &Value) -> Result<Value, ApiError> {
        let path = self.required_path(params)?;
        let position = required_position(params)?;
        let validation = self.host.validate_model_completion(
            &path,
            ModelCompletionValidationRequest {
                context_id: required_string(params, "contextId")?,
                analysis_revision: required_u64(params, "analysisRevision")?,
                context_bytes: required_u64(params, "contextBytes")? as usize,
                source_fingerprint: required_string(params, "sourceFingerprint")?,
                position,
                candidate: required_string(params, "candidate")?,
            },
        );
        Ok(validation_json(validation))
    }

    fn format_preview(&self, params: &Value) -> Result<Value, ApiError> {
        self.require_source_context()?;
        let path = self.required_path(params)?;
        if let Some(root) = tua_core::config::nearest_config_root(&path)
            .filter(|root| *root != self.workspace.root())
        {
            return Err(ApiError::invalid_params(format!(
                "format preview requires the configured project root {}",
                root.display()
            )));
        }
        let select_luau = match params.get("language") {
            None => false,
            Some(Value::String(language)) if language == "luau" => true,
            _ => return Err(ApiError::invalid_params("`language` must be `luau`")),
        };
        #[cfg(feature = "luau-migration-spike")]
        if self.workspace.config().language == ProjectLanguage::Luau {
            if select_luau && !self.workspace.source_classification(&path).is_typed() {
                return Err(ApiError::invalid_params(
                    "selecting Luau requires a typed source file",
                ));
            }
            return adopted::format_preview(&self.workspace, &self.host, &path);
        }
        if !self.workspace.config_found()
            && tua_core::config::is_explicit_loose_luau(&path, select_luau)
        {
            #[cfg(feature = "luau-migration-spike")]
            {
                tua_core::path_security::reject_symlink_path(&self.workspace_root, &path)
                    .map_err(ApiError::invalid_params)?;
                let source = match self.overlays.get(&path) {
                    Some(source) => std::borrow::Cow::Borrowed(source.as_str()),
                    None => std::borrow::Cow::Owned(
                        read_source_file(&path)
                            .map_err(|diagnostic| ApiError::invalid_params(diagnostic.message))?,
                    ),
                };
                let options = self.workspace.config().format.options();
                let formatted = tua_core::formatter::format_luau_source(&path, &source, &options);
                return Ok(format_preview_json(&path, &source, formatted));
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            return Err(ApiError::invalid_params(
                "this build does not include the Luau formatter",
            ));
        }
        if select_luau {
            return Err(ApiError::invalid_params(
                "Luau formatting requires an adopted typed source or a standalone .tua or .luau file",
            ));
        }
        let snapshot = self.host.snapshot();
        let source = snapshot
            .source(&path)
            .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
        Ok(format_preview_json(
            &path,
            source,
            format_tua_source(&path, source, &snapshot.config().format.options()),
        ))
    }

    fn code_actions(&self, params: &Value) -> Result<Value, ApiError> {
        self.require_source_context()?;
        let path = self.required_path(params)?;
        let snapshot = self.host.snapshot();
        let range = optional_range(params).unwrap_or(AssistRange {
            start: SourcePosition { line: 1, column: 1 },
            end: SourcePosition {
                line: usize::MAX,
                column: usize::MAX,
            },
        });
        let diagnostics = snapshot.diagnostics(&path);
        let requested_kinds = [
            AssistKind::QuickFix,
            AssistKind::SourceOrganizeImports,
            AssistKind::SourceSortImports,
            AssistKind::SourceRemoveUnusedImports,
            AssistKind::SourceCreateLoveCallbacks,
            AssistKind::SourceFixAll,
        ];
        let actions = snapshot
            .code_actions(&path, range, &diagnostics, &requested_kinds)
            .into_iter()
            .map(assist_json)
            .collect::<Vec<_>>();
        Ok(json!({
            "analysisRevision": snapshot.revision(),
            "actions": actions,
            "applied": false
        }))
    }

    fn required_path(&self, params: &Value) -> Result<PathBuf, ApiError> {
        self.resolve_path(required_string(params, "path")?)
    }

    fn optional_path(&self, params: &Value) -> Result<Option<PathBuf>, ApiError> {
        match params.get("path") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(path)) => self.resolve_path(path).map(Some),
            Some(_) => Err(ApiError::invalid_params("`path` must be a string")),
        }
    }

    fn resolve_path(&self, raw: &str) -> Result<PathBuf, ApiError> {
        let candidate = PathBuf::from(raw);
        let candidate = if candidate.is_absolute() {
            normalize_path(&candidate)
        } else {
            normalize_path(&self.workspace_root.join(candidate))
        };
        let root = normalize_path(&self.workspace_root);
        if !candidate.starts_with(&root) {
            return Err(ApiError::invalid_params(
                "path must remain inside the workspace",
            ));
        }
        Ok(candidate)
    }

    fn require_source_context(&self) -> Result<(), ApiError> {
        if self.source_context {
            Ok(())
        } else {
            Err(ApiError {
                code: -32010,
                message: "client must negotiate capabilities.sourceContext=true".to_owned(),
            })
        }
    }

    fn handle_mcp(&mut self, message: Value) -> ProtocolOutcome {
        dispatch_envelope(message, |message| self.handle_mcp_request(message))
    }

    fn handle_mcp_request(&mut self, message: Value) -> ProtocolOutcome {
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match method {
            "initialize" => {
                self.initialized = true;
                ProtocolOutcome::response(json_rpc_result(
                    id.unwrap_or(Value::Null),
                    json!({
                        "protocolVersion": MCP_PROTOCOL_VERSION,
                        "serverInfo": {"name": "tua", "version": tua_core::VERSION},
                        "capabilities": {"tools": {"listChanged": false}}
                    }),
                ))
            }
            "notifications/initialized" => ProtocolOutcome::notification(),
            "ping" => {
                ProtocolOutcome::response(json_rpc_result(id.unwrap_or(Value::Null), json!({})))
            }
            "tools/list" if self.initialized => ProtocolOutcome::response(json_rpc_result(
                id.unwrap_or(Value::Null),
                json!({"tools": self.session_mcp_tools()}),
            )),
            "tools/call" if self.initialized => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let result = mcp_method(name)
                    .ok_or_else(|| ApiError::method_not_found(name))
                    .and_then(|method| self.dispatch_api(method, &arguments));
                let value = match result {
                    Ok(value) => json!({
                        "content": [{"type": "text", "text": compact_text(name, &value)}],
                        "structuredContent": value,
                        "isError": false
                    }),
                    Err(error) => json!({
                        "content": [{"type": "text", "text": error.message}],
                        "isError": true
                    }),
                };
                ProtocolOutcome::response(json_rpc_result(id.unwrap_or(Value::Null), value))
            }
            "shutdown" => {
                ProtocolOutcome::shutdown(json_rpc_result(id.unwrap_or(Value::Null), Value::Null))
            }
            _ if id.is_none() => ProtocolOutcome::notification(),
            _ => ProtocolOutcome::response(json_rpc_error(
                id.unwrap_or(Value::Null),
                -32601,
                format!("method not found: {method}"),
            )),
        }
    }

    fn session_mcp_tools(&self) -> Vec<Value> {
        #[cfg(feature = "luau-migration-spike")]
        if self.adopted.is_some() {
            return adopted_mcp_tools();
        }
        mcp_tools()
    }
}

fn load_analysis(
    workspace_root: &Path,
) -> Result<(ProjectWorkspace, AnalysisHost, Vec<PathBuf>), CliError> {
    let mut host = AnalysisHost::default();
    let (workspace, indexed) = refresh_analysis(workspace_root, &mut host, None)?;
    Ok((workspace, host, indexed))
}

fn refresh_analysis(
    workspace_root: &Path,
    host: &mut AnalysisHost,
    expected_language: Option<ProjectLanguage>,
) -> Result<(ProjectWorkspace, Vec<PathBuf>), CliError> {
    if !workspace_root.is_dir() {
        return Err(CliError::usage(
            "API/MCP workspace must be an existing directory",
        ));
    }
    tua_core::path_security::reject_symlink_path(
        workspace_root,
        &workspace_root.join(tua_core::CONFIG_FILE),
    )
    .map_err(CliError::usage)?;
    let loaded =
        tua_core::load_config_from_dir(workspace_root).map_err(CliError::from_config_error)?;
    if expected_language.is_some_and(|language| language != loaded.config.language) {
        return Err(CliError::usage(
            "project language changed; restart the API/MCP session",
        ));
    }
    let workspace = ProjectWorkspace::from_loaded(workspace_root, loaded);
    if workspace.config().language == ProjectLanguage::Luau {
        #[cfg(feature = "luau-migration-spike")]
        {
            let indexed = adopted::refresh_workspace(&workspace, host)?;
            return Ok((workspace, indexed));
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        return Err(CliError::usage(
            "This migration build has not enabled upstream API/MCP queries; language = \"luau\" will never fall back to legacy Tua",
        ));
    }
    for path in host.file_paths() {
        host.remove_file(path);
    }
    host.set_config(workspace.config().clone());
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.output_roots().iter().cloned());
    host.set_asset_roots(workspace.asset_roots());
    let library_diagnostics = load_type_libraries(host, &workspace);
    for diagnostic in library_diagnostics {
        eprintln!("{}", diagnostic.format_cli());
    }

    let mut indexed = BTreeSet::new();
    for source_root in workspace.source_roots() {
        if !workspace.config_found()
            && source_root
                .symlink_metadata()
                .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            continue;
        }
        let files = discover_build_files(source_root, &workspace.config().extension, None)
            .map_err(|diagnostic| {
                CliError::from_diagnostics("failed to discover API workspace", vec![diagnostic])
            })?;
        for file in files {
            if workspace.is_ignored(&file.path) || workspace.is_type_library_path(&file.path) {
                continue;
            }
            let kind = match file.kind {
                SourceKind::Tua => Some(AnalysisSourceKind::Tua),
                SourceKind::Dialogue => Some(AnalysisSourceKind::Dialogue),
                SourceKind::Asset
                    if file.path.extension().and_then(|value| value.to_str()) == Some("lua") =>
                {
                    Some(AnalysisSourceKind::Lua)
                }
                SourceKind::Asset => None,
            };
            let Some(kind) = kind else {
                continue;
            };
            let source = read_source_file(&file.path).map_err(|diagnostic| {
                CliError::from_diagnostics("failed to read API workspace", vec![diagnostic])
            })?;
            host.set_file_with_kind(&file.path, source, kind);
            indexed.insert(file.path);
        }
    }
    host.refresh_asset_index_from_disk();
    Ok((workspace, indexed.into_iter().collect()))
}

#[derive(Debug)]
struct ApiError {
    code: i64,
    message: String,
}

impl ApiError {
    fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }

    fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("method not found: {method}"),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self {
            code: -32603,
            message: message.into(),
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn not_migrated(method: &str) -> Self {
        Self {
            code: -32011,
            message: format!("{method} has not yet been migrated to upstream Luau"),
        }
    }
}

fn required_string<'a>(params: &'a Value, field: &str) -> Result<&'a str, ApiError> {
    params
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::invalid_params(format!("`{field}` must be a string")))
}

fn required_u64(params: &Value, field: &str) -> Result<u64, ApiError> {
    params
        .get(field)
        .and_then(Value::as_u64)
        .ok_or_else(|| ApiError::invalid_params(format!("`{field}` must be an unsigned integer")))
}

fn required_position(params: &Value) -> Result<SourcePosition, ApiError> {
    let position = params
        .get("position")
        .ok_or_else(|| ApiError::invalid_params("`position` is required"))?;
    let line = position
        .get("line")
        .and_then(Value::as_u64)
        .ok_or_else(|| ApiError::invalid_params("`position.line` must be an integer"))?;
    let character = position
        .get("character")
        .and_then(Value::as_u64)
        .ok_or_else(|| ApiError::invalid_params("`position.character` must be an integer"))?;
    Ok(SourcePosition {
        line: usize::try_from(line)
            .ok()
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| {
                ApiError::invalid_params("`position.line` exceeds supported coordinates")
            })?,
        column: usize::try_from(character)
            .ok()
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| {
                ApiError::invalid_params("`position.character` exceeds supported coordinates")
            })?,
    })
}

fn optional_range(params: &Value) -> Option<AssistRange> {
    let range = params.get("range")?;
    let start = required_position(&json!({"position": range.get("start")?})).ok()?;
    let end = required_position(&json!({"position": range.get("end")?})).ok()?;
    Some(AssistRange { start, end })
}

fn json_rpc_result(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn json_rpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message.into()}
    })
}

fn position_json(position: SourcePosition) -> Value {
    json!({
        "line": position.line.saturating_sub(1),
        "character": position.column.saturating_sub(1)
    })
}

fn span_json(span: SourceSpan) -> Value {
    json!({"start": position_json(span.start), "end": position_json(span.end)})
}

fn format_preview_json(
    path: &Path,
    source: &str,
    result: Result<String, Vec<Diagnostic>>,
) -> Value {
    match result {
        Ok(formatted) => json!({
            "path": display_path(path),
            "changed": formatted != source,
            "formatted": formatted
        }),
        Err(diagnostics) => json!({
            "path": display_path(path),
            "changed": false,
            "formatted": Value::Null,
            "diagnostics": diagnostics.into_iter().map(diagnostic_json).collect::<Vec<_>>()
        }),
    }
}

fn diagnostic_json(diagnostic: Diagnostic) -> Value {
    json!({
        "path": display_path(&diagnostic.file),
        "range": {
            "start": {"line": diagnostic.line.saturating_sub(1), "character": diagnostic.column.saturating_sub(1)},
            "end": {"line": diagnostic.end_line.saturating_sub(1), "character": diagnostic.end_column.saturating_sub(1)}
        },
        "severity": diagnostic.severity.to_string(),
        "code": diagnostic.code.map(|code| code.to_string()),
        "message": diagnostic.message
    })
}

fn document_symbol_json(symbol: &DocumentSymbol) -> Value {
    json!({
        "name": symbol.name,
        "kind": format!("{:?}", symbol.kind),
        "detail": symbol.detail,
        "range": span_json(symbol.range),
        "selectionRange": span_json(symbol.selection_range),
        "children": symbol.children.iter().map(document_symbol_json).collect::<Vec<_>>()
    })
}

fn reference_json(reference: Reference) -> Value {
    json!({
        "path": display_path(&reference.path),
        "range": span_json(reference.span),
        "kind": format!("{:?}", reference.kind)
    })
}

fn validation_json(validation: ModelCompletionValidation) -> Value {
    json!({
        "status": validation.status.as_str(),
        "reason": validation.reason.map(|reason| reason.as_str()),
        "insertText": validation.normalized_insertion,
        "range": span_json(validation.insertion_span)
    })
}

fn assist_json(assist: Assist) -> Value {
    let changes = assist
        .edit
        .changes
        .into_iter()
        .map(|(path, edits)| {
            json!({
                "path": display_path(&path),
                "edits": edits.into_iter().map(|edit| json!({
                    "range": span_json(edit.span),
                    "newText": edit.new_text
                })).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    json!({
        "title": assist.title,
        "kind": format!("{:?}", assist.kind),
        "preview": {
            "changes": changes,
            "createFiles": assist.edit.create_files.into_iter().map(|file| json!({
                "path": display_path(&file.path),
                "ignoreIfExists": file.ignore_if_exists
            })).collect::<Vec<_>>()
        }
    })
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn mcp_method(name: &str) -> Option<&'static str> {
    Some(match name {
        "tua_project_summary" => "projectSummary",
        "tua_language_contract" => "languageContract",
        "tua_refresh" => "refresh",
        "tua_diagnostics" => "diagnostics",
        "tua_semantic_facts" => "semanticFacts",
        "tua_module_graph" => "moduleGraph",
        "tua_references" => "references",
        "tua_asset_metadata" => "assetMetadata",
        "tua_completion_context" => "completionContext",
        "tua_validate_completion" => "validateCompletion",
        "tua_format_preview" => "formatPreview",
        "tua_code_actions" => "codeActions",
        "tua_hover" => "hover",
        "tua_completion" => "completion",
        _ => return None,
    })
}

fn mcp_tools() -> Vec<Value> {
    [
        ("tua_project_summary", "Summarize the loaded Tua project.", json!({})),
        ("tua_language_contract", "Return the compact Tua language contract.", json!({})),
        ("tua_refresh", "Explicitly rescan the workspace from disk.", json!({})),
        ("tua_diagnostics", "Return compiler diagnostics.", path_schema(false)),
        ("tua_semantic_facts", "Return symbols and typed bindings for a file.", path_schema(true)),
        ("tua_module_graph", "Return project modules, imports, and exports.", json!({})),
        ("tua_references", "Find references at a zero-based source position.", positioned_schema()),
        ("tua_asset_metadata", "Return LOVE asset metadata and references.", json!({})),
        ("tua_completion_context", "Build bounded model-ready FIM context.", positioned_schema()),
        ("tua_validate_completion", "Validate a model completion without mutating the project.", json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "position": position_schema(),
                "contextId": {"type": "string"},
                "analysisRevision": {"type": "integer"},
                "contextBytes": {"type": "integer"},
                "sourceFingerprint": {"type": "string"},
                "candidate": {"type": "string"}
            },
            "required": ["path", "position", "contextId", "analysisRevision", "contextBytes", "sourceFingerprint", "candidate"],
            "additionalProperties": false
        })),
        ("tua_format_preview", "Preview formatting without writing files.", json!({
            "type": "object", "properties": {"path": {"type": "string"}, "language": {"const": "luau"}},
            "required": ["path"], "additionalProperties": false
        })),
        ("tua_code_actions", "Preview compiler-proven code actions without applying them.", path_schema(true)),
    ]
    .into_iter()
    .map(|(name, description, schema)| {
        let input_schema = if schema.as_object().is_some_and(|object| object.is_empty()) {
            json!({"type": "object", "properties": {}, "additionalProperties": false})
        } else {
            schema
        };
        json!({"name": name, "description": description, "inputSchema": input_schema})
    })
    .collect()
}

#[cfg(feature = "luau-migration-spike")]
fn adopted_mcp_tools() -> Vec<Value> {
    let mut tools = mcp_tools()
        .into_iter()
        .filter(|tool| {
            matches!(
                tool["name"].as_str(),
                Some(
                    "tua_project_summary"
                        | "tua_refresh"
                        | "tua_diagnostics"
                        | "tua_format_preview"
                        | "tua_asset_metadata"
                        | "tua_code_actions"
                        | "tua_semantic_facts"
                        | "tua_module_graph"
                        | "tua_references"
                        | "tua_language_contract"
                        | "tua_completion_context"
                        | "tua_validate_completion"
                )
            )
        })
        .collect::<Vec<_>>();
    tools.extend([
        json!({
            "name": "tua_hover",
            "description": "Return the actual upstream Luau type at a zero-based source position.",
            "inputSchema": positioned_schema()
        }),
        json!({
            "name": "tua_completion",
            "description": "Return actual upstream Luau completion candidates at a zero-based source position.",
            "inputSchema": positioned_schema()
        }),
    ]);
    tools
}

fn path_schema(required: bool) -> Value {
    json!({
        "type": "object",
        "properties": {"path": {"type": "string"}},
        "required": if required {json!(["path"])} else {json!([])},
        "additionalProperties": false
    })
}

fn positioned_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {"type": "string"},
            "position": position_schema(),
            "includeDeclaration": {"type": "boolean"}
        },
        "required": ["path", "position"],
        "additionalProperties": false
    })
}

fn position_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "line": {"type": "integer", "minimum": 0},
            "character": {"type": "integer", "minimum": 0}
        },
        "required": ["line", "character"],
        "additionalProperties": false
    })
}

fn compact_text(name: &str, value: &Value) -> String {
    match name {
        "tua_language_contract" => value
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        "tua_project_summary" => format!(
            "Tua project: {} ({} indexed files)",
            value
                .get("workspace")
                .and_then(Value::as_str)
                .unwrap_or("unknown"),
            value
                .get("files")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0)
        ),
        _ => serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEMP_PROJECT_ID: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn mcp_exposes_the_pinned_tool_set() {
        let names = mcp_tools()
            .into_iter()
            .filter_map(|tool| tool.get("name")?.as_str().map(str::to_owned))
            .collect::<Vec<_>>();
        assert_eq!(names.len(), 12);
        assert!(names.contains(&"tua_completion_context".to_owned()));
        assert!(names.contains(&"tua_validate_completion".to_owned()));
    }

    #[test]
    fn api_framing_returns_parse_errors_as_one_clean_json_line() {
        let mut output = Vec::new();
        run_json_lines("{\n".as_bytes(), &mut output, |_| {
            panic!("invalid JSON must not reach the handler")
        })
        .unwrap();
        let text = String::from_utf8(output).unwrap();
        assert_eq!(text.lines().count(), 1);
        let response: Value = serde_json::from_str(text.trim()).unwrap();
        assert_eq!(response["error"]["code"], -32700);
    }

    #[test]
    fn api_framing_rejects_oversized_lines_before_dispatch() {
        let input = vec![b' '; MAX_PROTOCOL_LINE_BYTES + 1];
        let mut output = Vec::new();
        let error = run_json_lines(input.as_slice(), &mut output, |_| {
            panic!("oversized input must not reach the handler")
        })
        .unwrap_err();

        assert!(error.format_stderr().contains("protocol request exceeds"));
        assert!(output.is_empty());
    }

    #[test]
    fn api_framing_accepts_crlf_delimited_requests() {
        let mut output = Vec::new();
        run_json_lines(b"{}\r\n".as_slice(), &mut output, |_| {
            ProtocolOutcome::response(json!({"ok": true}))
        })
        .unwrap();

        assert_eq!(response_lines(&output), vec![json!({"ok": true})]);
    }

    #[test]
    fn protocol_envelopes_and_notifications_are_consistent() {
        let project = TempProject::new();
        project.write("src/main.tua", "return 1");
        for mcp in [false, true] {
            let mut session = ApiSession::load(&project.root).unwrap();
            let mut handle = |message| {
                if mcp {
                    session.handle_mcp(message)
                } else {
                    session.handle_api(message)
                }
            };
            for invalid in [
                json!(3),
                json!({"method":"initialize"}),
                json!({"jsonrpc":"1.0","method":"initialize"}),
                json!({"jsonrpc":"2.0","method":"initialize","id":{}}),
            ] {
                assert_eq!(handle(invalid).response.unwrap()["error"]["code"], -32600);
            }
            for method in ["initialize", "ping", "shutdown"] {
                assert!(handle(json!({"jsonrpc":"2.0","method":method}))
                    .response
                    .is_none());
            }
            assert!(
                handle(json!({"jsonrpc":"2.0","method":"initialize","id":"ok"}))
                    .response
                    .is_some()
            );
        }
    }

    #[test]
    fn diagnostics_include_new_unsaved_overlay_files() {
        let project = TempProject::new();
        project.write("tua.toml", "source = \"src\"\n");
        project.write("src/main.tua", "return 1");
        let mut session = ApiSession::load(&project.root).unwrap();
        session
            .dispatch_api(
                "setOverlay",
                &json!({"path":"src/new.tua", "source":"local value: number = \"bad\""}),
            )
            .unwrap();
        for refresh in [false, true] {
            if refresh {
                session.refresh().unwrap();
            }
            let diagnostics = session.diagnostics(&json!({})).unwrap();
            assert!(diagnostics["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item.to_string().contains("new.tua")));
        }
        session
            .dispatch_api("clearOverlay", &json!({"path":"src/new.tua"}))
            .unwrap();
        assert!(session.diagnostics(&json!({})).unwrap()["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[cfg(feature = "luau-migration-spike")]
    #[test]
    fn adopted_api_reports_plain_lua_syntax_with_its_resolved_importer() {
        let project = TempProject::new();
        project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
        let helper = "src/helper.lua";
        let main = "src/main.luau";
        let unrelated = "src/unrelated.tua";
        let source = "local function add(value)\n  return value + 4\nend\nreturn { add = add }\n";
        project.write(helper, source);
        project.write(
            main,
            "local Helper = require(\"helper\")\nreturn Helper.add(6)\n",
        );
        project.write(unrelated, "return true\n");
        let mut session = ApiSession::load(&project.root).unwrap();
        let diagnostics = |session: &mut ApiSession, path| {
            session
                .dispatch_api("diagnostics", &json!({ "path": path }))
                .unwrap()["diagnostics"]
                .as_array()
                .unwrap()
                .clone()
        };
        assert!(diagnostics(&mut session, helper).is_empty());
        assert!(diagnostics(&mut session, main).is_empty());
        session
            .dispatch_api(
                "setOverlay",
                &json!({"path": main, "source": "local Helper = require(\"helper\")\nreturn Helper.add({})\n"}),
            )
            .unwrap();
        assert!(diagnostics(&mut session, main)
            .iter()
            .any(|item| item["code"] == "TL1100"));
        session
            .dispatch_api("clearOverlay", &json!({ "path": main }))
            .unwrap();

        for broken in ["local value =\n", "---@type number\nlocal value =\n"] {
            session
                .dispatch_api("setOverlay", &json!({ "path": helper, "source": broken }))
                .unwrap();
            let syntax = diagnostics(&mut session, helper);
            assert_eq!(syntax.len(), 1, "{syntax:?}");
            assert_eq!(syntax[0]["code"], "TL0001");
            assert_eq!(syntax[0]["severity"], "error");
            assert_eq!(
                syntax[0]["range"]["start"]["line"],
                broken.lines().count() - 1
            );
            assert!(syntax[0]["message"]
                .as_str()
                .unwrap()
                .contains("expression"));
            let importer = diagnostics(&mut session, main);
            assert_eq!(importer.len(), 1, "{importer:?}");
            assert_eq!(importer[0]["code"], "TL1013");
            assert_eq!(importer[0]["severity"], "warning");
            assert!(importer[0]["message"]
                .as_str()
                .unwrap()
                .contains("src/helper.lua:"));
            assert!(diagnostics(&mut session, unrelated).is_empty());
        }

        session
            .dispatch_api("clearOverlay", &json!({ "path": helper }))
            .unwrap();
        assert!(diagnostics(&mut session, helper).is_empty());
        assert!(diagnostics(&mut session, main).is_empty());
        assert_eq!(
            fs::read_to_string(project.root.join(helper)).unwrap(),
            source
        );
    }

    #[cfg(feature = "luau-migration-spike")]
    #[test]
    fn adopted_api_checks_the_stock_syntax_of_a_paired_runtime() {
        let project = TempProject::new();
        project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
        let runtime = "src/helper.lua";
        project.write(runtime, "return 42\n");
        project.write("src/helper.d.luau", "local value: number\nreturn value\n");
        project.write(
            "src/main.tua",
            "local value: number = require(\"helper\")\nreturn value\n",
        );
        let mut session = ApiSession::load(&project.root).unwrap();
        let runtime_diagnostics = json!({ "path": runtime });
        assert_eq!(
            session
                .dispatch_api("diagnostics", &runtime_diagnostics)
                .unwrap()["diagnostics"],
            json!([])
        );
        session
            .dispatch_api(
                "setOverlay",
                &json!({ "path": runtime, "source": "local value =\n" }),
            )
            .unwrap();
        assert_eq!(
            session
                .dispatch_api("diagnostics", &runtime_diagnostics)
                .unwrap()["diagnostics"][0]["code"],
            "TL0001"
        );
        // Type queries in the importing module still use the paired contract.
        assert_eq!(
            session
                .dispatch_api("diagnostics", &json!({ "path": "src/main.tua" }))
                .unwrap()["diagnostics"],
            json!([])
        );
    }

    #[cfg(feature = "luau-migration-spike")]
    #[test]
    fn adopted_api_queries_and_previews_plain_lua_using_checked_facts() {
        let project = TempProject::new();
        project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
        project.write(".luaurc", r#"{"lint":{"LocalUnused":true}}"#);
        let path = "src/model.lua";
        let source =
            "local unused = 1\nlocal model = { amount = 4, active = true }\nreturn model.amount\n";
        project.write(path, source);
        let mut session = ApiSession::load(&project.root).unwrap();
        let query = |session: &mut ApiSession, operation, character| {
            session
                .dispatch_api(
                    operation,
                    &json!({"path": path, "position": {"line": 2, "character": character}}),
                )
                .unwrap()
        };
        assert_eq!(query(&mut session, "hover", 15)["type"], "number");
        let completion = query(&mut session, "completion", 13);
        let fields: BTreeSet<_> = completion["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["label"].as_str().unwrap())
            .collect();
        assert_eq!(fields, BTreeSet::from(["active", "amount"]));

        let params = json!({ "path": path });
        assert_eq!(
            session
                .dispatch_api("codeActions", &params)
                .unwrap_err()
                .code,
            -32010
        );
        session.source_context = true;
        let result = session.dispatch_api("codeActions", &params).unwrap();
        assert_eq!(result["applied"], false);
        assert!(result["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|action| action["title"] == "Remove unused local 'unused'"));
        assert_eq!(fs::read_to_string(project.root.join(path)).unwrap(), source);
    }

    #[test]
    fn refresh_preserves_monotonic_analysis_revisions() {
        let project = TempProject::new();
        project.write("tua.toml", "source = \"src\"\n");
        project.write("src/main.tua", "local value = 1");
        let mut session = ApiSession::load(&project.root).unwrap();
        let initial = session.host.revision();
        project.write("src/main.tua", "local value = 2");
        session.refresh().unwrap();
        assert!(session.host.revision() > initial);
        let disk = session.host.revision();
        session
            .dispatch_api(
                "setOverlay",
                &json!({"path":"src/main.tua", "source":"local value = 3"}),
            )
            .unwrap();
        let overlay = session.host.revision();
        assert!(overlay > disk);
        session
            .dispatch_api("clearOverlay", &json!({"path":"src/main.tua"}))
            .unwrap();
        assert!(session.host.revision() > overlay);
    }

    #[test]
    fn api_negotiates_source_context_and_preserves_overlay_lifecycle() {
        let project = TempProject::new();
        project.write("tua.toml", "source = \"src\"\n");
        project.write("src/main.tua", "local value: number = ");

        let denied = run_api(
            &project,
            vec![
                json!({"jsonrpc":"2.0","id":1,"method":"tua.api/initialize","params":{"capabilities":{}}}),
                json!({"jsonrpc":"2.0","id":2,"method":"tua.api/completionContext","params":{
                    "path":"src/main.tua",
                    "position":{"line":0,"character":22}
                }}),
                json!({"jsonrpc":"2.0","id":3,"method":"shutdown"}),
            ],
        );
        assert_eq!(denied[1]["error"]["code"], -32010);

        let allowed = run_api(
            &project,
            vec![
                json!({"jsonrpc":"2.0","id":1,"method":"tua.api/initialize","params":{"capabilities":{"sourceContext":true}}}),
                json!({"jsonrpc":"2.0","id":2,"method":"tua.api/setOverlay","params":{
                    "path":"src/main.tua",
                    "source":"local value: number = 1\nlocal next = "
                }}),
                json!({"jsonrpc":"2.0","id":3,"method":"tua.api/completionContext","params":{
                    "path":"src/main.tua",
                    "position":{"line":1,"character":13}
                }}),
                json!({"jsonrpc":"2.0","id":4,"method":"tua.api/clearOverlay","params":{
                    "path":"src/main.tua"
                }}),
                json!({"jsonrpc":"2.0","id":5,"method":"tua.api/projectSummary","params":{}}),
                json!({"jsonrpc":"2.0","id":6,"method":"shutdown"}),
            ],
        );
        assert!(allowed[2]["result"]["prompt"]
            .as_str()
            .is_some_and(|prompt| prompt.ends_with("local next = ")));
        assert_eq!(allowed[2]["result"]["completionScope"], "local");
        assert_eq!(allowed[2]["result"]["maxCompletionLines"], 8);
        assert!(allowed[4]["result"]["cliPath"].as_str().is_some());
        assert_eq!(
            allowed[4]["result"]["overlays"].as_array().map(Vec::len),
            Some(0)
        );
    }

    #[test]
    fn api_asset_metadata_indexes_assets_from_disk() {
        let project = TempProject::new();
        project.write("tua.toml", "source = \"src\"\n");
        project.write(
            "src/main.tua",
            "local player = image \"assets/player.png\"\nreturn player\n",
        );
        project.write("src/assets/player.png", "placeholder");

        let responses = run_api(
            &project,
            vec![
                json!({"jsonrpc":"2.0","id":1,"method":"tua.api/initialize","params":{"capabilities":{}}}),
                json!({"jsonrpc":"2.0","id":2,"method":"tua.api/assetMetadata","params":{}}),
                json!({"jsonrpc":"2.0","id":3,"method":"shutdown"}),
            ],
        );
        let assets = responses[1]["result"]["assets"]
            .as_array()
            .expect("asset metadata should be an array");

        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0]["relativePath"], "assets/player.png");
        assert_eq!(assets[0]["references"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn mcp_stdio_lists_tools_with_structured_schemas() {
        let project = TempProject::new();
        project.write("tua.toml", "source = \"src\"\n");
        project.write("src/main.tua", "return true\n");
        let input = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities":{},
                "clientInfo":{"name":"test","version":"1"}
            }}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"tua_project_summary","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"shutdown"}),
        ]
        .into_iter()
        .map(|value| serde_json::to_string(&value).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
        let mut output = Vec::new();
        run_mcp_stdio(input.as_bytes(), &mut output, &project.root).unwrap();
        let responses = response_lines(&output);
        assert_eq!(responses.len(), 4);
        assert_eq!(
            responses[0]["result"]["protocolVersion"],
            MCP_PROTOCOL_VERSION
        );
        assert_eq!(
            responses[1]["result"]["tools"].as_array().map(Vec::len),
            Some(12)
        );
        assert!(responses[2]["result"]["structuredContent"]["cliPath"]
            .as_str()
            .is_some());
    }

    #[test]
    #[cfg(feature = "luau-migration-spike")]
    fn standalone_format_preview_uses_explicit_luau_and_preserves_workspace_confinement() {
        let project = TempProject::new();
        let source = "return if true then   1 else   2\n";
        let expected = "return if true then 1 else 2\n";
        project.write("snippet.luau", source);
        project.write("snippet.tua", source);
        project.write("legacy/tua.toml", "source = \".\"\n");
        project.write("legacy/snippet.tua", source);
        let responses = run_api(
            &project,
            vec![
                json!({"jsonrpc":"2.0", "id":1, "method":"tua.api/initialize", "params":{"capabilities":{"sourceContext":true}}}),
                json!({"jsonrpc":"2.0", "id":2, "method":"tua.api/formatPreview", "params":{"path":"snippet.luau"}}),
                json!({"jsonrpc":"2.0", "id":3, "method":"tua.api/formatPreview", "params":{"path":"snippet.tua", "language":"luau"}}),
                json!({"jsonrpc":"2.0", "id":4, "method":"tua.api/formatPreview", "params":{"path":"legacy/snippet.tua", "language":"luau"}}),
                json!({"jsonrpc":"2.0", "id":5, "method":"tua.api/formatPreview", "params":{"path":"../outside.luau"}}),
            ],
        );
        assert_eq!(responses[1]["result"]["formatted"], expected);
        assert_eq!(responses[2]["result"]["formatted"], expected);
        assert_eq!(responses[3]["error"]["code"], -32602);
        assert_eq!(responses[4]["error"]["code"], -32602);
        assert_eq!(
            std::fs::read_to_string(project.root.join("snippet.tua")).unwrap(),
            source
        );
    }

    #[test]
    fn dialogue_format_preview_requires_source_capability_and_never_writes() {
        let project = TempProject::new();
        project.write("tua.toml", "source = 'src'\n");
        let source = "  @dialogue 1\n  [start]\n  // @id hello\n  :  Hello (end)\n";
        project.write("src/scene.tdialogue", source);
        let denied = run_api(
            &project,
            vec![
                json!({"jsonrpc":"2.0", "id":1, "method":"tua.api/initialize", "params":{"capabilities":{}}}),
                json!({"jsonrpc":"2.0", "id":2, "method":"tua.api/formatPreview", "params":{"path":"src/scene.tdialogue"}}),
            ],
        );
        assert_eq!(denied[1]["error"]["code"], -32010);
        let allowed = run_api(
            &project,
            vec![
                json!({"jsonrpc":"2.0", "id":1, "method":"tua.api/initialize", "params":{"capabilities":{"sourceContext":true}}}),
                json!({"jsonrpc":"2.0", "id":2, "method":"tua.api/formatPreview", "params":{"path":"src/scene.tdialogue"}}),
            ],
        );
        assert_eq!(
            allowed[1]["result"]["formatted"],
            "@dialogue 1\n[start]\n// @id hello\n:  Hello (end)\n"
        );
        assert_eq!(
            std::fs::read_to_string(project.root.join("src/scene.tdialogue")).unwrap(),
            source
        );
    }

    fn run_api(project: &TempProject, messages: Vec<Value>) -> Vec<Value> {
        let input = messages
            .into_iter()
            .map(|value| serde_json::to_string(&value).unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let mut output = Vec::new();
        run_api_stdio(input.as_bytes(), &mut output, &project.root).unwrap();
        response_lines(&output)
    }

    fn response_lines(output: &[u8]) -> Vec<Value> {
        String::from_utf8(output.to_vec())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    struct TempProject {
        root: PathBuf,
    }

    impl TempProject {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let sequence = NEXT_TEMP_PROJECT_ID.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "tua-api-test-{}-{nonce}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&root).unwrap();
            Self { root }
        }

        fn write(&self, relative: &str, content: &str) {
            let path = self.root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(path, content).unwrap();
        }
    }

    #[test]
    fn temporary_api_projects_have_unique_roots() {
        let first = TempProject::new();
        let second = TempProject::new();
        assert_ne!(first.root, second.root);
    }

    impl Drop for TempProject {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}
