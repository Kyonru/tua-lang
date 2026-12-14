use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tua_core::{
    AnalysisCacheStats, AssistKind, InlineCompletionBudget, InlineCompletionOptions, InspectorItem,
    ModelCompletionRejectionReason, ModelCompletionValidationRequest, PreparedInlineCompletion,
    ProjectModel, SourcePosition, SourceSpan, DEFAULT_MODEL_CONTEXT_BYTES, MAX_MODEL_CONTEXT_BYTES,
};
#[cfg(not(feature = "luau-migration-spike"))]
use tua_core::{AssetInventory, RenameEdit};

use super::configuration::WorkspaceSettings;
#[cfg(not(feature = "luau-migration-spike"))]
use super::protocol::{
    call_hierarchy_identity_from_lsp, code_lens_resolve_data, completion_resolve_data,
    core_diagnostic_from_lsp_with_snapshot, lsp_asset_inventory_from_core,
    lsp_call_hierarchy_incoming_call, lsp_call_hierarchy_item, lsp_call_hierarchy_outgoing_call,
    lsp_code_action_from_core, lsp_code_lens_from_core, lsp_document_highlight_from_core,
    lsp_ecs_graph_from_core, lsp_inlay_hint_from_core, lsp_location_from_core,
    lsp_module_dependency_graph_from_core, lsp_object_pool_graph_from_core, lsp_reference_location,
    lsp_resolved_reference_code_lens, lsp_semantic_tokens_from_core, lsp_signal_graph_from_core,
    lsp_signature_help_from_core, lsp_workspace_edit, lsp_workspace_symbol_from_core,
};
use super::protocol::{
    completion_for_client, error_response, lsp_completion_from_core, lsp_diagnostic_from_core,
    lsp_document_link_from_core, lsp_document_symbol_from_core, lsp_folding_range_from_core,
    lsp_full_document_text_edit, lsp_hover_from_core, lsp_inline_completion_from_core,
    lsp_inspector_items_from_core, lsp_position_for_source, lsp_prepare_rename_from_core,
    lsp_range_for_source, lsp_resolved_completion_item, lsp_selection_range_from_core,
    lsp_semantic_token_data_from_core, lsp_semantic_token_delta, lsp_semantic_tokens,
    lsp_text_edit, lsp_type_explanation_from_core, publish_diagnostics, response,
    source_position_for_source, source_position_from_lsp, source_range_for_source,
    workspace_diagnostic_refresh_request, SourceRange,
};
use super::request_registry::{NotificationKind, RequestKind};
use super::uri::{
    path_from_uri, uri_from_path, workspace_folders_from_change, workspace_folders_from_initialize,
};
use super::{
    capabilities, LogVerbosity, LspServer, PendingDiagnostics, RequestLatencySample,
    ServerTraceLevel, TraceConfig, TraceLogCounts, SLOW_DIAGNOSTICS_DEBOUNCE,
};

const TRACE_LOG_SUMMARY_THRESHOLD: usize = 8;
const ACTIVE_EDIT_BACKGROUND_REQUEST_COOLDOWN: Duration = Duration::from_millis(1500);
// Adopted diagnostics are the single retained upstream check, not the
// legacy second-stage slow semantics pass. Coalesce a single input burst
// briefly while preserving cancellable worker dispatch and revision gates.
const ADOPTED_DIAGNOSTICS_COALESCE: Duration = Duration::from_millis(5);
const LOCAL_INLINE_COMPLETION_BUDGET: Duration = Duration::from_millis(10);

struct DocumentRequest<'a> {
    params: &'a Value,
    source: &'a str,
    uri: &'a str,
    path: PathBuf,
}

#[cfg(feature = "luau-migration-spike")]
#[path = "handlers_i18n.rs"]
mod i18n;

#[cfg(feature = "luau-migration-spike")]
#[path = "handlers_dialogue.rs"]
mod dialogue;

#[cfg(feature = "luau-migration-spike")]
#[path = "handlers_adopted_module_graph.rs"]
mod native_module_graph;

#[cfg(feature = "luau-migration-spike")]
#[path = "handlers_file_rename.rs"]
mod file_rename;

pub(super) struct RequestTrace {
    method: String,
    completion_context: Option<String>,
    definition_context: Option<String>,
    hover_context: Option<String>,
    background_skip_context: Option<String>,
    started: Option<Instant>,
}

pub(super) struct LocalInlineCompletionWork {
    prepared: Option<PreparedInlineCompletion>,
    position: Option<SourcePosition>,
    lsp_position: Option<Value>,
    options: InlineCompletionOptions,
    selected_completion: Option<Value>,
    document_version: Option<i64>,
    response_kind: InlineCompletionResponseKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InlineCompletionResponseKind {
    Custom,
    Standard,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct FileRename {
    old_path: PathBuf,
    new_path: PathBuf,
}

impl<'a> DocumentRequest<'a> {
    fn position(&self) -> Option<SourcePosition> {
        let position = self.params.get("position")?;
        if is_config_uri(self.uri) {
            // Configuration editor helpers already use UTF-16 columns.
            source_position_from_lsp(position)
        } else {
            source_position_for_source(self.source, position)
        }
    }
}

impl LocalInlineCompletionWork {
    fn empty(document_version: Option<i64>, response_kind: InlineCompletionResponseKind) -> Self {
        Self {
            prepared: None,
            position: None,
            lsp_position: None,
            options: InlineCompletionOptions::default(),
            selected_completion: None,
            document_version,
            response_kind,
        }
    }

    pub(super) fn execute(self, cancelled: &AtomicBool) -> Value {
        let profile_name = match self.response_kind {
            InlineCompletionResponseKind::Custom => "lsp.request tua/localInlineCompletion",
            InlineCompletionResponseKind::Standard => "lsp.request textDocument/inlineCompletion",
        };
        let _worker_profile = tua_core::profile::span(profile_name);
        let empty_response = match self.response_kind {
            InlineCompletionResponseKind::Custom => {
                empty_local_inline_completion(self.document_version)
            }
            InlineCompletionResponseKind::Standard => json!([]),
        };
        let (Some(prepared), Some(position), Some(lsp_position)) =
            (self.prepared, self.position, self.lsp_position)
        else {
            return empty_response;
        };
        let source = prepared.source();
        let budget = InlineCompletionBudget::new(LOCAL_INLINE_COMPLETION_BUDGET);
        let candidates = {
            let _profile = tua_core::profile::span("inline.request.core");
            prepared.complete(position, &self.options, &budget, cancelled)
        };
        let items = candidates
            .into_iter()
            .filter_map(|mut candidate| {
                let range = if let Some(selected) = self.selected_completion.as_ref() {
                    if candidate.range.start != position || candidate.range.end != position {
                        return None;
                    }
                    let selected_text = selected.get("text")?.as_str()?;
                    let selected_range = selected.get("range")?;
                    let selected_start = selected_range.get("start")?;
                    let selected_end = selected_range.get("end")?;
                    if !selected_completion_range_ends_at_cursor(
                        selected_start,
                        selected_end,
                        &lsp_position,
                    ) {
                        return None;
                    }
                    let start = exact_byte_offset_from_lsp_position(source, selected_start)?;
                    let cursor = exact_byte_offset_from_lsp_position(source, &lsp_position)?;
                    let end = exact_byte_offset_from_lsp_position(source, selected_end)?;
                    if start > cursor || end != cursor {
                        return None;
                    }
                    let replacement =
                        format!("{}{}", &source[start..cursor], candidate.insert_text);
                    if replacement == selected_text || !replacement.starts_with(selected_text) {
                        return None;
                    }
                    candidate.insert_text = replacement;
                    selected_range.clone()
                } else {
                    lsp_range_for_source(source, candidate.range)
                };

                Some(lsp_inline_completion_from_core(candidate, range))
            })
            .collect::<Vec<_>>();

        match self.response_kind {
            InlineCompletionResponseKind::Custom => json!({
                "documentVersion": self.document_version,
                "items": items
            }),
            InlineCompletionResponseKind::Standard => Value::Array(
                items
                    .into_iter()
                    .map(standard_inline_completion_item)
                    .collect(),
            ),
        }
    }
}

impl LspServer {
    pub(super) fn handle_message(&mut self, message: Value) -> Option<Vec<Value>> {
        let method = message.get("method").and_then(Value::as_str)?.to_owned();

        if message.get("id").is_some() {
            let (mut outbound, trace) = self.begin_request_trace(&message, &method);
            let response = self.execute_request(message, &method);

            outbound.extend(self.finish_request_trace(trace, &response));
            outbound.push(response);

            return Some(outbound);
        }

        let mut outbound = self.trace_log_messages(&message, &method, false);
        let detail_trace = self.notification_debug_message(&message, &method);
        let notifications = self.handle_notification(&message, &method);

        extend_optional(&mut outbound, detail_trace);
        if let Some(notifications) = notifications {
            outbound.extend(notifications);
        }

        (!outbound.is_empty()).then_some(outbound)
    }

    pub(super) fn begin_request_trace(
        &mut self,
        message: &Value,
        method: &str,
    ) -> (Vec<Value>, RequestTrace) {
        let completion_context = self.completion_debug_context(message, method);
        let definition_context = self.definition_debug_context(message, method);
        let hover_context = self.hover_debug_context(message, method);
        let background_skip_context = self.background_request_skip_debug_context(message, method);
        let started = Some(Instant::now());

        (
            self.trace_log_messages(message, method, true),
            RequestTrace {
                method: method.to_owned(),
                completion_context,
                definition_context,
                hover_context,
                background_skip_context,
                started,
            },
        )
    }

    pub(super) fn finish_request_trace(
        &mut self,
        trace: RequestTrace,
        response: &Value,
    ) -> Vec<Value> {
        let mut outbound = Vec::new();
        if let Some(started) = trace.started {
            self.record_request_latency(&trace.method, started.elapsed());
        }
        let completion_trace = trace.completion_context.and_then(|context| {
            trace.started.map(|started| {
                log_message_notification(
                    4,
                    format!(
                        "tua completion response: {context} items={} {} elapsedMs={}",
                        completion_response_item_count(response),
                        completion_response_label_sample(response),
                        started.elapsed().as_millis()
                    ),
                )
            })
        });
        let definition_trace = trace.definition_context.and_then(|context| {
            trace.started.map(|started| {
                log_message_notification(
                    4,
                    format!(
                        "tua definition response: {context} {} elapsedMs={}",
                        definition_response_target(response),
                        started.elapsed().as_millis()
                    ),
                )
            })
        });
        let hover_trace = trace.hover_context.and_then(|context| {
            trace.started.map(|started| {
                log_message_notification(
                    4,
                    format!(
                        "tua hover response: {context} {} elapsedMs={}",
                        hover_response_summary(response),
                        started.elapsed().as_millis()
                    ),
                )
            })
        });

        extend_optional(&mut outbound, completion_trace);
        extend_optional(&mut outbound, definition_trace);
        extend_optional(&mut outbound, hover_trace);
        extend_optional(
            &mut outbound,
            trace.background_skip_context.map(|context| {
                log_message_notification(
                    4,
                    format!("tua background request fast response during input backlog: {context}"),
                )
            }),
        );

        outbound
    }

    pub(super) fn execute_request(&mut self, message: Value, method: &str) -> Value {
        self.execute_request_with_cancellation(message, method, &AtomicBool::new(false))
    }

    pub(super) fn execute_request_with_cancellation(
        &mut self,
        message: Value,
        method: &str,
        cancelled: &AtomicBool,
    ) -> Value {
        let uri = message
            .get("params")
            .and_then(|params| request_document_uri(params, method));
        let tokens =
            super::scheduler::RequestCancellation::new(self.request_uses_luau(method, uri));
        self.execute_request_inner(message, method, cancelled, &tokens)
    }

    pub(super) fn request_uses_luau(&self, method: &str, uri: Option<&str>) -> bool {
        #[cfg(feature = "luau-migration-spike")]
        if (method == "textDocument/documentLink"
            || RequestKind::from_method(method)
                .and_then(stock_lua_navigation_operation)
                .is_some())
            && uri.is_some_and(|uri| {
                self.analysis
                    .stock_lua_workspace(&path_from_uri(uri))
                    .is_some()
            })
        {
            return true;
        }
        cfg!(feature = "luau-migration-spike")
            && matches!(
                method,
                "tua/moduleGraph"
                    | "workspace/symbol"
                    | "workspace/willRenameFiles"
                    | "tua/signalGraph"
                    | "tua/audioGraph"
                    | "tua/objectPoolGraph"
                    | "tua/ecsGraph"
            )
            || uri.is_some_and(|uri| self.analysis.is_luau_path(&path_from_uri(uri)))
            || (matches!(method, "tua/assetInventory" | "tua/localizationCatalog")
                && self.analysis.has_luau_projects())
    }

    pub(super) fn execute_request_with_tokens(
        &mut self,
        message: Value,
        method: &str,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        self.execute_request_inner(message, method, tokens, tokens)
    }

    fn execute_request_inner(
        &mut self,
        message: Value,
        method: &str,
        cancelled: &AtomicBool,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let _profile = tua_core::profile::span(format!("lsp.request {method}"));
        let id = message.get("id").cloned().unwrap_or(Value::Null);

        if let Some(result) = self.background_request_backlog_result(&message, method) {
            return response(id, result);
        }

        let Some(request) = RequestKind::from_method(method) else {
            return error_response(id, -32601, format!("method not found: {method}"));
        };

        let request_uri = message
            .get("params")
            .and_then(|params| request_document_uri(params, method));
        if request_uri.is_some_and(|uri| !self.analysis.contains_document(uri)) {
            match request {
                RequestKind::DocumentSymbol
                | RequestKind::DocumentHighlight
                | RequestKind::References
                | RequestKind::InlayHint => return response(id, json!([])),
                RequestKind::SemanticTokensFull
                | RequestKind::SemanticTokensDelta
                | RequestKind::SemanticTokensRange => return response(id, json!({"data": []})),
                _ => {}
            }
        }
        if let Some(uri) = request_uri.filter(|uri| is_config_uri(uri)) {
            match request {
                RequestKind::Diagnostic => {
                    return response(
                        id,
                        super::protocol::document_diagnostic_report(
                            self.configuration_diagnostics(uri),
                        ),
                    );
                }
                RequestKind::InlayHint => return response(id, json!([])),
                _ => {}
            }
        }
        if let Some(diagnostics) = request_uri.and_then(|uri| self.migration_diagnostics(uri)) {
            let result = if request == RequestKind::Diagnostic {
                super::protocol::document_diagnostic_report(diagnostics)
            } else {
                Value::Null
            };
            return response(id, result);
        }
        #[cfg(feature = "luau-migration-spike")]
        if request == RequestKind::LocalizationCatalog {
            return self.localization_catalog_response(id, &message);
        }
        #[cfg(feature = "luau-migration-spike")]
        if let Some(result) =
            self.documentation_annotation_response(&id, &message, request, cancelled)
        {
            return result;
        }
        #[cfg(feature = "luau-migration-spike")]
        if let Some(result) =
            self.stock_lua_navigation_response(&id, &message, request, cancelled, tokens)
        {
            return result;
        }
        let adopted_uri = request_uri.filter(|uri| {
            let path = path_from_uri(uri);
            #[cfg(feature = "luau-migration-spike")]
            if request == RequestKind::DocumentLink
                && self.analysis.stock_lua_workspace(&path).is_some()
            {
                return true;
            }
            self.analysis.is_luau_path(&path)
        });
        if adopted_uri.is_none()
            && ((matches!(
                request,
                RequestKind::IncomingCalls | RequestKind::OutgoingCalls
            ) && message.pointer("/params/item/data/nativeItem").is_some())
                || (request == RequestKind::CodeLensResolve
                    && message.pointer("/params/data/nativeLens").is_some())
                || (request == RequestKind::CompletionResolve
                    && message
                        .pointer("/params/data/tuaNativeCompletion")
                        .is_some()))
        {
            return error_response(
                id,
                -32801,
                "Native editor item workspace is no longer present".into(),
            );
        }
        if let Some(uri) = adopted_uri {
            // Tua's own configuration syntax is not the adopted language.
            // The config editor is a separate TOML feature, not a legacy type engine.
            if !(is_config_uri(uri)
                && matches!(
                    request,
                    RequestKind::Hover | RequestKind::Completion | RequestKind::CodeAction
                ))
            {
                return self.adopted_request_response(&message, request, cancelled, tokens);
            }
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        if request == RequestKind::AssetInventory && self.analysis.has_luau_projects() {
            return error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            );
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        if request == RequestKind::ModuleGraph && self.analysis.has_luau_projects() {
            return error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            );
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        if matches!(
            request,
            RequestKind::ObjectPoolGraph
                | RequestKind::EcsGraph
                | RequestKind::AudioGraph
                | RequestKind::SignalGraph
        ) && self.analysis.has_luau_projects()
        {
            return error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            );
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        if request == RequestKind::WillRenameFiles && self.analysis.has_luau_projects() {
            return error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            );
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        if request == RequestKind::WorkspaceSymbol && self.analysis.has_luau_projects() {
            return error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            );
        }
        if self.analysis.has_luau_projects()
            && adopted_uri.is_none()
            && !matches!(
                request,
                RequestKind::Initialize
                    | RequestKind::Shutdown
                    | RequestKind::ProjectLayout
                    | RequestKind::CacheStats
                    | RequestKind::Health
                    | RequestKind::CompletionResolve
                    | RequestKind::BuiltinDocument
                    | RequestKind::AssetInventory
                    | RequestKind::ModuleGraph
                    | RequestKind::EcsGraph
                    | RequestKind::ObjectPoolGraph
                    | RequestKind::AudioGraph
                    | RequestKind::SignalGraph
                    | RequestKind::WorkspaceSymbol
                    | RequestKind::WillRenameFiles
                    | RequestKind::ResetCompletionStats
            )
            && (request_uri.is_none() || !self.analysis.has_legacy_projects())
            && !(matches!(
                request,
                RequestKind::Formatting
                    | RequestKind::RangeFormatting
                    | RequestKind::OnTypeFormatting
            ) && request_uri.is_some_and(|uri| self.analysis.uses_luau_formatter(uri)))
        {
            // Workspace-wide results must not silently omit adopted modules.
            return error_response(
                id,
                -32601,
                "This workspace-wide editor query has not yet been migrated to upstream Luau"
                    .into(),
            );
        }
        match request {
            RequestKind::Initialize => {
                self.trace_config = trace_config_from_initialize(&message);
                self.workspace_folders = workspace_folders_from_initialize(&message);
                self.analysis
                    .reindex_workspace(&self.workspace_folders, &self.settings);
                if let Some(error) = self.analysis.project_model_error() {
                    return error_response(
                        id,
                        -32603,
                        format!("{}: {}", error.file.display(), error.message),
                    );
                }
                #[cfg(not(feature = "luau-migration-spike"))]
                if self.analysis.has_luau_projects() && !self.analysis.has_legacy_projects() {
                    return error_response(
                        id,
                        -32603,
                        "This server was built without upstream Luau support".into(),
                    );
                }
                #[cfg(not(feature = "luau-migration-spike"))]
                self.reset_workspace_warm_queue();
                self.reset_pattern_corpus_queue();
                self.client_watched_files_dynamic_registration =
                    client_supports_watched_files_dynamic_registration(&message);
                self.client_pull_diagnostics = client_supports_pull_diagnostics(&message);
                self.client_diagnostic_refresh = client_supports_diagnostic_refresh(&message);
                #[cfg(not(feature = "luau-migration-spike"))]
                {
                    self.client_inlay_hint_refresh =
                        client_supports_workspace_refresh(&message, "inlayHint");
                    self.client_semantic_tokens_refresh =
                        client_supports_workspace_refresh(&message, "semanticTokens");
                }
                self.client_completion_snippets = message
                    .pointer("/params/capabilities/textDocument/completion/completionItem/snippetSupport")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.client_completion_label_details =
                    client_supports_completion_label_details(&message);

                let mut result = capabilities::initialize_result(
                    self.client_pull_diagnostics,
                    self.client_completion_label_details,
                    !client_owns_combined_inline_completion_provider(&message),
                );
                if self.analysis.has_luau_projects() && !self.analysis.has_legacy_projects() {
                    capabilities::retain_adopted_capabilities(&mut result);
                }
                response(id, result)
            }
            RequestKind::Shutdown => {
                self.shutdown_requested = true;

                response(id, Value::Null)
            }
            RequestKind::Hover => {
                response(id, self.hover_response(&message).unwrap_or(Value::Null))
            }
            RequestKind::Completion => response(id, self.completion_response(&message)),
            RequestKind::CompletionResolve => {
                response(id, self.completion_resolve_response(message))
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::SignatureHelp => response(
                id,
                self.signature_help_response(&message)
                    .unwrap_or(Value::Null),
            ),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::SignatureHelp => response(id, Value::Null),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::Definition
            | RequestKind::TypeDefinition
            | RequestKind::PrepareRename
            | RequestKind::Rename => response(id, Value::Null),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::Implementation
            | RequestKind::References
            | RequestKind::DocumentLink
            | RequestKind::DocumentHighlight
            | RequestKind::CodeLens => response(id, json!([])),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::Definition => response(
                id,
                self.definition_response(&message).unwrap_or(Value::Null),
            ),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::TypeDefinition => response(
                id,
                self.type_definition_response(&message)
                    .unwrap_or(Value::Null),
            ),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::Implementation => response(id, self.implementation_response(&message)),
            RequestKind::Diagnostic => response(id, self.document_diagnostic_response(&message)),
            RequestKind::BuiltinDocument => response(
                id,
                self.builtin_document_response(&message)
                    .unwrap_or(Value::Null),
            ),
            RequestKind::ProjectLayout => response(id, self.project_layout_response(&message)),
            RequestKind::CacheStats => response(id, self.cache_stats_response()),
            RequestKind::Health => response(id, self.health_response()),
            RequestKind::ResetCompletionStats => {
                response(id, self.reset_completion_stats_response())
            }
            RequestKind::LocalInlineCompletion => response(
                id,
                self.local_inline_completion_response(&message, cancelled),
            ),
            RequestKind::StandardInlineCompletion => response(
                id,
                self.standard_inline_completion_response(&message, cancelled),
            ),
            RequestKind::InlineCompletionContext => response(
                id,
                self.inline_completion_context_response(&message, tokens),
            ),
            RequestKind::ValidateInlineCompletion => response(
                id,
                self.validate_inline_completion_response(&message, tokens),
            ),
            RequestKind::Inspect => response(id, self.inspector_response(&message)),
            RequestKind::DialoguePreview => response(id, self.dialogue_preview_response(&message)),
            RequestKind::ExplainType => response(id, self.type_explanation_response(&message)),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::AssetInventory => self.retained_asset_inventory_response(&message, tokens),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::AssetInventory => response(id, self.asset_inventory_response(&message)),
            RequestKind::LocalizationCatalog => self.localization_catalog_response(id, &message),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::ModuleGraph => self.retained_module_graph_response(id, tokens),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::ModuleGraph => response(id, self.module_dependency_graph_response()),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::EcsGraph | RequestKind::ObjectPoolGraph => self
                .retained_game_graph_response(id, request == RequestKind::ObjectPoolGraph, tokens),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::AudioGraph => self.retained_audio_graph_response(id, tokens),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::SignalGraph => self.retained_signal_graph_response(id, tokens),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::EcsGraph => response(id, self.ecs_graph_response()),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::ObjectPoolGraph => response(id, self.object_pool_graph_response()),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::AudioGraph => response(id, self.audio_graph_response()),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::SignalGraph => response(id, self.signal_graph_response()),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::PrepareCallHierarchy
            | RequestKind::IncomingCalls
            | RequestKind::OutgoingCalls => response(id, json!([])),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::PrepareCallHierarchy => {
                response(id, self.prepare_call_hierarchy_response(&message))
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::IncomingCalls => {
                response(id, self.call_hierarchy_incoming_response(&message))
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::OutgoingCalls => {
                response(id, self.call_hierarchy_outgoing_response(&message))
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::DocumentLink => response(id, self.document_link_response(&message)),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::DocumentHighlight => {
                response(id, self.document_highlight_response(&message))
            }
            RequestKind::DocumentSymbol => response(id, self.document_symbol_response(&message)),
            RequestKind::SelectionRange => response(id, self.selection_range_response(&message)),
            RequestKind::FoldingRange => response(id, self.folding_range_response(&message)),
            RequestKind::CodeAction => response(id, self.code_action_response(&message)),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::CodeLens => response(id, self.code_lens_response(&message)),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::CodeLensResolve => {
                if cancelled.load(Ordering::Acquire) {
                    error_response(id, -32800, "request cancelled".to_owned())
                } else {
                    response(id, message.get("params").cloned().unwrap_or(Value::Null))
                }
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::CodeLensResolve => {
                match self.code_lens_resolve_response(message, cancelled) {
                    Some(lens) => response(id, lens),
                    None => error_response(id, -32800, "request cancelled".to_owned()),
                }
            }
            RequestKind::Formatting => response(
                id,
                self.formatting_response(&message).unwrap_or(Value::Null),
            ),
            RequestKind::RangeFormatting => response(
                id,
                self.range_formatting_response(&message)
                    .unwrap_or(Value::Null),
            ),
            RequestKind::OnTypeFormatting => response(
                id,
                self.on_type_formatting_response(&message)
                    .unwrap_or(Value::Null),
            ),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::References => response(id, self.references_response(&message)),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::PrepareRename => response(
                id,
                self.prepare_rename_response(&message)
                    .unwrap_or(Value::Null),
            ),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::Rename => {
                response(id, self.rename_response(&message).unwrap_or(Value::Null))
            }
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::InlayHint => response(id, json!([])),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::InlayHint => response(id, self.inlay_hint_response(&message)),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::SemanticTokensFull
            | RequestKind::SemanticTokensDelta
            | RequestKind::SemanticTokensRange => {
                let Some(document) = self.document_request(&message) else {
                    return response(id, json!({"data": []}));
                };
                let tokens = self
                    .analysis
                    .stock_lua_semantic_tokens(&document.path)
                    .unwrap_or_default();
                self.authored_semantic_token_response(id, &document, request, tokens)
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::SemanticTokensFull => {
                response(id, self.semantic_tokens_full_response(&message))
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::SemanticTokensDelta => {
                response(id, self.semantic_tokens_delta_response(&message))
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::SemanticTokensRange => {
                response(id, self.semantic_tokens_range_response(&message))
            }
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::WorkspaceSymbol => {
                self.retained_workspace_symbol_response(&message, tokens)
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::WorkspaceSymbol => response(id, self.workspace_symbol_response(&message)),
            #[cfg(feature = "luau-migration-spike")]
            RequestKind::WillRenameFiles => self.retained_file_rename_response(&message, tokens),
            #[cfg(not(feature = "luau-migration-spike"))]
            RequestKind::WillRenameFiles => response(id, self.will_rename_files_response(&message)),
        }
    }

    fn adopted_request_response(
        &self,
        message: &Value,
        request: RequestKind,
        cancelled: &AtomicBool,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        if cancelled.load(std::sync::atomic::Ordering::Acquire) {
            return error_response(id, -32800, "request cancelled".into());
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        {
            let _ = (request, tokens);
            error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            )
        }
        #[cfg(feature = "luau-migration-spike")]
        {
            use tua_core::analysis::luau_spike::{
                LuauEditorOperation, LuauEditorOptions, LuauQuery, LuauStatus,
            };
            match request {
                RequestKind::ModuleGraph => self.retained_module_graph_response(id, tokens),
                RequestKind::ExplainType => self.adopted_type_explanation_response(message, tokens),
                RequestKind::Diagnostic => self.adopted_diagnostic_response(message, tokens, true),
                RequestKind::DialoguePreview => self.adopted_dialogue_preview(message, tokens),
                RequestKind::Inspect => self.adopted_inspector_response(message, tokens),
                RequestKind::LocalInlineCompletion => response(
                    id,
                    self.local_inline_completion_response(message, cancelled),
                ),
                RequestKind::StandardInlineCompletion => response(
                    id,
                    self.standard_inline_completion_response(message, cancelled),
                ),
                RequestKind::InlineCompletionContext => {
                    response(id, self.inline_completion_context_response(message, tokens))
                }
                RequestKind::ValidateInlineCompletion => response(
                    id,
                    self.validate_inline_completion_response(message, tokens),
                ),
                RequestKind::IncomingCalls | RequestKind::OutgoingCalls => {
                    self.adopted_hierarchy_followup(message, request, tokens)
                }
                RequestKind::DocumentLink => self.adopted_document_links(message, tokens),
                RequestKind::CodeLensResolve => self.adopted_code_lens_resolve(message, tokens),
                RequestKind::CompletionResolve => self.adopted_completion_resolve(message, tokens),
                RequestKind::CodeAction => self.adopted_code_actions_response(message, tokens),
                RequestKind::Formatting => {
                    response(id, self.formatting_response(message).unwrap_or(Value::Null))
                }
                RequestKind::RangeFormatting => response(
                    id,
                    self.range_formatting_response(message)
                        .unwrap_or(Value::Null),
                ),
                RequestKind::OnTypeFormatting => response(
                    id,
                    self.on_type_formatting_response(message)
                        .unwrap_or(Value::Null),
                ),
                RequestKind::DocumentSymbol
                | RequestKind::FoldingRange
                | RequestKind::SelectionRange
                | RequestKind::InlayHint
                | RequestKind::SemanticTokensFull
                | RequestKind::SemanticTokensDelta
                | RequestKind::SemanticTokensRange
                | RequestKind::CodeLens => self.adopted_document_response(message, request, tokens),
                RequestKind::Hover
                | RequestKind::Completion
                | RequestKind::Definition
                | RequestKind::TypeDefinition
                | RequestKind::Implementation
                | RequestKind::SignatureHelp
                | RequestKind::References
                | RequestKind::PrepareRename
                | RequestKind::Rename
                | RequestKind::DocumentHighlight
                | RequestKind::PrepareCallHierarchy => {
                    let Some(document) = self.document_request(message) else {
                        return error_response(id, -32602, "Expected open text document".into());
                    };
                    let Some(position) = document.position() else {
                        return error_response(id, -32602, "Invalid document position".into());
                    };
                    let Some(cancellation) = tokens.luau.as_ref() else {
                        return error_response(
                            id,
                            -32603,
                            "Could not allocate native Luau request cancellation".into(),
                        );
                    };
                    if document
                        .path
                        .extension()
                        .is_some_and(|extension| extension == "tdialogue")
                    {
                        return self.adopted_dialogue_response(
                            id,
                            &document,
                            request,
                            position,
                            cancellation,
                        );
                    }
                    let complete = matches!(request, RequestKind::Completion);
                    let operation = match request {
                        RequestKind::Definition => Some(LuauEditorOperation::Definition),
                        RequestKind::TypeDefinition => Some(LuauEditorOperation::TypeDefinition),
                        RequestKind::SignatureHelp => Some(LuauEditorOperation::Signature),
                        RequestKind::References => Some(LuauEditorOperation::References),
                        RequestKind::PrepareRename => Some(LuauEditorOperation::PrepareRename),
                        RequestKind::Rename => Some(LuauEditorOperation::Rename),
                        RequestKind::DocumentHighlight => {
                            Some(LuauEditorOperation::DocumentHighlights)
                        }
                        RequestKind::Implementation | RequestKind::PrepareCallHierarchy => {
                            Some(LuauEditorOperation::CallHierarchyPrepare)
                        }
                        _ => None,
                    };
                    let options = match request {
                        RequestKind::References => Some(LuauEditorOptions {
                            include_declaration: Some(
                                document
                                    .params
                                    .pointer("/context/includeDeclaration")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                            ),
                            ..Default::default()
                        }),
                        RequestKind::Rename => {
                            let Some(name) = document.params.get("newName").and_then(Value::as_str)
                            else {
                                return error_response(
                                    id,
                                    -32602,
                                    "Expected rename replacement identifier".into(),
                                );
                            };
                            Some(LuauEditorOptions {
                                new_name: Some(name.to_owned()),
                                ..Default::default()
                            })
                        }
                        _ => None,
                    };
                    let analysis = match self.analysis.luau_analysis(
                        &document.path,
                        &[LuauQuery {
                            id: "editor".into(),
                            position,
                            complete,
                            operation,
                            options,
                        }],
                        cancellation,
                    ) {
                        Ok(analysis) => analysis,
                        Err(error) => return adopted_error(id, error),
                    };
                    if analysis.analysis.status != LuauStatus::Checked {
                        let message = format!(
                            "Upstream Luau analysis did not return a checked editor result: {:?}",
                            analysis.analysis.status
                        );
                        return error_response(id, -32603, message);
                    }
                    if let Some(result) = self.adopted_i18n_response(
                        &id,
                        &document,
                        request,
                        position,
                        &analysis,
                        cancellation,
                    ) {
                        return result;
                    }
                    // Event strings use the same retained domain identities
                    // and actual checked payloads as the native contracts.
                    // Navigation/rename never consult the legacy checker.
                    let signals = &analysis.analysis.signal_catalog;
                    let signal_location = |path: &Path, span: SourceSpan| {
                        let source = self.analysis.luau_source_text(path)?;
                        Some(
                            json!({"uri": uri_from_path(path), "range": lsp_range_for_source(source, span)}),
                        )
                    };
                    match request {
                        RequestKind::Hover => {
                            if let Some(hover) = signals.hover(&document.path, position) {
                                return response(id, lsp_hover_from_core(hover, document.source));
                            }
                        }
                        RequestKind::Completion => {
                            if let Some(completions) =
                                signals.completions(&document.path, document.source, position)
                            {
                                return self.adopted_resolved_completions(
                                    id,
                                    &document,
                                    position,
                                    completions,
                                );
                            }
                        }
                        RequestKind::Definition => {
                            if let Some(definitions) = signals.definitions(&document.path, position)
                            {
                                let Some(locations) = definitions
                                    .into_iter()
                                    .map(|definition| {
                                        signal_location(&definition.path, definition.span)
                                    })
                                    .collect::<Option<Vec<_>>>()
                                else {
                                    return error_response(
                                        id,
                                        -32603,
                                        "Missing current Signal declaration source".into(),
                                    );
                                };
                                return response(
                                    id,
                                    match locations.len() {
                                        0 => Value::Null,
                                        1 => locations.into_iter().next().unwrap(),
                                        _ => Value::Array(locations),
                                    },
                                );
                            }
                        }
                        RequestKind::References | RequestKind::DocumentHighlight => {
                            let include_declaration = request == RequestKind::DocumentHighlight
                                || document
                                    .params
                                    .pointer("/context/includeDeclaration")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false);
                            if let Some(references) =
                                signals.references(&document.path, position, include_declaration)
                            {
                                if request == RequestKind::DocumentHighlight {
                                    let items = references.into_iter().filter(|reference| reference.path == document.path)
                                        .map(|reference| json!({"range": lsp_range_for_source(document.source, reference.span), "kind": 1}))
                                        .collect::<Vec<_>>();
                                    return response(id, json!(items));
                                }
                                let Some(locations) = references
                                    .into_iter()
                                    .map(|reference| {
                                        signal_location(&reference.path, reference.span)
                                    })
                                    .collect::<Option<Vec<_>>>()
                                else {
                                    return error_response(
                                        id,
                                        -32603,
                                        "Missing current Signal reference source".into(),
                                    );
                                };
                                return response(id, json!(locations));
                            }
                        }
                        RequestKind::PrepareRename => {
                            if let Some(target) = signals.prepare_rename(&document.path, position) {
                                return response(
                                    id,
                                    lsp_prepare_rename_from_core(target, document.source),
                                );
                            }
                        }
                        RequestKind::Rename
                            if signals.prepare_rename(&document.path, position).is_some() =>
                        {
                            let Some(new_name) =
                                document.params.get("newName").and_then(Value::as_str)
                            else {
                                return error_response(
                                    id,
                                    -32602,
                                    "Expected Signal event replacement".into(),
                                );
                            };
                            let Some(edit) = signals.rename(&document.path, position, new_name)
                            else {
                                return response(id, Value::Null);
                            };
                            let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                            for edit in edit.edits {
                                let Some(source) = self.analysis.luau_source_text(&edit.path)
                                else {
                                    return error_response(
                                        id,
                                        -32603,
                                        "Missing current Signal rename source".into(),
                                    );
                                };
                                changes.entry(uri_from_path(&edit.path)).or_default().push(json!({
                                        "range": lsp_range_for_source(source, edit.span), "newText": edit.new_text,
                                    }));
                            }
                            return response(id, json!({"changes": changes}));
                        }
                        _ => {}
                    }
                    // Source-owned shader contracts are selected by the
                    // actual upstream receiver identity. Reuse the same
                    // captured GLSL/include model as native diagnostics;
                    // no legacy semantic snapshot or request-time asset IO.
                    let shader = &analysis.shader_catalog;
                    let sends = &analysis.analysis.shader_sends;
                    match request {
                        RequestKind::Hover => {
                            if let Some(hover) = shader.hover(document.source, position, sends) {
                                return response(id, lsp_hover_from_core(hover, document.source));
                            }
                        }
                        RequestKind::Completion => {
                            if let Some(completions) =
                                shader.completions(document.source, position, sends)
                            {
                                return self.adopted_resolved_completions(
                                    id,
                                    &document,
                                    position,
                                    completions,
                                );
                            }
                        }
                        RequestKind::Definition => {
                            let definitions = shader.definitions(document.source, position, sends);
                            if !definitions.is_empty() {
                                let locations = definitions.into_iter().filter_map(|definition| {
                                    let range = if let Some(source) = self.analysis.luau_source_text(&definition.path) {
                                        super::protocol::lsp_range_for_source(source, definition.span)
                                    } else {
                                        let position = |position: SourcePosition| {
                                            let line = shader.definition_source_line(&definition.path, position.line)?;
                                            let character: usize = line.chars().take(position.column.saturating_sub(1))
                                                .map(char::len_utf16).sum();
                                            Some(json!({"line": position.line.saturating_sub(1), "character": character}))
                                        };
                                        json!({"start": position(definition.span.start)?, "end": position(definition.span.end)?})
                                    };
                                    Some(json!({"uri": super::uri::uri_from_path(&definition.path), "range": range}))
                                }).collect::<Vec<_>>();
                                return response(
                                    id,
                                    match locations.len() {
                                        0 => Value::Null,
                                        1 => locations.into_iter().next().unwrap(),
                                        _ => Value::Array(locations),
                                    },
                                );
                            }
                        }
                        _ => {}
                    }
                    // General asset facts come from the same checked
                    // loader identity and captured index as CLI/API/MCP.
                    match request {
                        RequestKind::Hover => {
                            if let Some(hover) =
                                self.analysis.adopted_asset_hover(&analysis, position)
                            {
                                return response(id, lsp_hover_from_core(hover, document.source));
                            }
                        }
                        RequestKind::Completion => {
                            if let Some(completions) =
                                self.analysis.adopted_asset_completions(&analysis, position)
                            {
                                return self.adopted_resolved_completions(
                                    id,
                                    &document,
                                    position,
                                    completions,
                                );
                            }
                        }
                        RequestKind::Definition => {
                            if let Some(definition) =
                                self.analysis.adopted_asset_definition(&analysis, position)
                            {
                                // Binary asset navigation targets the actual
                                // indexed file entry, not a typed declaration.
                                return response(
                                    id,
                                    json!({"uri":uri_from_path(&definition.path),
                                    "range":lsp_range_for_source("",definition.span)}),
                                );
                            }
                        }
                        RequestKind::References => {
                            match self.analysis.adopted_asset_references(
                                &analysis,
                                position,
                                cancellation,
                            ) {
                                Ok(Some(references)) => {
                                    return self.asset_reference_response(id, references);
                                }
                                Ok(None) => {}
                                Err(error) => return adopted_error(id, error),
                            }
                        }
                        _ => {}
                    }
                    let Some(query) = analysis
                        .analysis
                        .queries
                        .iter()
                        .find(|query| query.id == "editor")
                    else {
                        return error_response(id, -32603, "Missing native editor result".into());
                    };
                    if let Some(field) = &query.schema_field {
                        if request == RequestKind::Definition {
                            if let Some((uri, source, span)) = field.document() {
                                return response(
                                    id,
                                    json!({"uri":uri, "range":
                                    super::protocol::lsp_range_for_source(&source, span)}),
                                );
                            }
                        }
                        if request == RequestKind::Hover {
                            return response(
                                id,
                                json!({"contents":{"kind":"markdown","value":
                                format!("```luau\n(field) {}: {}\n```",field.field,field.ty)},
                                "range":field.span.to_source_span(document.source)
                                    .map(|span|super::protocol::lsp_range_for_source(document.source,span))}),
                            );
                        }
                    }
                    if let Some(details) = query.details.as_ref() {
                        if request == RequestKind::Definition
                            && matches!(details,
                                tua_core::analysis::luau_spike::LuauQueryDetails::Definition {
                                    locations, ..
                                } if locations.is_empty())
                        {
                            if let Some((uri, source, span)) = query.love_catalog_definition() {
                                return response(
                                    id,
                                    json!({
                                        "uri": uri,
                                        "range": lsp_range_for_source(&source, span),
                                    }),
                                );
                            }
                        }
                        if request == RequestKind::Implementation {
                            use tua_core::analysis::luau_spike::{
                                LuauEditorLocation, LuauQueryDetails,
                            };
                            let LuauQueryDetails::CallHierarchyPrepare { items } = details else {
                                return error_response(
                                    id,
                                    -32603,
                                    "Missing checked function origins".into(),
                                );
                            };
                            // The checked call graph already qualifies actual function
                            // values and their authored declarations at this cursor.
                            let locations = items
                                .iter()
                                .map(|item| {
                                    self.adopted_location(&LuauEditorLocation {
                                        module: item.module.clone(),
                                        span: item.selection_range,
                                        module_entry: false,
                                    })
                                })
                                .collect::<Result<Vec<_>, _>>();
                            return match locations {
                                Ok(locations) => response(id, json!(locations)),
                                Err(error) => error_response(id, -32603, error),
                            };
                        }
                        // This final ordinary native branch is distinct
                        // from Signal, shader, asset and builtin-schema
                        // navigation above. Only complete actual authored
                        // locations qualify exact definition presentation.
                        if request == RequestKind::Definition
                            && matches!(details,
                                tua_core::analysis::luau_spike::LuauQueryDetails::Definition {
                                    locations, omitted_targets
                                } if !locations.is_empty() && omitted_targets.is_empty())
                        {
                            tokens.qualify_native_presentation_memo();
                        }
                        return self.adopted_details_response(id, details, document.source);
                    }
                    if complete {
                        let mut items = query
                            .ordered_completions()
                            .into_iter()
                            .filter_map(|(label, ty)| {
                                let facts = query.completion_metadata.get(label)?;
                                let mut item = super::protocol::lsp_native_completion_item(
                                    label,
                                    ty.as_deref(),
                                    facts,
                                    document.source,
                                    self.client_completion_snippets,
                                    self.client_completion_label_details,
                                )?;
                                item["data"] = json!({
                                    "tuaNativeCompletion": true,
                                    "tuaNativeRevision": self.analysis.revision(),
                                    "uri": document.uri,
                                    "position": lsp_position_for_source(document.source, position),
                                    "label": label
                                });
                                Some(item)
                            })
                            .collect::<Vec<_>>();
                        let mut incomplete = query.completion_incomplete;
                        let imports = if let Some(context) = &query.type_import_context {
                            let (imports, limited) = match self
                                .analysis
                                .adopted_type_import_completions(&analysis, context, cancellation)
                            {
                                Ok(imports) => imports,
                                Err(error) => return adopted_error(id, error),
                            };
                            Some((context.replace, imports, limited))
                        } else if let Some(context) = &query.value_import_context {
                            let (imports, limited) = match self
                                .analysis
                                .adopted_value_import_completions(&analysis, context, cancellation)
                            {
                                Ok(imports) => imports,
                                Err(error) => return adopted_error(id, error),
                            };
                            Some((context.replace, imports, limited))
                        } else {
                            None
                        };
                        if let Some((replace, imports, limited)) = imports {
                            incomplete |= limited;
                            let replacement = replace.to_source_span(document.source);
                            for mut completion in imports {
                                if query.completions.contains_key(&completion.label)
                                    || completion.module_path.as_ref().is_some_and(|path| {
                                        self.settings.is_ignored(path, &self.workspace_folders)
                                    })
                                {
                                    continue;
                                }
                                let mut item = lsp_completion_from_core(
                                    document.uri,
                                    position,
                                    completion.clone(),
                                    replacement,
                                    self.client_completion_label_details,
                                    document.source,
                                );
                                item["data"]["tuaNativeCompletion"] = json!(true);
                                item["data"]["tuaNativeRevision"] = json!(self.analysis.revision());
                                item["data"]["tuaNativeResolvedImport"] = json!(true);
                                item["data"]["position"] =
                                    lsp_position_for_source(document.source, position);
                                if item.get("labelDetails").is_some() {
                                    completion.detail = None;
                                }
                                items.push(lsp_resolved_completion_item(
                                    item,
                                    Some(completion),
                                    document.source,
                                ));
                            }
                        }
                        items.extend(self.native_multi_token_completions(
                            &document,
                            position,
                            items.len(),
                            cancellation,
                        ));
                        response(
                            id,
                            json!({"isIncomplete":incomplete,
                                "usageRankingLimited":query.usage_ranking_limited,"items":items}),
                        )
                    } else {
                        self.checked_hover_response(
                            id,
                            query,
                            document.source,
                            analysis.authored_module_link_at(
                                &document.path,
                                document.source,
                                position,
                            ),
                        )
                    }
                }
                _ => error_response(
                    id,
                    -32601,
                    "This editor query has not yet been migrated to upstream Luau".into(),
                ),
            }
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn native_multi_token_completions(
        &self,
        document: &DocumentRequest<'_>,
        position: SourcePosition,
        primary_candidates: usize,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Vec<Value> {
        let config = self.settings.completion_multi_token_config();
        if !config.enabled || config.max_suggestions == 0 {
            return Vec::new();
        }
        let insertion = SourceSpan {
            start: position,
            end: position,
        };
        tua_core::completion::multitoken::complete_luau_multi_token_source(
            document.source,
            position,
            primary_candidates,
            &config,
            !self.analysis.is_stock_lua_document(&document.path),
            cancellation,
        )
        .into_iter()
        .enumerate()
        .map(|(index, suggestion)| {
            let item = lsp_completion_from_core(
                document.uri,
                position,
                suggestion.clone(),
                Some(insertion),
                self.client_completion_label_details,
                document.source,
            );
            let mut item = lsp_resolved_completion_item(item, Some(suggestion), document.source);
            if let Some(item) = item.as_object_mut() {
                item.remove("data");
                item.insert("sortText".into(), json!(format!("z{index:04}")));
            }
            item
        })
        .collect()
    }

    #[cfg(feature = "luau-migration-spike")]
    fn documentation_annotation_response(
        &self,
        id: &Value,
        message: &Value,
        request: RequestKind,
        cancelled: &AtomicBool,
    ) -> Option<Value> {
        if !matches!(request, RequestKind::Hover | RequestKind::Completion) {
            return None;
        }
        let document = self.document_request(message)?;
        let position = document.position()?;
        if cancelled.load(Ordering::Acquire) {
            return Some(error_response(
                id.clone(),
                -32800,
                "request cancelled".into(),
            ));
        }
        if request == RequestKind::Hover {
            let hover = self
                .analysis
                .documentation_annotation_hover(&document.path, position)?;
            Some(response(
                id.clone(),
                lsp_hover_from_core(hover, document.source),
            ))
        } else {
            let completions = self
                .analysis
                .documentation_annotation_completions(&document.path, position)?;
            Some(self.adopted_resolved_completions(id.clone(), &document, position, completions))
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn stock_lua_navigation_response(
        &self,
        id: &Value,
        message: &Value,
        request: RequestKind,
        cancelled: &AtomicBool,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Option<Value> {
        use tua_core::analysis::luau_spike::LuauEditorOptions;
        let operation = stock_lua_navigation_operation(request);
        if operation.is_none() && request != RequestKind::Hover {
            return None;
        }
        let document = self.document_request(message)?;
        let position = document.position()?;
        if cancelled.load(Ordering::Acquire) {
            return Some(error_response(
                id.clone(),
                -32800,
                "request cancelled".into(),
            ));
        }
        if matches!(
            request,
            RequestKind::Hover | RequestKind::Definition | RequestKind::References
        ) {
            let cancellation = tokens.luau.as_ref()?;
            let metadata = match self.analysis.stock_luajit_asset_metadata(
                &document.path,
                position,
                cancellation,
            ) {
                Ok(metadata) => metadata,
                Err(error) => return Some(adopted_error(id.clone(), error)),
            };
            if let Some(metadata) = metadata {
                return Some(match request {
                    RequestKind::Hover => response(
                        id.clone(),
                        lsp_hover_from_core(tua_core::Hover {
                            is_markdown: true,
                            contents: metadata.hover_markdown(),
                            span: Some(metadata.span),
                            documentation: None,
                            context: Vec::new(),
                        }, document.source),
                    ),
                    RequestKind::Definition => response(
                        id.clone(),
                        self.analysis.indexed_asset_definition(&metadata).map_or(Value::Null, |definition| {
                            json!({"uri": uri_from_path(&definition.path), "range": lsp_range_for_source("", definition.span)})
                        }),
                    ),
                    RequestKind::References => {
                        match self.analysis.stock_lua_asset_references(&document.path, &metadata, cancellation) {
                            Ok(references) => self.asset_reference_response(id.clone(), references),
                            Err(error) => adopted_error(id.clone(), error),
                        }
                    }
                    _ => return None,
                });
            }
        }
        if request == RequestKind::Hover {
            let binding = match self.analysis.stock_luajit_literal_binding(
                &document.path,
                position,
                tokens.luau.as_ref()?,
            ) {
                Ok(binding) => binding?,
                Err(error) => return Some(adopted_error(id.clone(), error)),
            };
            return Some(response(
                id.clone(),
                json!({
                    "contents": {"kind": "markdown", "value": format!("```luau\n{}: {}\n```", binding.name, binding.ty)},
                    "range": lsp_range_for_source(document.source, binding.selection),
                }),
            ));
        }
        let operation = operation?;
        let options = match request {
            RequestKind::References => Some(LuauEditorOptions {
                include_declaration: Some(
                    document
                        .params
                        .pointer("/context/includeDeclaration")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                ),
                ..Default::default()
            }),
            RequestKind::Rename => Some(LuauEditorOptions {
                new_name: Some(document.params.get("newName")?.as_str()?.to_owned()),
                ..Default::default()
            }),
            _ => None,
        };
        let details = self.analysis.stock_lua_annotation_query(
            &document.path,
            position,
            operation,
            options.as_ref(),
        );
        let details = match details {
            Some(details) => details,
            None => match self.analysis.stock_luajit_lexical_query(
                &document.path,
                position,
                operation,
                options.as_ref(),
                tokens.luau.as_ref()?,
            )? {
                Ok(details) => details?,
                Err(error) => return Some(adopted_error(id.clone(), error)),
            },
        };
        Some(if cancelled.load(Ordering::Acquire) {
            error_response(id.clone(), -32800, "request cancelled".into())
        } else {
            self.adopted_details_response(id.clone(), &details, document.source)
        })
    }

    #[cfg(feature = "luau-migration-spike")]
    fn asset_reference_response(&self, id: Value, references: Vec<tua_core::Reference>) -> Value {
        let locations = references
            .into_iter()
            .map(|reference| {
                let source = self.analysis.luau_source_text(&reference.path)?;
                Some(json!({
                    "uri": uri_from_path(&reference.path),
                    "range": lsp_range_for_source(source, reference.span),
                }))
            })
            .collect::<Option<Vec<_>>>();
        match locations {
            Some(locations) => response(id, json!(locations)),
            None => error_response(id, -32603, "Missing current asset reference source".into()),
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_completion_resolve(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::{LuauQuery, LuauStatus};
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(mut item) = message.get("params").cloned() else {
            return error_response(id, -32602, "Expected a native completion item".into());
        };
        if item
            .pointer("/data/tuaNativeRevision")
            .and_then(Value::as_u64)
            != Some(self.analysis.revision())
        {
            return error_response(id, -32801, "Native completion item is stale".into());
        }
        let Some(uri) = item.pointer("/data/uri").and_then(Value::as_str) else {
            return error_response(id, -32602, "Missing native completion document".into());
        };
        let path = path_from_uri(uri);
        let Some(source) = self.analysis.luau_source_text(&path) else {
            return error_response(
                id,
                -32801,
                "Native completion source is no longer present".into(),
            );
        };
        let Some(position) = item
            .pointer("/data/position")
            .and_then(|position| source_position_for_source(source, position))
        else {
            return error_response(id, -32602, "Invalid native completion selection".into());
        };
        let Some(label) = item
            .pointer("/data/label")
            .and_then(Value::as_str)
            .filter(|label| item.get("label").and_then(Value::as_str) == Some(*label))
            .map(str::to_owned)
        else {
            return error_response(id, -32602, "Missing native completion identity".into());
        };
        if item
            .pointer("/data/tuaNativeResolvedImport")
            .and_then(Value::as_bool)
            == Some(true)
        {
            if let Some(detail) = item.pointer("/labelDetails/description").cloned() {
                item["detail"] = detail;
            }
            return response(id, item);
        }
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native Luau cancellation".into());
        };
        // Query the same retained frontend at the exact current cursor.
        // Resolve adds documentation only; edits and sorting never change.
        let analysis = match self.analysis.luau_analysis(
            &path,
            &[LuauQuery {
                id: "completion-resolve".into(),
                position,
                complete: true,
                operation: None,
                options: None,
            }],
            cancellation,
        ) {
            Ok(analysis) => analysis,
            Err(error) => return adopted_error(id, error),
        };
        if analysis.analysis.status != LuauStatus::Checked {
            return error_response(
                id,
                -32803,
                format!(
                    "Native completion resolve is unqualified: {:?}",
                    analysis.analysis.status
                ),
            );
        }
        let Some(result) = analysis.analysis.queries.first() else {
            return error_response(
                id,
                -32603,
                "Missing native completion resolve result".into(),
            );
        };
        let Some(facts) = result.completion_metadata.get(&label) else {
            return error_response(
                id,
                -32803,
                "Native completion identity is no longer qualified".into(),
            );
        };
        if let Some(documentation) = facts.documentation() {
            item["documentation"] = json!({"kind":"markdown","value":documentation});
        }
        if let Some(detail) = result.completions.get(&label).and_then(Option::as_deref) {
            item["detail"] = json!(detail);
        }
        response(id, item)
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_resolved_completions(
        &self,
        id: Value,
        document: &DocumentRequest<'_>,
        position: SourcePosition,
        completions: Vec<tua_core::Completion>,
    ) -> Value {
        let metadata = completions
            .iter()
            .map(|item| {
                (
                    item.label.clone(),
                    (item.detail.clone(), item.documentation.clone()),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut items = lsp_completion_array(
            document.uri,
            position,
            document.source,
            completions,
            self.client_completion_label_details,
            self.client_completion_snippets,
        );
        if let Some(items) = items.as_array_mut() {
            for item in items {
                let label = item
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if let Some((detail, documentation)) = metadata.get(label) {
                    if let Some(detail) = detail {
                        item["detail"] = json!(detail);
                    }
                    if let Some(documentation) = documentation {
                        item["documentation"] =
                            json!({"kind": "markdown", "value": documentation} );
                    }
                }
                // These items are already resolved; do not
                // route a later resolve through legacy data.
                if let Some(object) = item.as_object_mut() {
                    object.remove("data");
                }
            }
        }
        response(id, json!({"isIncomplete": false, "items": items}))
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_document_response(
        &self,
        message: &Value,
        request: RequestKind,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::{
            LuauEditorOperation, LuauEditorOptions, LuauError, LuauQuery, LuauQueryDetails,
            LuauStatus,
        };
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(document) = self.document_request(message) else {
            return error_response(id, -32602, "Expected open text document".into());
        };
        let operation = match request {
            RequestKind::DocumentSymbol => LuauEditorOperation::DocumentSymbols,
            RequestKind::FoldingRange => LuauEditorOperation::FoldingRanges,
            RequestKind::SelectionRange => LuauEditorOperation::SelectionRange,
            RequestKind::InlayHint => LuauEditorOperation::InlayHints,
            RequestKind::CodeLens => LuauEditorOperation::CodeLenses,
            RequestKind::SemanticTokensFull
            | RequestKind::SemanticTokensDelta
            | RequestKind::SemanticTokensRange => LuauEditorOperation::SemanticTokens,
            _ => unreachable!("not an adopted document operation"),
        };
        let mut options = None;
        let positions = if operation == LuauEditorOperation::SelectionRange {
            let Some(positions) = document.params.get("positions").and_then(Value::as_array) else {
                return error_response(id, -32602, "Expected selection positions".into());
            };
            if positions.len() > 64 {
                return error_response(id, -32602, "Too many selection positions".into());
            }
            let Some(positions) = positions
                .iter()
                .map(|position| source_position_for_source(document.source, position))
                .collect::<Option<Vec<_>>>()
            else {
                return error_response(id, -32602, "Invalid selection position".into());
            };
            if positions.is_empty() {
                return response(id, json!([]));
            }
            positions
        } else {
            if operation == LuauEditorOperation::InlayHints
                || request == RequestKind::SemanticTokensRange
            {
                let Some(range) = document
                    .params
                    .get("range")
                    .and_then(|range| source_range_for_source(document.source, range))
                else {
                    return error_response(id, -32602, "Expected native editor query range".into());
                };
                options = Some(LuauEditorOptions {
                    range: Some(SourceSpan {
                        start: range.start,
                        end: range.end,
                    }),
                    ..Default::default()
                });
            }
            vec![SourcePosition { line: 1, column: 1 }]
        };
        if document
            .path
            .extension()
            .is_some_and(|extension| extension == "tdialogue")
        {
            return self.adopted_dialogue_structure(id, &document, request, &positions);
        }
        if self.analysis.is_stock_lua_document(&document.path) {
            let result = match request {
                RequestKind::DocumentSymbol => Some(self.document_symbol_response(message)),
                RequestKind::FoldingRange => Some(self.folding_range_response(message)),
                RequestKind::SelectionRange => {
                    Some(self.selection_ranges_for_document(&document, &positions))
                }
                _ => None,
            };
            if let Some(result) = result {
                return response(id, result);
            }
        }
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native Luau cancellation".into());
        };
        let queries = positions
            .iter()
            .enumerate()
            .map(|(index, position)| LuauQuery {
                id: format!("document-{index}"),
                position: *position,
                complete: false,
                operation: Some(operation),
                options: options.clone(),
            })
            .collect::<Vec<_>>();
        let analysis = match self
            .analysis
            .luau_analysis(&document.path, &queries, cancellation)
        {
            Ok(analysis) => analysis,
            Err(error) => {
                let runtime_source = matches!(&error, LuauError::LuaRuntime { .. })
                    || matches!(&error, LuauError::DomainRejected(diagnostics) if diagnostics.iter().any(|diagnostic|
                        diagnostic.file == document.path
                            && diagnostic.code == Some(tua_core::DiagnosticCode::TYPE_UNPARSED_MODULE)));
                if operation == LuauEditorOperation::SemanticTokens && runtime_source {
                    if let Some(tokens) = self.analysis.stock_lua_semantic_tokens(&document.path) {
                        if cancellation.is_cancelled() {
                            return adopted_error(id, LuauError::Cancelled);
                        }
                        return self
                            .authored_semantic_token_response(id, &document, request, tokens);
                    }
                }
                if operation == LuauEditorOperation::InlayHints && runtime_source {
                    if let Some(hints) = options.as_ref().and_then(|options| {
                        self.analysis
                            .stock_lua_literal_inlay_hints(&document.path, options.range?)
                    }) {
                        if cancellation.is_cancelled() {
                            return adopted_error(id, LuauError::Cancelled);
                        }
                        return self.adopted_details_response(
                            id,
                            &LuauQueryDetails::InlayHints { hints },
                            document.source,
                        );
                    }
                }
                return adopted_error(id, error);
            }
        };
        if analysis.analysis.status != LuauStatus::Checked {
            return error_response(
                id,
                -32603,
                format!(
                    "Upstream Luau document query is unqualified: {:?}",
                    analysis.analysis.status
                ),
            );
        }
        if operation == LuauEditorOperation::SelectionRange {
            let mut selections = Vec::new();
            for query in &queries {
                let Some(LuauQueryDetails::SelectionRange { ranges }) = analysis
                    .analysis
                    .queries
                    .iter()
                    .find(|result| result.id == query.id)
                    .and_then(|result| result.details.as_ref())
                else {
                    return error_response(
                        id,
                        -32603,
                        "Missing native selection query result".into(),
                    );
                };
                let mut parent = None;
                for range in ranges.iter().rev() {
                    let Some(span) = range.to_source_span(document.source) else {
                        return error_response(id, -32603, "Invalid native selection range".into());
                    };
                    let mut selection =
                        json!({"range":lsp_range_for_source(document.source, span)});
                    if let Some(parent) = parent {
                        selection["parent"] = parent;
                    }
                    parent = Some(selection);
                }
                // LSP requires one result per cursor. No containing AST node
                // (e.g. trailing whitespace) selects only the cursor itself.
                selections.push(parent.unwrap_or_else(|| {
                    json!({
                        "range":lsp_range_for_source(document.source, SourceSpan {
                            start:query.position,end:query.position
                        })
                    })
                }));
            }
            response(id, json!(selections))
        } else {
            match analysis
                .analysis
                .queries
                .first()
                .and_then(|query| query.details.as_ref())
            {
                Some(LuauQueryDetails::SemanticTokens { tokens }) => {
                    let Some(tokens) =
                        tua_core::analysis::luau_spike::LuauSemanticToken::to_core_tokens(
                            tokens,
                            document.source,
                        )
                    else {
                        return error_response(
                            id,
                            -32603,
                            "Invalid native semantic token coordinates".into(),
                        );
                    };
                    self.authored_semantic_token_response(id, &document, request, tokens)
                }
                Some(LuauQueryDetails::CodeLenses { lenses }) => {
                    use tua_core::analysis::luau_spike::LuauCodeLensKind;
                    let mut result = Vec::with_capacity(lenses.len());
                    for lens in lenses {
                        let Some(span) = lens.span.to_source_span(document.source) else {
                            return error_response(
                                id,
                                -32603,
                                "Invalid native code lens span".into(),
                            );
                        };
                        result.push(json!({
                            "range": lsp_range_for_source(document.source, span),
                            "data": {
                                "kind": "references",
                                "symbolKind": match lens.kind {
                                    LuauCodeLensKind::ExportedFunction => "exportedFunction",
                                    LuauCodeLensKind::TypeAlias => "typeAlias",
                                },
                                "uri": document.uri,
                                "position": lsp_position_for_source(document.source, span.start),
                                "name": lens.name,
                                "tuaNativeRevision": self.analysis.revision(),
                                "nativeLens": lens
                            }
                        }));
                    }
                    response(id, json!(result))
                }
                Some(details) => {
                    if matches!(details, LuauQueryDetails::InlayHints { .. })
                        && analysis.analysis.diagnostics.is_empty()
                        && analysis.analysis.projection_diagnostics.is_empty()
                        && analysis.analysis.unresolved_requires.is_empty()
                        && analysis.analysis.unqualified_domains.is_empty()
                    {
                        tokens.qualify_native_presentation_memo();
                    }
                    self.adopted_details_response(id, details, document.source)
                }
                None => error_response(id, -32603, "Missing native document result".into()),
            }
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn authored_semantic_token_response(
        &self,
        id: Value,
        document: &DocumentRequest<'_>,
        request: RequestKind,
        mut tokens: Vec<tua_core::SemanticToken>,
    ) -> Value {
        if request == RequestKind::SemanticTokensRange {
            if let Some(range) = document
                .params
                .get("range")
                .and_then(|range| source_range_for_source(document.source, range))
            {
                tokens.retain(|token| source_span_intersects_range(token.span, range));
            }
            let data = lsp_semantic_token_data_from_core(tokens, document.source);
            return response(id, lsp_semantic_tokens(data, None));
        }
        let data = lsp_semantic_token_data_from_core(tokens, document.source);
        let previous_data = if request == RequestKind::SemanticTokensDelta {
            document
                .params
                .get("previousResultId")
                .and_then(Value::as_str)
                .and_then(|result_id| {
                    self.semantic_tokens
                        .lock()
                        .expect("semantic tokens lock poisoned")
                        .results
                        .get(result_id)
                        .filter(|entry| entry.uri == document.uri)
                        .map(|entry| entry.data.clone())
                })
        } else {
            None
        };
        let result_id = self.store_semantic_token_result(document.uri, &data);
        response(
            id,
            match previous_data {
                Some(previous) => lsp_semantic_token_delta(&previous, data, &result_id),
                None => lsp_semantic_tokens(data, Some(&result_id)),
            },
        )
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_code_lens_resolve(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::{
            LuauCodeLensFact, LuauCodeLensKind, LuauEditorOperation, LuauEditorOptions, LuauQuery,
            LuauQueryDetails, LuauReferenceCategory, LuauStatus,
        };
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(mut lens) = message.get("params").cloned() else {
            return error_response(id, -32602, "Expected a native code lens".into());
        };
        if lens
            .pointer("/data/tuaNativeRevision")
            .and_then(Value::as_u64)
            != Some(self.analysis.revision())
        {
            return error_response(
                id,
                -32801,
                "Native code lens is stale; request a new lens".into(),
            );
        }
        let Some(uri) = lens
            .pointer("/data/uri")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return error_response(id, -32602, "Missing native code lens document".into());
        };
        let path = path_from_uri(&uri);
        let Some(fact) = lens
            .pointer("/data/nativeLens")
            .cloned()
            .and_then(|fact| serde_json::from_value::<LuauCodeLensFact>(fact).ok())
        else {
            return error_response(id, -32602, "Missing native code lens declaration".into());
        };
        let Some(source) = self.analysis.luau_source_text(&path) else {
            return error_response(
                id,
                -32801,
                "Native code lens source is no longer present".into(),
            );
        };
        let Some(span) = fact.span.to_source_span(source) else {
            return error_response(
                id,
                -32602,
                "Invalid native code lens declaration span".into(),
            );
        };
        if fact.span.start >= fact.span.end
            || lens["range"] != lsp_range_for_source(source, span)
            || lens.pointer("/data/position") != Some(&lsp_position_for_source(source, span.start))
        {
            return error_response(
                id,
                -32602,
                "Native code lens identity does not match its range".into(),
            );
        }
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native Luau cancellation".into());
        };
        let analysis = match self.analysis.luau_analysis(
            &path,
            &[LuauQuery {
                id: "lens-references".into(),
                position: span.start,
                complete: false,
                operation: Some(LuauEditorOperation::References),
                options: Some(LuauEditorOptions {
                    include_declaration: Some(false),
                    ..Default::default()
                }),
            }],
            cancellation,
        ) {
            Ok(analysis) => analysis,
            Err(error) => return adopted_error(id, error),
        };
        if analysis.analysis.status != LuauStatus::Checked {
            return error_response(
                id,
                -32803,
                format!(
                    "Native code lens references are unqualified: {:?}",
                    analysis.analysis.status
                ),
            );
        }
        let Some(LuauQueryDetails::References {
            locations,
            omitted_targets,
            category,
        }) = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
        else {
            return error_response(id, -32603, "Missing native code lens references".into());
        };
        if let Some(omitted) = omitted_targets.first() {
            return error_response(id, -32803, omitted.reason.clone());
        }
        let expected = match fact.kind {
            LuauCodeLensKind::ExportedFunction => LuauReferenceCategory::Function,
            LuauCodeLensKind::TypeAlias => LuauReferenceCategory::TypeAlias,
        };
        if *category != Some(expected) {
            return error_response(
                id,
                -32803,
                "Native code lens no longer identifies a qualified declaration".into(),
            );
        }
        let locations = match locations
            .iter()
            .map(|location| self.adopted_location(location))
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(locations) => locations,
            Err(error) => return error_response(id, -32603, error),
        };
        let title = match locations.len() {
            1 => "1 reference".to_owned(),
            count => format!("{count} references"),
        };
        lens["command"] = json!({
            "title": title,
            "command": "tua.hover.references",
            "arguments": [{"uri": uri, "position": lsp_position_for_source(source, span.start)}, locations]
        });
        response(id, lens)
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_code_actions_response(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::{
            adopted_editor_code_actions, adopted_local_annotation_actions,
            adopted_love_callback_action, LuauEditorOperation, LuauEditorOptions, LuauQuery,
            LuauQueryDetails, LuauStatus,
        };
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(document) = self.document_request(message) else {
            return error_response(id, -32602, "Expected open text document".into());
        };
        let Some(range) = document
            .params
            .get("range")
            .and_then(|range| source_range_for_source(document.source, range))
        else {
            return error_response(id, -32602, "Expected code action source range".into());
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native Luau cancellation".into());
        };
        let kinds = code_action_kinds_from_request(message);
        if kinds.is_empty()
            && document
                .params
                .pointer("/context/only")
                .and_then(Value::as_array)
                .is_some_and(|only| !only.is_empty())
        {
            return response(id, json!([]));
        }
        if document
            .path
            .extension()
            .is_some_and(|extension| extension == "tdialogue")
        {
            let actions = if kinds.is_empty()
                || kinds.contains(&tua_core::AssistKind::RefactorDialogueText)
            {
                tua_core::dialogue_asset::editor::selection_actions(
                    &document.path,
                    document.source,
                    tua_core::AssistRange {
                        start: range.start,
                        end: range.end,
                    },
                )
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            return response(
                id,
                json!(actions
                    .into_iter()
                    .filter_map(|action| super::protocol::lsp_code_action_for_source(
                        action,
                        &document.path,
                        document.source
                    ))
                    .collect::<Vec<_>>()),
            );
        }
        let selection = SourceSpan {
            start: range.start,
            end: range.end,
        };
        let analysis = match self.analysis.luau_analysis(
            &document.path,
            &[LuauQuery {
                id: "actions".into(),
                position: range.start,
                complete: false,
                operation: Some(LuauEditorOperation::CodeActions),
                options: Some(LuauEditorOptions {
                    range: Some(selection),
                    ..Default::default()
                }),
            }],
            cancellation,
        ) {
            Ok(analysis) => analysis,
            Err(error) => return adopted_error(id, error),
        };
        if analysis.analysis.status != LuauStatus::Checked {
            return error_response(
                id,
                -32803,
                format!(
                    "Native code actions are unqualified: {:?}",
                    analysis.analysis.status
                ),
            );
        }
        let Some(LuauQueryDetails::CodeActions {
            omission,
            pool_wraps,
            missing_love_callbacks,
            local_annotations,
            ..
        }) = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
        else {
            return error_response(id, -32603, "Missing native code action result".into());
        };
        if let Some(reason) = omission {
            return error_response(id, -32803, reason.clone());
        }
        let diagnostics = self.analysis.adopted_diagnostics_for_analysis(&analysis);
        let default_diagnostics = tua_core::DiagnosticsConfig::default();
        let diagnostics_config = self
            .analysis
            .luau_workspace_for_path(&document.path)
            .map_or(&default_diagnostics, |workspace| {
                &workspace.config().diagnostics
            });
        let mut actions = adopted_editor_code_actions(
            &analysis.analysis,
            &document.path,
            document.source,
            selection,
            &kinds,
            &diagnostics,
            diagnostics_config,
        );
        actions.extend(adopted_love_callback_action(
            missing_love_callbacks,
            &document.path,
            document.source,
            &kinds,
        ));
        if kinds.is_empty() || kinds.contains(&tua_core::AssistKind::QuickFix) {
            actions.extend(adopted_local_annotation_actions(
                local_annotations,
                &document.path,
                document.source,
                selection,
            ));
            actions.extend(tua_core::analysis::luau_spike::adopted_pool_wrap_actions(
                pool_wraps,
                &document.path,
                document.source,
                selection,
            ));
            match self.analysis.adopted_type_import_actions(
                &analysis,
                selection,
                &diagnostics,
                cancellation,
            ) {
                Ok(imports) => actions.extend(imports),
                Err(error) => return adopted_error(id, error),
            }
        }
        let Some(mut items) = actions
            .into_iter()
            .map(|action| {
                super::protocol::lsp_code_action_for_source(action, &document.path, document.source)
            })
            .collect::<Option<Vec<_>>>()
        else {
            return error_response(
                id,
                -32603,
                "Native code action escaped its authored document".into(),
            );
        };
        if kinds.is_empty() || kinds.contains(&tua_core::AssistKind::QuickFix) {
            let missing_modules = match self.analysis.adopted_missing_require_actions(
                &analysis,
                selection,
                &diagnostics,
            ) {
                Ok(actions) => actions,
                Err(error) => return adopted_error(id, error),
            };
            let Some(creations) = missing_modules
                .into_iter()
                .map(super::protocol::lsp_new_module_code_action)
                .collect::<Option<Vec<_>>>()
            else {
                return error_response(id, -32603, "Invalid native module creation edit".into());
            };
            items.extend(creations);
            for action in self.analysis.adopted_i18n_quick_fixes(&analysis, selection) {
                let mut changes = BTreeMap::new();
                for (path, edits) in action.edit.changes {
                    let Some(source) = self.analysis.luau_source_text(&path) else {
                        return error_response(
                            id,
                            -32603,
                            "Missing current I18n catalog source".into(),
                        );
                    };
                    changes.insert(
                        uri_from_path(&path),
                        edits
                            .into_iter()
                            .map(|edit| lsp_text_edit(edit, source))
                            .collect::<Vec<_>>(),
                    );
                }
                items.push(
                    json!({"title": action.title, "kind":"quickfix", "edit":{"changes":changes}}),
                );
            }
        }
        response(id, json!(items))
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_document_links(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::LuauStatus;
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(document) = self.document_request(message) else {
            return error_response(id, -32602, "Expected open text document".into());
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native Luau cancellation".into());
        };
        let display = |links: Vec<tua_core::ModuleLink>| {
            json!(links
                .into_iter()
                .map(|link| lsp_document_link_from_core(link, document.source))
                .collect::<Vec<_>>())
        };
        if let Some(links) = self
            .analysis
            .stock_document_links(&document.path, cancellation)
        {
            return match links {
                Ok(links) => response(id, display(links)),
                Err(error) => adopted_error(id, error),
            };
        }
        if document
            .path
            .extension()
            .is_some_and(|extension| extension == "tdialogue")
        {
            // Only resolve valid recovery headers; a link does not need to
            // analyze the generated data or any full-language user cursor.
            return match self.analysis.luau_dialogue_facts(
                &document.path,
                Some(SourcePosition { line: 1, column: 1 }),
                cancellation,
            ) {
                Ok(facts) => response(id, display(facts.document_links(document.source))),
                Err(error) => adopted_error(id, error),
            };
        }
        match self
            .analysis
            .luau_analysis(&document.path, &[], cancellation)
        {
            Ok(analysis) if analysis.analysis.status == LuauStatus::Checked => response(
                id,
                display(analysis.document_links(&document.path, document.source)),
            ),
            Ok(analysis) => error_response(
                id,
                -32803,
                format!(
                    "Native require links are unqualified: {:?}",
                    analysis.analysis.status
                ),
            ),
            Err(error) => adopted_error(id, error),
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_hierarchy_item(
        &self,
        item: &tua_core::analysis::luau_spike::LuauCallHierarchyItem,
    ) -> Result<Value, String> {
        use tua_core::analysis::luau_spike::LuauCallHierarchyKind;
        let source = self
            .analysis
            .luau_source_text(&item.module)
            .ok_or_else(|| "Missing authored call hierarchy item source".to_owned())?;
        let range = item
            .range
            .to_source_span(source)
            .ok_or_else(|| "Invalid native call hierarchy item range".to_owned())?;
        let selection = item
            .selection_range
            .to_source_span(source)
            .ok_or_else(|| "Invalid native call hierarchy item selection".to_owned())?;
        Ok(json!({
            "name":item.name, "kind": match item.kind {
                LuauCallHierarchyKind::Function => 12,
                LuauCallHierarchyKind::Method => 6,
            },
            "uri":uri_from_path(&item.module),
            "range":lsp_range_for_source(source, range),
            "selectionRange":lsp_range_for_source(source, selection),
            "data":{"tuaNativeRevision":self.analysis.revision(), "nativeItem":item}
        }))
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_hierarchy_followup(
        &self,
        message: &Value,
        request: RequestKind,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::{
            LuauCallHierarchyItem, LuauEditorOperation, LuauQuery, LuauQueryDetails, LuauStatus,
        };
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(item) = message.pointer("/params/item") else {
            return error_response(id, -32602, "Expected native call hierarchy item".into());
        };
        let Some(revision) = item
            .pointer("/data/tuaNativeRevision")
            .and_then(Value::as_u64)
        else {
            return error_response(id, -32602, "Missing native call hierarchy revision".into());
        };
        if revision != self.analysis.revision() {
            return error_response(
                id,
                -32801,
                "Call hierarchy item is stale; prepare again".into(),
            );
        }
        let Some(expected) = item
            .pointer("/data/nativeItem")
            .cloned()
            .and_then(|item| serde_json::from_value::<LuauCallHierarchyItem>(item).ok())
        else {
            return error_response(id, -32602, "Missing native function identity".into());
        };
        if item
            .get("uri")
            .and_then(Value::as_str)
            .map(path_from_uri)
            .as_ref()
            != Some(&expected.module)
        {
            return error_response(
                id,
                -32602,
                "Call hierarchy item URI does not match its function identity".into(),
            );
        }
        let Some(source) = self.analysis.luau_source_text(&expected.module) else {
            return error_response(
                id,
                -32801,
                "Call hierarchy item source is no longer present".into(),
            );
        };
        let Some(position) = expected.selection_range.start.to_source_position(source) else {
            return error_response(id, -32602, "Invalid native function selection".into());
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native Luau cancellation".into());
        };
        let incoming = request == RequestKind::IncomingCalls;
        let analysis = match self.analysis.luau_analysis(
            &expected.module,
            &[LuauQuery {
                id: "hierarchy".into(),
                position,
                complete: false,
                operation: Some(if incoming {
                    LuauEditorOperation::CallHierarchyIncoming
                } else {
                    LuauEditorOperation::CallHierarchyOutgoing
                }),
                options: None,
            }],
            cancellation,
        ) {
            Ok(analysis) => analysis,
            Err(error) => return adopted_error(id, error),
        };
        if analysis.analysis.status != LuauStatus::Checked {
            return error_response(
                id,
                -32803,
                format!(
                    "Native call hierarchy is unqualified: {:?}",
                    analysis.analysis.status
                ),
            );
        }
        let Some(details) = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
        else {
            return error_response(id, -32603, "Missing upstream call hierarchy result".into());
        };
        let (selected, calls, omission) = match details {
            LuauQueryDetails::CallHierarchyIncoming {
                selected,
                calls,
                omission,
            } if incoming => (selected, calls, omission),
            LuauQueryDetails::CallHierarchyOutgoing {
                selected,
                calls,
                omission,
            } if !incoming => (selected, calls, omission),
            _ => {
                return error_response(
                    id,
                    -32603,
                    "Native call hierarchy operation mismatch".into(),
                );
            }
        };
        if let Some(reason) = omission {
            return error_response(id, -32803, reason.clone());
        }
        if selected.as_ref() != Some(&expected) {
            return error_response(
                id,
                -32801,
                "Native function identity changed; prepare again".into(),
            );
        }
        let mut result = Vec::new();
        for call in calls {
            let target = match self.adopted_hierarchy_item(&call.item) {
                Ok(target) => target,
                Err(error) => return error_response(id, -32603, error),
            };
            let call_source = if incoming {
                let Some(caller) = self.analysis.luau_source_text(&call.item.module) else {
                    return error_response(id, -32603, "Native caller source is absent".into());
                };
                caller
            } else {
                source
            };
            let Some(ranges) = call
                .from_ranges
                .iter()
                .map(|range| {
                    range
                        .to_source_span(call_source)
                        .map(|span| lsp_range_for_source(call_source, span))
                })
                .collect::<Option<Vec<_>>>()
            else {
                return error_response(id, -32603, "Invalid native call site ranges".into());
            };
            if incoming {
                result.push(json!({"from":target,"fromRanges":ranges}));
            } else {
                result.push(json!({"to":target,"fromRanges":ranges}));
            }
        }
        response(id, json!(result))
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_location(
        &self,
        location: &tua_core::analysis::luau_spike::LuauEditorLocation,
    ) -> Result<Value, String> {
        let source = self
            .analysis
            .luau_source_text(&location.module)
            .ok_or_else(|| "Native editor target source is not available".to_owned())?;
        let span = location
            .span
            .to_source_span(source)
            .ok_or_else(|| "Native editor target has invalid source coordinates".to_owned())?;
        Ok(json!({"uri":super::uri::uri_from_path(&location.module),
            "range":super::protocol::lsp_range_for_source(source, span)}))
    }

    #[cfg(feature = "luau-migration-spike")]
    fn checked_hover_response(
        &self,
        id: Value,
        query: &tua_core::analysis::luau_spike::LuauQueryResult,
        source: &str,
        module_link: Option<(&str, tua_core::ModuleLink)>,
    ) -> Value {
        let Some(ty) = query
            .ty
            .as_ref()
            .or_else(|| query.binding.as_ref().map(|binding| &binding.ty))
        else {
            return response(id, Value::Null);
        };
        let selection = query.authored_hover_label(source);
        let declaration = query.authored_alias_hover.as_ref().and_then(|location| {
            let target = self.analysis.luau_source_text(&location.module)?;
            location
                .span
                .source_slice(target)
                .filter(|text| text.len() <= 8192)
        });
        let label = if let Some((literal, link)) = &module_link {
            let target = self
                .analysis
                .owning_workspace(&link.target)
                .and_then(|workspace| link.target.strip_prefix(workspace.root()).ok())
                .or_else(|| link.target.file_name().map(Path::new))
                .unwrap_or(&link.target);
            let target = target
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            format!("(module) {literal} -> {target}")
        } else {
            declaration.map_or_else(
                || selection.map_or_else(|| ty.clone(), |(name, _)| format!("{name}: {ty}")),
                str::to_owned,
            )
        };
        let documentation = [
            query.documentation(),
            query.authored_hover_documentation.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(|text| format!("\n\n{text}"))
        .collect::<String>();
        let backtick_count = |text: &str| {
            text.split(|character| character != '`')
                .map(str::len)
                .max()
                .unwrap_or_default()
        };
        let module = query
            .authored_member_hover
            .as_ref()
            .and_then(|location| {
                let path = &location.module;
                self.analysis
                    .luau_workspace_for_path(path)
                    .and_then(|workspace| path.strip_prefix(workspace.root()).ok())
                    .and_then(Path::to_str)
                    .or_else(|| path.file_name()?.to_str())
            })
            .filter(|path| !path.chars().any(char::is_control))
            .map(|path| {
                let fence = "`".repeat(backtick_count(path) + 1);
                format!("\n\nModule {fence} {path} {fence}")
            })
            .unwrap_or_default();
        let fence = "`".repeat(3.max(backtick_count(&label) + 1));
        let mut hover = json!({"contents": {"kind": "markdown", "value": format!("{fence}luau\n{label}\n{fence}{documentation}{module}")}});
        if let Some(span) = module_link
            .map(|(_, link)| link.span)
            .or_else(|| selection.map(|(_, span)| span))
        {
            hover["range"] = lsp_range_for_source(source, span);
        }
        response(id, hover)
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_details_response(
        &self,
        id: Value,
        details: &tua_core::analysis::luau_spike::LuauQueryDetails,
        source: &str,
    ) -> Value {
        use tua_core::analysis::luau_spike::LuauQueryDetails;
        match details {
            LuauQueryDetails::Definition {
                locations,
                omitted_targets,
            }
            | LuauQueryDetails::TypeDefinition {
                locations,
                omitted_targets,
            } => {
                let result = locations
                    .iter()
                    .map(|location| self.adopted_location(location))
                    .collect::<Result<Vec<_>, _>>();
                let mut result = match result {
                    Ok(result) => result,
                    Err(error) => return error_response(id, -32603, error),
                };
                if result.is_empty() {
                    if let Some(omitted) = omitted_targets.first() {
                        return error_response(id, -32803, omitted.reason.clone());
                    }
                    response(id, Value::Null)
                } else if result.len() == 1 {
                    response(id, result.pop().unwrap())
                } else {
                    response(id, json!(result))
                }
            }
            LuauQueryDetails::References {
                locations,
                omitted_targets,
                ..
            } => {
                if let Some(omission) = omitted_targets.first() {
                    // LSP's Location[] has no incomplete qualifier. Never
                    // claim a partial reference set is a complete one.
                    return error_response(id, -32803, omission.reason.clone());
                }
                match locations
                    .iter()
                    .map(|location| self.adopted_location(location))
                    .collect::<Result<Vec<_>, _>>()
                {
                    Ok(locations) => response(id, json!(locations)),
                    Err(error) => error_response(id, -32603, error),
                }
            }
            LuauQueryDetails::PrepareRename {
                target,
                placeholder,
                omission,
            } => {
                if let Some(omission) = omission {
                    return error_response(id, -32803, omission.clone());
                }
                let Some(target) = target else {
                    return response(id, Value::Null);
                };
                match self.adopted_location(target) {
                    Ok(location) => response(
                        id,
                        json!({"range":location["range"],"placeholder":placeholder}),
                    ),
                    Err(error) => error_response(id, -32603, error),
                }
            }
            LuauQueryDetails::Rename {
                edits, omission, ..
            } => {
                if let Some(omission) = omission {
                    return error_response(id, -32803, omission.clone());
                }
                let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                for edit in edits {
                    let location = match self.adopted_location(&edit.location) {
                        Ok(location) => location,
                        Err(error) => return error_response(id, -32603, error),
                    };
                    let uri = super::uri::uri_from_path(&edit.location.module);
                    changes
                        .entry(uri)
                        .or_default()
                        .push(json!({"range":location["range"],"newText":edit.new_text}));
                }
                response(id, json!({"changes":changes}))
            }
            LuauQueryDetails::DocumentSymbols { symbols } => {
                match symbols
                    .iter()
                    .map(|symbol| adopted_document_symbol(symbol, source))
                    .collect::<Option<Vec<_>>>()
                {
                    Some(symbols) => response(id, json!(symbols)),
                    None => error_response(id, -32603, "Invalid native document symbols".into()),
                }
            }
            LuauQueryDetails::FoldingRanges { ranges } => {
                use tua_core::analysis::luau_spike::LuauFoldingKind;
                let mut result = Vec::new();
                for range in ranges {
                    let Some(span) = range.span.to_source_span(source) else {
                        return error_response(id, -32603, "Invalid native folding range".into());
                    };
                    let lsp = lsp_range_for_source(source, span);
                    let mut item = json!({"startLine":lsp["start"]["line"],
                        "startCharacter":lsp["start"]["character"],
                        "endLine":lsp["end"]["line"],
                        "endCharacter":lsp["end"]["character"]});
                    if let Some(kind) = range.kind {
                        item["kind"] = json!(match kind {
                            LuauFoldingKind::Comment => "comment",
                            LuauFoldingKind::Region => "region",
                        });
                    }
                    result.push(item);
                }
                response(id, json!(result))
            }
            LuauQueryDetails::InlayHints { hints } => {
                use tua_core::analysis::luau_spike::{LuauBytePosition, LuauInlayKind};
                // Native positions are byte offsets on the exact authored
                // line. Index lines once rather than rescanning the entire
                // prefix twice per hint (quadratic for large documents).
                let lines = source.split('\n').collect::<Vec<_>>();
                let mut result = Vec::with_capacity(hints.len());
                for hint in hints {
                    let LuauBytePosition(line, byte) = hint.position;
                    let Some(prefix) = lines.get(line as usize).and_then(|text| {
                        text.strip_suffix('\r').unwrap_or(text).get(..byte as usize)
                    }) else {
                        return error_response(id, -32603, "Invalid native inlay position".into());
                    };
                    let is_parameter = hint.kind == LuauInlayKind::Parameter;
                    let label = if is_parameter {
                        hint.label.trim_end_matches(' ')
                    } else {
                        &hint.label
                    };
                    let mut item = json!({
                        "position":{"line":line,"character":prefix.encode_utf16().count()},
                        "label":label,
                        "kind":if is_parameter { 2 } else { 1 },
                    });
                    if is_parameter {
                        item["paddingRight"] = json!(true);
                    }
                    result.push(item);
                }
                response(id, Value::Array(result))
            }
            LuauQueryDetails::TypeImports { .. } | LuauQueryDetails::ValueImports { .. } => {
                error_response(
                    id,
                    -32603,
                    "Native import contracts require the project import route".into(),
                )
            }
            LuauQueryDetails::ExplainType { .. } => error_response(
                id,
                -32603,
                "Type explanation requires the authored inspection route".into(),
            ),
            LuauQueryDetails::ModelFacts { .. } | LuauQueryDetails::ModuleExports { .. } => {
                error_response(
                    id,
                    -32603,
                    "Native model facts require the model API route".into(),
                )
            }
            LuauQueryDetails::EmissionAnnotations { .. } => error_response(
                id,
                -32603,
                "LuaCATS emission metadata requires a compiler request".into(),
            ),
            LuauQueryDetails::DialogueRegistry { .. } => error_response(
                id,
                -32603,
                "Dialogue registry facts require the authored domain route".into(),
            ),
            LuauQueryDetails::SignalGraph {} => error_response(
                id,
                -32603,
                "Signal graph requires the workspace graph route".into(),
            ),
            LuauQueryDetails::ObjectPoolGraph {} | LuauQueryDetails::EcsGraph {} => error_response(
                id,
                -32603,
                "Game graph requires the workspace graph route".into(),
            ),
            LuauQueryDetails::AudioGraph {} => error_response(
                id,
                -32603,
                "Audio graph requires the workspace graph route".into(),
            ),
            LuauQueryDetails::Inspect {} => error_response(
                id,
                -32601,
                "Static game inspection requires the inspector request".into(),
            ),
            LuauQueryDetails::AssetProject {} => error_response(
                id,
                -32601,
                "Asset project facts require the inventory request".into(),
            ),
            LuauQueryDetails::I18nUses {} => error_response(
                id,
                -32603,
                "Localization uses require the domain navigation route".into(),
            ),
            LuauQueryDetails::CodeActions { .. } => error_response(
                id,
                -32603,
                "Code actions require current effective diagnostics".into(),
            ),
            LuauQueryDetails::CallHierarchyPrepare { items } => {
                match items
                    .iter()
                    .map(|item| self.adopted_hierarchy_item(item))
                    .collect::<Result<Vec<_>, _>>()
                {
                    Ok(items) => response(id, json!(items)),
                    Err(error) => error_response(id, -32603, error),
                }
            }
            LuauQueryDetails::CodeLenses { .. } => error_response(
                id,
                -32603,
                "Native code lenses require a document identity".into(),
            ),
            LuauQueryDetails::CallHierarchyIncoming { .. }
            | LuauQueryDetails::CallHierarchyOutgoing { .. } => error_response(
                id,
                -32603,
                "Call hierarchy followup requires function identity".into(),
            ),
            LuauQueryDetails::DocumentHighlights {
                highlights,
                omission,
            } => {
                use tua_core::analysis::luau_spike::LuauHighlightKind;
                if let Some(reason) = omission {
                    return error_response(id, -32803, reason.clone());
                }
                let mut result = Vec::new();
                for highlight in highlights {
                    let Some(span) = highlight.span.to_source_span(source) else {
                        return error_response(
                            id,
                            -32603,
                            "Invalid native highlight coordinates".into(),
                        );
                    };
                    result.push(json!({"range":lsp_range_for_source(source, span), "kind":match highlight.kind {
                        LuauHighlightKind::Text => 1,
                        LuauHighlightKind::Read => 2,
                        LuauHighlightKind::Write => 3,
                    }}));
                }
                response(id, json!(result))
            }
            LuauQueryDetails::SemanticTokens { .. } => error_response(
                id,
                -32603,
                "Semantic tokens require a document token request".into(),
            ),
            LuauQueryDetails::SelectionRange { .. } => error_response(
                id,
                -32603,
                "Selection ranges require a document selection batch".into(),
            ),
            LuauQueryDetails::Signature {
                signatures,
                active_signature,
                active_parameter,
            } => {
                if signatures.is_empty() {
                    return response(id, Value::Null);
                }
                let signatures = signatures
                    .iter()
                    .map(|signature| {
                        let parameters = signature
                            .parameters
                            .iter()
                            .zip(signature.parameter_documentation())
                            .map(|(parameter, documentation)| {
                                let mut value = json!({"label": parameter.label});
                                if let Some(documentation) = documentation {
                                    value["documentation"] =
                                        json!({"kind": "markdown", "value": documentation});
                                }
                                value
                            })
                            .collect::<Vec<_>>();
                        let mut value = json!({"label":signature.label, "parameters":parameters});
                        if let Some(active) = signature.active_parameter {
                            value["activeParameter"] = json!(active);
                        }
                        if let Some(documentation) = signature.documentation() {
                            value["documentation"] =
                                json!({"kind":"markdown","value":documentation});
                        }
                        value
                    })
                    .collect::<Vec<_>>();
                let mut result = json!({"signatures":signatures});
                if let Some(active) = active_signature {
                    result["activeSignature"] = json!(active);
                }
                if let Some(active) = active_parameter {
                    result["activeParameter"] = json!(active);
                }
                response(id, result)
            }
        }
    }

    pub(super) fn adopted_diagnostic_response(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
        pull: bool,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        if let Some(uri) = message
            .get("params")
            .and_then(document_uri)
            .filter(|uri| is_config_uri(uri))
        {
            let diagnostics = self.configuration_diagnostics(uri);
            let result = if pull {
                super::protocol::document_diagnostic_report(diagnostics)
            } else {
                json!(diagnostics)
            };
            return response(id, result);
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        {
            let _ = (tokens, pull);
            error_response(
                id,
                -32603,
                "This server was built without upstream Luau support".into(),
            )
        }
        #[cfg(feature = "luau-migration-spike")]
        {
            let Some(uri) = message.get("params").and_then(document_uri) else {
                return error_response(id, -32602, "Expected text document URI".into());
            };
            let Some(cancellation) = tokens.luau.as_ref() else {
                return error_response(
                    id,
                    -32603,
                    "Could not allocate native Luau request cancellation".into(),
                );
            };
            let path = path_from_uri(uri);
            let diagnostics = match self.analysis.luau_diagnostics(&path, cancellation) {
                Ok(diagnostics) => diagnostics,
                Err(error) => return adopted_error(id, error),
            };
            let mut by_uri: BTreeMap<String, Vec<Value>> = BTreeMap::new();
            for diagnostic in diagnostics {
                let source = self
                    .analysis
                    .luau_source_text(&diagnostic.file)
                    .unwrap_or("");
                let location = if diagnostic.file == path {
                    uri.to_owned()
                } else {
                    super::uri::uri_from_path(&diagnostic.file)
                };
                by_uri
                    .entry(location)
                    .or_default()
                    .push(lsp_diagnostic_from_core(diagnostic, source));
            }
            let mut own = by_uri.remove(uri).unwrap_or_default();
            own.extend(self.shader_diagnostics(uri));
            if pull {
                let mut report = super::protocol::document_diagnostic_report(own);
                if !by_uri.is_empty() {
                    report["relatedDocuments"] = Value::Object(
                        by_uri
                            .into_iter()
                            .map(|(uri, items)| {
                                (uri, super::protocol::document_diagnostic_report(items))
                            })
                            .collect(),
                    );
                }
                response(id, report)
            } else {
                let mut result = response(id, json!(own));
                // Separate file-owned diagnostics from the requested entry.
                // The scheduler publishes them only for the matching revision.
                result["tuaRelatedDiagnostics"] = json!(by_uri);
                result
            }
        }
    }

    fn handle_notification(&mut self, message: &Value, method: &str) -> Option<Vec<Value>> {
        let kind = NotificationKind::from_method(method)?;
        match kind {
            NotificationKind::Initialized => self.initialized_notifications(),
            NotificationKind::Exit => {
                self.should_exit = true;

                None
            }
            NotificationKind::DidOpen => self.did_open_notification(message),
            NotificationKind::DidChange => self.did_change_notification(message),
            NotificationKind::DidSave => self.did_save_notification(message),
            NotificationKind::DidClose => self.did_close_notification(message),
            NotificationKind::DidChangeWatchedFiles => {
                self.did_change_watched_files_notification(message)
            }
            NotificationKind::DidChangeWorkspaceFolders => {
                self.did_change_workspace_folders_notification(message)
            }
            NotificationKind::DidChangeConfiguration => {
                self.did_change_configuration_notification(message)
            }
            NotificationKind::SetTrace => self.set_trace_notification(message),
        }
    }

    fn set_trace_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        self.trace_config = trace_config_from_params(message.get("params"));

        Some(vec![log_message_notification(
            4,
            format!(
                "tua trace updated: server={}, logVerbosity={}",
                self.trace_config.server.as_str(),
                self.trace_config.log_verbosity.as_str()
            ),
        )])
    }

    fn trace_log_messages(&mut self, message: &Value, method: &str, request: bool) -> Vec<Value> {
        if !self.trace_config.enabled() {
            self.trace_log_counts.clear();
            return Vec::new();
        }

        if trace_log_should_count(method, request) {
            self.trace_log_counts.increment(request, method);

            if self.trace_log_counts.total >= TRACE_LOG_SUMMARY_THRESHOLD {
                return self.drain_trace_log_summary();
            }

            return Vec::new();
        }

        let mut messages = self.drain_trace_log_summary();

        messages.push(self.trace_log_message(message, method, request));

        messages
    }

    fn trace_log_message(&self, message: &Value, method: &str, request: bool) -> Value {
        let direction = if request { "request" } else { "notification" };
        let mut parts = vec![format!("tua lsp {direction}: {method}")];

        if self.trace_config.verbose() {
            if let Some(id) = message.get("id") {
                parts.push(format!("id={id}"));
            }
        }

        log_message_notification(4, parts.join(" "))
    }

    fn drain_trace_log_summary(&mut self) -> Vec<Value> {
        if self.trace_log_counts.is_empty() {
            return Vec::new();
        }

        let summary = trace_log_counts_summary(&self.trace_log_counts);

        self.trace_log_counts.clear();

        vec![log_message_notification(4, summary)]
    }

    fn notification_debug_message(&self, message: &Value, method: &str) -> Option<Value> {
        if self.trace_config.log_verbosity < LogVerbosity::Debug {
            return None;
        }

        let params = message.get("params")?;

        match method {
            "textDocument/didOpen" => {
                let document = params.get("textDocument")?;
                let uri = document.get("uri")?.as_str()?;
                let version = document
                    .get("version")
                    .and_then(Value::as_i64)
                    .map_or_else(|| "<none>".to_owned(), |version| version.to_string());
                let language_id = document
                    .get("languageId")
                    .and_then(Value::as_str)
                    .unwrap_or("<unknown>");
                let text_len = document
                    .get("text")
                    .and_then(Value::as_str)
                    .map(str::len)
                    .unwrap_or_default();

                Some(log_message_notification(
                    4,
                    format!(
                        "tua document opened: uri={uri} languageId={language_id} version={version} textBytes={text_len}"
                    ),
                ))
            }
            "textDocument/didChange" => {
                let document = params.get("textDocument")?;
                let uri = document.get("uri")?.as_str()?;
                let version = document
                    .get("version")
                    .and_then(Value::as_i64)
                    .map_or_else(|| "<none>".to_owned(), |version| version.to_string());
                let changes = params
                    .get("contentChanges")
                    .and_then(Value::as_array)
                    .map(|changes| {
                        changes
                            .iter()
                            .map(content_change_debug_label)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();

                Some(log_message_notification(
                    4,
                    format!(
                        "tua document changed: uri={uri} version={version} changes=[{changes}]"
                    ),
                ))
            }
            _ => None,
        }
    }

    fn completion_debug_context(&self, message: &Value, method: &str) -> Option<String> {
        if method != "textDocument/completion"
            || self.trace_config.log_verbosity < LogVerbosity::Debug
        {
            return None;
        }

        let params = message.get("params")?;
        let uri = document_uri(params)?;
        let position = self.document_request(message)?.position()?;
        let position_label = format!("{}:{}", position.line, position.column);
        let request_id = message
            .get("id")
            .map(Value::to_string)
            .unwrap_or_else(|| "<none>".to_owned());
        let document_version = self
            .document_versions
            .get(uri)
            .map_or_else(|| "<unknown>".to_owned(), ToString::to_string);
        let source_context = self
            .analysis
            .document_text(uri)
            .map(|source| completion_source_context(source, position))
            .unwrap_or_else(|| "prefix=<unknown> before=<unknown> line=<unknown>".to_owned());
        let trigger_kind = params
            .get("context")
            .and_then(|context| context.get("triggerKind"))
            .and_then(Value::as_u64)
            .map_or_else(|| "<none>".to_owned(), |kind| kind.to_string());
        let trigger_character = params
            .get("context")
            .and_then(|context| context.get("triggerCharacter"))
            .and_then(Value::as_str)
            .map(debug_text_preview)
            .unwrap_or_else(|| "<none>".to_owned());

        Some(format!(
            "id={request_id} uri={uri} docVersion={document_version} position={position_label} {source_context} triggerKind={trigger_kind} triggerCharacter={trigger_character}"
        ))
    }

    fn definition_debug_context(&self, message: &Value, method: &str) -> Option<String> {
        if method != "textDocument/definition"
            || self.trace_config.log_verbosity < LogVerbosity::Debug
        {
            return None;
        }

        let params = message.get("params")?;
        let uri = document_uri(params)?;
        let position = params
            .get("position")
            .and_then(source_position_from_lsp)
            .map(|position| format!("{}:{}", position.line, position.column))
            .unwrap_or_else(|| "<none>".to_owned());
        let request_id = message
            .get("id")
            .map(Value::to_string)
            .unwrap_or_else(|| "<none>".to_owned());

        Some(format!("id={request_id} uri={uri} position={position}"))
    }

    fn hover_debug_context(&self, message: &Value, method: &str) -> Option<String> {
        if method != "textDocument/hover" || self.trace_config.log_verbosity < LogVerbosity::Debug {
            return None;
        }

        let params = message.get("params")?;
        let uri = document_uri(params)?;
        let position = self.document_request(message)?.position()?;
        let position_label = format!("{}:{}", position.line, position.column);
        let request_id = message
            .get("id")
            .map(Value::to_string)
            .unwrap_or_else(|| "<none>".to_owned());
        let document_version = self
            .document_versions
            .get(uri)
            .map_or_else(|| "<unknown>".to_owned(), ToString::to_string);
        let source_context = self
            .analysis
            .document_text(uri)
            .map(|source| completion_source_context(source, position))
            .unwrap_or_else(|| "prefix=<unknown> before=<unknown> line=<unknown>".to_owned());

        Some(format!(
            "id={request_id} uri={uri} docVersion={document_version} position={position_label} {source_context}"
        ))
    }

    fn initialized_notifications(&mut self) -> Option<Vec<Value>> {
        if !self.client_watched_files_dynamic_registration {
            return None;
        }

        Some(vec![register_watched_files_request(self.next_request_id())])
    }

    fn did_open_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        let text_document = message.get("params")?.get("textDocument")?;
        let uri = text_document.get("uri")?.as_str()?.to_owned();
        let text = text_document.get("text")?.as_str()?.to_owned();
        let version = text_document.get("version").and_then(Value::as_i64);

        self.recent_document_changes.remove(&uri);
        let explicit_luau = matches!(
            text_document.get("languageId").and_then(Value::as_str),
            Some("luau" | "tua-luau")
        );
        let project_inputs_changed = self.analysis.open_document(
            uri.clone(),
            text,
            explicit_luau,
            &self.workspace_folders,
            &self.settings,
        );
        if let Some(diagnostics) = self.migration_diagnostics(&uri) {
            self.bump_document_generation(&uri, version);
            return (!self.client_pull_diagnostics)
                .then(|| vec![self.publish_tracked_diagnostics(&uri, diagnostics)]);
        }
        let path = path_from_uri(&uri);
        if self.analysis.is_luau_path(&path) || self.analysis.is_standalone_luau_config(&path) {
            self.bump_document_generation(&uri, version);
            self.clear_semantic_token_results(&uri);
            let now = Instant::now();
            self.queue_pattern_corpus_path(path_from_uri(&uri), now);
            self.queue_adopted_diagnostics_after_edit(&uri, now);
            return None;
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        self.queue_workspace_warm_path(
            path_from_uri(&uri),
            tua_core::AnalysisWarmPriority::High,
            true,
        );
        if project_inputs_changed {
            self.reset_pattern_corpus_queue();
        } else {
            self.queue_pattern_corpus_path(path_from_uri(&uri), Instant::now());
        }
        self.clear_semantic_token_results(&uri);
        self.pending_fast_diagnostics.remove(&uri);
        self.pending_pull_fast_diagnostics.remove(&uri);
        let generation = self.bump_document_generation(&uri, version);
        self.queue_slow_diagnostics(uri.clone(), generation, version, Instant::now());

        if self.client_pull_diagnostics {
            return None;
        }

        if self.queue_expensive_fast_diagnostics(&uri, generation, version) {
            return None;
        }

        let diagnostics = self.fast_diagnostics_for(&uri);

        Some(vec![self.publish_tracked_diagnostics(&uri, diagnostics)])
    }

    fn did_change_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        let params = message.get("params")?;
        let text_document = params.get("textDocument")?;
        let uri = text_document.get("uri")?.as_str()?.to_owned();
        let version = text_document.get("version").and_then(Value::as_i64);
        let current = self.analysis.document_text(&uri)?;
        let text = apply_content_changes(current, params.get("contentChanges")?.as_array()?)?;

        self.analysis
            .update_document(uri.clone(), text, &self.workspace_folders, &self.settings);
        if let Some(diagnostics) = self.migration_diagnostics(&uri) {
            self.bump_document_generation(&uri, version);
            return (!self.client_pull_diagnostics)
                .then(|| vec![self.publish_tracked_diagnostics(&uri, diagnostics)]);
        }
        let path = path_from_uri(&uri);
        if self.analysis.is_luau_path(&path) || self.analysis.is_standalone_luau_config(&path) {
            self.bump_document_generation(&uri, version);
            // Prior full token data is only a bounded LSP delta base,
            // never a semantic answer for this new revision. Retain it
            // across edits; the native scheduler still rejects stale facts.
            let now = Instant::now();
            self.queue_pattern_corpus_path(path_from_uri(&uri), now);
            self.queue_adopted_diagnostics_after_edit(&uri, now);
            return None;
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        self.queue_workspace_warm_path(
            path_from_uri(&uri),
            tua_core::AnalysisWarmPriority::High,
            true,
        );
        let generation = self.bump_document_generation(&uri, version);
        let now = Instant::now();
        self.queue_pattern_corpus_path(path_from_uri(&uri), now);
        self.recent_document_changes.insert(uri.clone(), now);
        self.queue_slow_diagnostics(uri.clone(), generation, version, now);
        self.queue_pull_fast_diagnostics(uri.clone(), generation, version, now);

        if self.client_pull_diagnostics {
            return None;
        }

        if self.queue_expensive_fast_diagnostics(&uri, generation, version) {
            return None;
        }

        let diagnostics = self.fast_diagnostics_for(&uri);

        Some(vec![self.publish_tracked_diagnostics(&uri, diagnostics)])
    }

    fn did_save_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        let params = message.get("params")?;
        let uri = document_uri(params)?.to_owned();

        if let Some(text) = params.get("text").and_then(Value::as_str) {
            let version = params
                .get("textDocument")
                .and_then(|document| document.get("version"))
                .and_then(Value::as_i64);

            self.analysis.save_document(
                uri.clone(),
                text.to_owned(),
                &self.workspace_folders,
                &self.settings,
            );
            self.queue_pattern_corpus_path(path_from_uri(&uri), Instant::now());
            self.bump_document_generation(&uri, version);
        }

        if let Some(diagnostics) = self.migration_diagnostics(&uri) {
            return (!self.client_pull_diagnostics)
                .then(|| vec![self.publish_tracked_diagnostics(&uri, diagnostics)]);
        }
        let path = path_from_uri(&uri);
        if self.analysis.is_luau_path(&path) || self.analysis.is_standalone_luau_config(&path) {
            self.queue_adopted_diagnostics_after_edit(&uri, Instant::now());
            return None;
        }
        self.pending_slow_diagnostics.remove(&uri);
        self.pending_fast_diagnostics.remove(&uri);
        self.pending_pull_fast_diagnostics.remove(&uri);

        if self.client_pull_diagnostics {
            return None;
        }

        if self.analysis.contains_document(&uri) {
            // Saving must not run project analysis on the input coordinator.
            // Use the existing worker lane and generation checks, without the
            // typing debounce, so requests remain responsive during the refresh.
            self.pending_slow_diagnostics.insert(
                uri.clone(),
                PendingDiagnostics {
                    generation: Some(*self.document_generations.get(&uri)?),
                    version: self.document_versions.get(&uri).copied(),
                    analysis_revision: self.analysis.revision(),
                    due_at: Instant::now(),
                },
            );
        }
        None
    }

    fn did_close_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        let params = message.get("params")?;
        let uri = document_uri(params)?.to_owned();

        let path = path_from_uri(&uri);
        self.analysis.close_document(&uri, &self.settings);
        let adopted = self.analysis.is_luau_path(&path);
        self.queue_pattern_corpus_path(path, Instant::now());
        self.pending_slow_diagnostics.remove(&uri);
        self.pending_fast_diagnostics.remove(&uri);
        self.pending_pull_fast_diagnostics.remove(&uri);
        self.last_published_diagnostics.remove(&uri);
        self.document_generations.remove(&uri);
        self.document_versions.remove(&uri);
        self.recent_document_changes.remove(&uri);
        self.clear_semantic_token_results(&uri);

        if adopted {
            self.queue_adopted_open_diagnostics(Instant::now());
        } else if self
            .analysis
            .is_standalone_luau_config(&path_from_uri(&uri))
        {
            self.queue_adopted_diagnostics_after_edit(&uri, Instant::now());
        }
        if self.client_pull_diagnostics {
            return None;
        }

        Some(vec![publish_diagnostics(&uri, Vec::new())])
    }

    fn did_change_watched_files_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        let changes = watched_file_changes(message);
        let mut source_changes = Vec::new();
        let mut deleted_sources = Vec::new();
        let mut should_reindex = false;
        let mut asset_changed = false;

        for change in changes {
            let path = path_from_uri(&change.uri);
            if self
                .analysis
                .refresh_standalone_luau_configuration(&path, &self.settings)
            {
                self.queue_adopted_diagnostics_after_edit(&change.uri, Instant::now());
                continue;
            }
            if self
                .analysis
                .is_output_manifest_path(&path_from_uri(&change.uri))
            {
                should_reindex = true;
                continue;
            }
            if super::analysis::is_luaurc_path(&path_from_uri(&change.uri))
                && self.analysis.is_luau_path(&path_from_uri(&change.uri))
            {
                self.analysis
                    .cache_disk_file(&change.uri, &self.workspace_folders, &self.settings);
                source_changes.push(change.uri);
                continue;
            }
            if is_config_uri(&change.uri) {
                self.analysis
                    .refresh_document_config_roots(&path_from_uri(&change.uri));
                should_reindex = true;
                continue;
            }

            if !self
                .analysis
                .is_source_uri(&change.uri, &self.workspace_folders, &self.settings)
            {
                if self
                    .analysis
                    .is_asset_uri(&change.uri, &self.workspace_folders, &self.settings)
                {
                    asset_changed = true;
                }
                continue;
            }

            match change.kind {
                FileChangeKind::Created | FileChangeKind::Changed => {
                    self.analysis.cache_disk_file(
                        &change.uri,
                        &self.workspace_folders,
                        &self.settings,
                    );
                    source_changes.push(change.uri);
                }
                FileChangeKind::Deleted => {
                    // A disk deletion does not close the client's text document.
                    // Keep its overlay so subsequent incremental edits still have
                    // a source and their document versions continue advancing.
                    if !self.analysis.contains_document(&change.uri) {
                        self.analysis.remove_file(&change.uri);
                    }
                    deleted_sources.push(change.uri);
                }
            }
        }

        if should_reindex {
            self.analysis
                .reindex_workspace(&self.workspace_folders, &self.settings);
        }

        let diagnostics_may_have_changed = should_reindex
            || asset_changed
            || !source_changes.is_empty()
            || !deleted_sources.is_empty();

        if diagnostics_may_have_changed {
            self.pending_slow_diagnostics
                .retain(|_, pending| pending.generation.is_none());
            self.pending_pull_fast_diagnostics.clear();
            self.analysis
                .refresh_open_documents(&self.workspace_folders, &self.settings);
            #[cfg(not(feature = "luau-migration-spike"))]
            self.reset_workspace_warm_queue();
        }

        if should_reindex {
            self.reset_pattern_corpus_queue();
        } else {
            let now = Instant::now();
            for uri in &source_changes {
                self.queue_pattern_corpus_path(path_from_uri(uri), now);
            }
            for uri in &deleted_sources {
                self.tombstone_pattern_corpus_path(&path_from_uri(uri));
            }
        }

        if diagnostics_may_have_changed && (should_reindex || self.analysis.has_luau_projects()) {
            self.queue_adopted_open_diagnostics(Instant::now());
        }
        if self.client_pull_diagnostics {
            return diagnostics_may_have_changed
                .then(|| self.diagnostic_refresh_notifications())
                .flatten();
        }

        let mut publications = Vec::new();
        let mut published = BTreeSet::new();

        for uri in source_changes {
            if self.analysis.is_luau_path(&path_from_uri(&uri)) {
                if !self.analysis.contains_document(&uri) {
                    self.pending_slow_diagnostics.insert(
                        uri,
                        PendingDiagnostics {
                            generation: None,
                            version: None,
                            analysis_revision: self.analysis.revision(),
                            due_at: Instant::now() + ADOPTED_DIAGNOSTICS_COALESCE,
                        },
                    );
                }
                continue;
            }
            let diagnostics = if self.analysis.contains_document(&uri) {
                self.diagnostics_for(&uri)
            } else {
                self.diagnostics_for_disk_file(&uri)
            };

            push_diagnostics_publication(&mut publications, &mut published, &uri, diagnostics);
        }

        for uri in deleted_sources {
            if self.analysis.is_luau_path(&path_from_uri(&uri)) {
                if !self.analysis.contains_document(&uri) {
                    self.pending_slow_diagnostics.remove(&uri);
                    self.last_published_diagnostics.remove(&uri);
                    push_diagnostics_publication(
                        &mut publications,
                        &mut published,
                        &uri,
                        Vec::new(),
                    );
                }
                continue;
            }
            let diagnostics = if self.analysis.contains_document(&uri) {
                self.diagnostics_for(&uri)
            } else {
                Vec::new()
            };
            push_diagnostics_publication(&mut publications, &mut published, &uri, diagnostics);
        }

        for uri in self.analysis.open_uris() {
            if self.analysis.is_luau_path(&path_from_uri(&uri)) {
                continue;
            }
            push_diagnostics_publication(
                &mut publications,
                &mut published,
                &uri,
                self.diagnostics_for(&uri),
            );
        }

        (!publications.is_empty()).then_some(publications)
    }

    fn did_change_workspace_folders_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        for removed in workspace_folders_from_change(message, "removed") {
            self.workspace_folders.retain(|folder| folder != &removed);
        }

        for added in workspace_folders_from_change(message, "added") {
            if !self.workspace_folders.iter().any(|folder| folder == &added) {
                self.workspace_folders.push(added);
            }
        }

        self.analysis
            .reindex_workspace(&self.workspace_folders, &self.settings);
        self.analysis
            .refresh_open_documents(&self.workspace_folders, &self.settings);
        #[cfg(not(feature = "luau-migration-spike"))]
        self.reset_workspace_warm_queue();
        self.reset_pattern_corpus_queue();
        self.pending_pull_fast_diagnostics.clear();

        self.queue_adopted_open_diagnostics(Instant::now());
        if self.client_pull_diagnostics {
            self.diagnostic_refresh_notifications()
        } else {
            Some(self.publish_all_open_diagnostics())
        }
    }

    fn did_change_configuration_notification(&mut self, message: &Value) -> Option<Vec<Value>> {
        let settings = WorkspaceSettings::from_did_change_configuration(message);
        if settings.apply_project_config(tua_core::ProjectConfig::default())
            != self
                .settings
                .apply_project_config(tua_core::ProjectConfig::default())
        {
            self.analysis.invalidate_standalone_luau_settings();
        }
        self.settings = settings;
        self.analysis
            .reindex_workspace(&self.workspace_folders, &self.settings);
        self.analysis
            .refresh_open_documents(&self.workspace_folders, &self.settings);
        #[cfg(not(feature = "luau-migration-spike"))]
        self.reset_workspace_warm_queue();
        self.reset_pattern_corpus_queue();
        self.pending_slow_diagnostics
            .retain(|_, pending| pending.generation.is_none());
        self.pending_pull_fast_diagnostics.clear();

        self.queue_adopted_open_diagnostics(Instant::now());
        if self.client_pull_diagnostics {
            return self.diagnostic_refresh_notifications();
        }

        Some(self.publish_all_open_diagnostics())
    }

    fn diagnostic_refresh_notifications(&mut self) -> Option<Vec<Value>> {
        (self.client_pull_diagnostics && self.client_diagnostic_refresh)
            .then(|| vec![workspace_diagnostic_refresh_request(self.next_request_id())])
    }

    fn publish_all_open_diagnostics(&self) -> Vec<Value> {
        self.analysis
            .open_uris()
            .into_iter()
            .filter(|uri| !self.analysis.is_luau_path(&path_from_uri(uri)))
            .map(|uri| publish_diagnostics(&uri, self.diagnostics_for(&uri)))
            .collect()
    }

    fn migration_diagnostics(&self, uri: &str) -> Option<Vec<Value>> {
        let diagnostic = self
            .analysis
            .luau_adoption_diagnostic(&path_from_uri(uri))?;
        let source = self.analysis.document_text(uri).unwrap_or("");
        Some(vec![lsp_diagnostic_from_core(diagnostic, source)])
    }

    pub(super) fn diagnostics_for(&self, uri: &str) -> Vec<Value> {
        if let Some(diagnostics) = self.migration_diagnostics(uri) {
            return diagnostics;
        }
        if is_config_uri(uri) {
            return self.configuration_diagnostics(uri);
        }
        if !self.analysis.contains_document(uri) || self.analysis.is_luau_path(&path_from_uri(uri))
        {
            return Vec::new();
        }

        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        snapshot
            .diagnostics_for_uri(uri)
            .into_iter()
            .map(|diagnostic| {
                let source = self.analysis.document_text(uri).unwrap_or("");
                super::protocol::lsp_diagnostic_from_core_with_snapshot(
                    diagnostic,
                    source,
                    Some(&snapshot),
                )
            })
            .chain(self.shader_diagnostics(uri))
            .collect()
    }

    pub(super) fn fast_diagnostics_for(&self, uri: &str) -> Vec<Value> {
        if let Some(diagnostics) = self.migration_diagnostics(uri) {
            return diagnostics;
        }
        if is_config_uri(uri) {
            return self.configuration_diagnostics(uri);
        }
        self.analysis
            .fast_diagnostics_for_uri(uri)
            .into_iter()
            .map(|diagnostic| {
                let source = self.analysis.document_text(uri).unwrap_or("");
                lsp_diagnostic_from_core(diagnostic, source)
            })
            .chain(self.shader_diagnostics(uri))
            .collect()
    }

    fn configuration_diagnostics(&self, uri: &str) -> Vec<Value> {
        use tua_core::config::{parse_config, ConfigError};

        let path = path_from_uri(uri);
        let source = self.analysis.document_text(uri);
        let diagnostic = match source {
            Some(text) => parse_config(text)
                .err()
                .map(|source| ConfigError::Parse { path, source }.to_diagnostic()),
            None => self
                .analysis
                .project_model_error()
                .filter(|error| error.file == path)
                .cloned(),
        };
        diagnostic
            .into_iter()
            .map(|item| lsp_diagnostic_from_core(item, source.unwrap_or("")))
            .collect()
    }

    fn queue_adopted_open_diagnostics(&mut self, now: Instant) {
        for uri in self.analysis.open_uris() {
            if self.analysis.is_luau_path(&path_from_uri(&uri)) {
                self.queue_adopted_document_diagnostics(uri, now);
            }
        }
    }

    fn queue_adopted_diagnostics_after_edit(&mut self, uri: &str, now: Instant) {
        let path = path_from_uri(uri);
        if self.analysis.is_standalone_luau(&path) {
            self.queue_adopted_document_diagnostics(uri.to_owned(), now);
        } else if self.analysis.is_standalone_luau_config(&path) {
            for uri in self.analysis.open_uris() {
                let sibling = path_from_uri(&uri);
                if sibling.parent() == path.parent() && self.analysis.is_standalone_luau(&sibling) {
                    self.queue_adopted_document_diagnostics(uri, now);
                }
            }
        } else {
            self.queue_adopted_open_diagnostics(now);
        }
    }

    fn queue_adopted_document_diagnostics(&mut self, uri: String, now: Instant) {
        let Some(generation) = self.document_generations.get(&uri).copied() else {
            return;
        };
        let version = self.document_versions.get(&uri).copied();
        self.pending_fast_diagnostics.remove(&uri);
        if self.client_pull_diagnostics {
            self.queue_pull_fast_diagnostics(uri, generation, version, now);
        } else {
            self.queue_slow_diagnostics(uri, generation, version, now);
        }
    }

    fn queue_slow_diagnostics(
        &mut self,
        uri: String,
        generation: u64,
        version: Option<i64>,
        now: Instant,
    ) {
        if self.client_pull_diagnostics {
            return;
        }

        let delay = if self.analysis.is_luau_path(&path_from_uri(&uri)) {
            ADOPTED_DIAGNOSTICS_COALESCE
        } else {
            SLOW_DIAGNOSTICS_DEBOUNCE
        };
        self.pending_slow_diagnostics.insert(
            uri,
            PendingDiagnostics {
                generation: Some(generation),
                version,
                analysis_revision: self.analysis.revision(),
                due_at: now + delay,
            },
        );
    }

    fn queue_expensive_fast_diagnostics(
        &mut self,
        uri: &str,
        generation: u64,
        version: Option<i64>,
    ) -> bool {
        if self.analysis.document_text(uri).unwrap_or("").len()
            < super::ASYNC_FAST_DIAGNOSTICS_SOURCE_BYTES
            && self.analysis.file_paths().len() < super::ASYNC_FAST_DIAGNOSTICS_PROJECT_FILES
        {
            self.pending_fast_diagnostics.remove(uri);
            return false;
        }

        self.pending_fast_diagnostics.insert(
            uri.to_owned(),
            PendingDiagnostics {
                generation: Some(generation),
                version,
                analysis_revision: self.analysis.revision(),
                due_at: Instant::now(),
            },
        );
        true
    }

    fn queue_pull_fast_diagnostics(
        &mut self,
        uri: String,
        generation: u64,
        version: Option<i64>,
        now: Instant,
    ) {
        if !self.client_pull_diagnostics || !self.client_diagnostic_refresh {
            return;
        }

        let delay = if self.analysis.is_luau_path(&path_from_uri(&uri)) {
            ADOPTED_DIAGNOSTICS_COALESCE
        } else {
            SLOW_DIAGNOSTICS_DEBOUNCE
        };
        self.pending_pull_fast_diagnostics.insert(
            uri,
            PendingDiagnostics {
                generation: Some(generation),
                version,
                analysis_revision: self.analysis.revision(),
                due_at: now + delay,
            },
        );
    }

    pub(super) fn next_slow_diagnostics_due(&self) -> Option<Instant> {
        self.pending_fast_diagnostics
            .values()
            .map(|pending| pending.due_at)
            .chain(self.pending_slow_diagnostics_due())
            .chain(self.pending_pull_fast_diagnostics_due())
            .min()
    }

    fn pending_slow_diagnostics_due(&self) -> Option<Instant> {
        self.pending_slow_diagnostics
            .values()
            .map(|pending| pending.due_at)
            .min()
    }

    fn pending_pull_fast_diagnostics_due(&self) -> Option<Instant> {
        if !self.client_pull_diagnostics || !self.client_diagnostic_refresh {
            return None;
        }

        self.pending_pull_fast_diagnostics
            .values()
            .map(|pending| pending.due_at)
            .min()
    }

    #[cfg(test)]
    pub(super) fn drain_due_slow_diagnostics(&mut self, now: Instant) -> Vec<Value> {
        let due = self
            .pending_slow_diagnostics
            .iter()
            .filter(|(_, pending)| pending.due_at <= now)
            .map(|(uri, _)| uri.clone())
            .collect::<Vec<_>>();

        let mut messages = self.drain_slow_diagnostics_for(due);
        if let Some(refresh) = self.drain_due_pull_diagnostic_refresh(now) {
            messages.push(refresh);
        }

        messages
    }

    pub(super) fn take_next_due_slow_diagnostic(
        &mut self,
        now: Instant,
    ) -> Option<(String, PendingDiagnostics)> {
        let uri = self
            .pending_slow_diagnostics
            .iter()
            .filter(|(_, pending)| pending.due_at <= now)
            .min_by_key(|(_, pending)| pending.due_at)
            .map(|(uri, _)| uri.clone())?;
        let mut pending = self.pending_slow_diagnostics.remove(&uri)?;
        // Bind the worker to the analysis snapshot it will actually read. A
        // file may have changed while this diagnostic was waiting in the
        // debounce queue, so the enqueue-time revision is not sufficient.
        pending.analysis_revision = self.analysis.revision();

        Some((uri, pending))
    }

    pub(super) fn take_next_due_fast_diagnostic(
        &mut self,
        now: Instant,
    ) -> Option<(String, PendingDiagnostics)> {
        let uri = self
            .pending_fast_diagnostics
            .iter()
            .filter(|(_, pending)| pending.due_at <= now)
            .min_by_key(|(_, pending)| pending.due_at)
            .map(|(uri, _)| uri.clone())?;
        let mut pending = self.pending_fast_diagnostics.remove(&uri)?;
        pending.analysis_revision = self.analysis.revision();
        Some((uri, pending))
    }

    pub(super) fn finish_fast_diagnostics(
        &mut self,
        uri: &str,
        pending: PendingDiagnostics,
        diagnostics: Vec<Value>,
    ) -> Option<Value> {
        if self.document_generations.get(uri).copied() != pending.generation
            || pending.version.is_some()
                && self.document_versions.get(uri).copied() != pending.version
            || !self.analysis.contains_document(uri)
        {
            return None;
        }
        if self.analysis.revision() != pending.analysis_revision {
            self.pending_fast_diagnostics.insert(
                uri.to_owned(),
                PendingDiagnostics {
                    analysis_revision: self.analysis.revision(),
                    due_at: Instant::now(),
                    ..pending
                },
            );
            return None;
        }
        self.publish_diagnostics_if_changed(uri, diagnostics)
    }

    pub(super) fn finish_slow_diagnostics(
        &mut self,
        uri: &str,
        pending: PendingDiagnostics,
        diagnostics: Vec<Value>,
    ) -> Option<Value> {
        if !self.pending_slow_source_is_current(uri, pending) {
            return None;
        }
        let current_analysis_revision = self.analysis.revision();
        if current_analysis_revision != pending.analysis_revision {
            // A dependency changed after the worker captured its snapshot.
            // Do not publish an answer from that old project state; queue a
            // fresh pass for the current document or disk source.
            self.pending_slow_diagnostics
                .entry(uri.to_owned())
                .or_insert(PendingDiagnostics {
                    analysis_revision: current_analysis_revision,
                    due_at: Instant::now(),
                    ..pending
                });
            return None;
        }

        self.publish_diagnostics_if_changed(uri, diagnostics)
    }

    fn pending_slow_source_is_current(&self, uri: &str, pending: PendingDiagnostics) -> bool {
        if self.document_generations.get(uri).copied() != pending.generation {
            return false;
        }
        if pending.generation.is_some() {
            return self.analysis.contains_document(uri)
                && (pending.version.is_none()
                    || self.document_versions.get(uri).copied() == pending.version);
        }
        #[cfg(feature = "luau-migration-spike")]
        {
            let path = path_from_uri(uri);
            self.analysis.is_luau_path(&path) && self.analysis.luau_source_text(&path).is_some()
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        false
    }

    pub(super) fn drain_all_pending_slow_diagnostics(&mut self) -> Vec<Value> {
        let pending = self
            .pending_slow_diagnostics
            .keys()
            .cloned()
            .collect::<Vec<_>>();

        self.drain_slow_diagnostics_for(pending)
    }

    fn drain_slow_diagnostics_for(&mut self, pending: Vec<String>) -> Vec<Value> {
        let mut publications = Vec::new();

        for uri in pending {
            let Some(job) = self.pending_slow_diagnostics.remove(&uri) else {
                continue;
            };
            if !self.pending_slow_source_is_current(&uri, job) {
                continue;
            }

            let diagnostics = if self.analysis.is_luau_path(&path_from_uri(&uri)) {
                let tokens = super::scheduler::RequestCancellation::new(true);
                let result = self.adopted_diagnostic_response(
                    &json!({"params":{"textDocument":{"uri":uri}}}),
                    &tokens,
                    false,
                );
                if let Some(related) = result
                    .get("tuaRelatedDiagnostics")
                    .and_then(Value::as_object)
                {
                    for (related_uri, diagnostics) in related {
                        if let Some(items) = diagnostics.as_array() {
                            publications.push(publish_diagnostics(related_uri, items.clone()));
                        }
                    }
                }
                let Some(items) = result.get("result").and_then(Value::as_array) else {
                    continue;
                };
                items.clone()
            } else {
                self.diagnostics_for(&uri)
            };
            if let Some(publication) = self.publish_diagnostics_if_changed(&uri, diagnostics) {
                publications.push(publication);
            }
        }

        publications
    }

    pub(super) fn drain_due_pull_diagnostic_refresh(&mut self, now: Instant) -> Option<Value> {
        if !self.client_pull_diagnostics || !self.client_diagnostic_refresh {
            return None;
        }

        let due = self
            .pending_pull_fast_diagnostics
            .iter()
            .filter(|(_, pending)| pending.due_at <= now)
            .map(|(uri, _)| uri.clone())
            .collect::<Vec<_>>();

        if due.is_empty() {
            return None;
        }

        for uri in due {
            self.pending_pull_fast_diagnostics.remove(&uri);
        }

        Some(workspace_diagnostic_refresh_request(self.next_request_id()))
    }

    fn bump_document_generation(&mut self, uri: &str, version: Option<i64>) -> u64 {
        let generation = self
            .document_generations
            .get(uri)
            .copied()
            .unwrap_or_default()
            + 1;

        self.document_generations.insert(uri.to_owned(), generation);
        if let Some(version) = version {
            self.document_versions.insert(uri.to_owned(), version);
        }

        generation
    }

    fn publish_tracked_diagnostics(&mut self, uri: &str, mut diagnostics: Vec<Value>) -> Value {
        diagnostics
            .retain(|diagnostic| diagnostic.get("code").and_then(Value::as_str) != Some("TL2016"));
        diagnostics.extend(self.shader_diagnostics(uri));
        self.last_published_diagnostics
            .insert(uri.to_owned(), diagnostics.clone());

        publish_diagnostics(uri, diagnostics)
    }

    fn publish_diagnostics_if_changed(
        &mut self,
        uri: &str,
        diagnostics: Vec<Value>,
    ) -> Option<Value> {
        if self
            .last_published_diagnostics
            .get(uri)
            .is_some_and(|previous| previous == &diagnostics)
        {
            return None;
        }

        Some(self.publish_tracked_diagnostics(uri, diagnostics))
    }

    fn diagnostics_for_disk_file(&self, uri: &str) -> Vec<Value> {
        if let Some(diagnostics) = self.migration_diagnostics(uri) {
            return diagnostics;
        }
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        snapshot
            .diagnostics_for_uri(uri)
            .into_iter()
            .map(|diagnostic| {
                let source = snapshot.source(&path_from_uri(uri)).unwrap_or("");
                super::protocol::lsp_diagnostic_from_core_with_snapshot(
                    diagnostic,
                    source,
                    Some(&snapshot),
                )
            })
            .chain(self.shader_diagnostics(uri))
            .collect()
    }

    fn document_diagnostic_response(&self, message: &Value) -> Value {
        let now = Instant::now();
        let diagnostics = message
            .get("params")
            .and_then(document_uri)
            .map(|uri| self.diagnostics_for_uri_for_pull_request(uri, now))
            .unwrap_or_default();

        super::protocol::document_diagnostic_report(diagnostics)
    }

    fn diagnostics_for_uri_for_pull_request(&self, uri: &str, now: Instant) -> Vec<Value> {
        if self.should_use_pull_fast_diagnostics(uri, now) {
            return self.fast_diagnostics_for(uri);
        }

        self.diagnostics_for_uri(uri)
    }

    fn should_use_pull_fast_diagnostics(&self, uri: &str, now: Instant) -> bool {
        if self.analysis.is_luau_path(&path_from_uri(uri))
            || !self.client_pull_diagnostics
            || !self.analysis.contains_document(uri)
        {
            return false;
        }

        let Some(pending) = self.pending_pull_fast_diagnostics.get(uri) else {
            return false;
        };

        if pending.due_at <= now {
            return false;
        }
        if self.document_generations.get(uri).copied() != pending.generation {
            return false;
        }
        if pending.version.is_some() && self.document_versions.get(uri).copied() != pending.version
        {
            return false;
        }

        true
    }

    fn diagnostics_for_uri(&self, uri: &str) -> Vec<Value> {
        if self.analysis.contains_document(uri) {
            self.diagnostics_for(uri)
        } else {
            self.diagnostics_for_disk_file(uri)
        }
    }

    fn background_request_backlog_result(&self, message: &Value, method: &str) -> Option<Value> {
        let uri = self.active_edit_background_request_uri(message, method)?;

        // A pull refresh is the client's only prompt to request the complete
        // project result for this edit. Once the debounce has elapsed, an
        // input backlog must not replace that answer with fast diagnostics:
        // the client may otherwise keep an incomplete result indefinitely.
        if method == "textDocument/diagnostic"
            && !self.should_use_pull_fast_diagnostics(uri, Instant::now())
        {
            return None;
        }

        Some(match method {
            "textDocument/diagnostic" => {
                super::protocol::document_diagnostic_report(self.fast_diagnostics_for(uri))
            }
            "textDocument/semanticTokens/full"
            | "textDocument/semanticTokens/full/delta"
            | "textDocument/semanticTokens/range" => json!({ "data": [] }),
            _ => json!([]),
        })
    }

    fn background_request_skip_debug_context(
        &self,
        message: &Value,
        method: &str,
    ) -> Option<String> {
        if self.trace_config.log_verbosity < LogVerbosity::Debug {
            return None;
        }

        let uri = self.active_edit_background_request_uri(message, method)?;
        let changed_at = self.recent_document_changes.get(uri)?;
        let elapsed = changed_at.elapsed();
        let remaining = ACTIVE_EDIT_BACKGROUND_REQUEST_COOLDOWN.saturating_sub(elapsed);

        Some(format!(
            "method={method} uri={uri} sinceChangeMs={} cooldownRemainingMs={}",
            elapsed.as_millis(),
            remaining.as_millis()
        ))
    }

    fn active_edit_background_request_uri<'a>(
        &self,
        message: &'a Value,
        method: &str,
    ) -> Option<&'a str> {
        if !self.input_backlog_active || !edit_background_request_should_yield(method) {
            return None;
        }

        let uri = message.get("params").and_then(document_uri)?;
        if self.analysis.is_luau_path(&path_from_uri(uri)) {
            return None;
        }
        let changed_at = self.recent_document_changes.get(uri)?;

        (changed_at.elapsed() < ACTIVE_EDIT_BACKGROUND_REQUEST_COOLDOWN).then_some(uri)
    }

    fn hover_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let position = request.position()?;
        if is_config_uri(request.uri) {
            let source = self.analysis.document_text(request.uri)?;

            return super::config::hover_response(source, position);
        }

        #[cfg(feature = "luau-migration-spike")]
        {
            None
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        {
            if let Some(hover) = self.analysis.fast_hover_for_uri(request.uri, position) {
                return Some(lsp_hover_from_core(hover, request.source));
            }

            let snapshot = {
                let _profile = tua_core::profile::span("lsp.hover.snapshot");

                self.analysis
                    .snapshot(&self.workspace_folders, &self.settings)
            };
            let hover = {
                let _profile = tua_core::profile::span("lsp.hover.query");

                snapshot.hover(&request.path, position)?
            };

            Some(lsp_hover_from_core(hover, request.source))
        }
    }

    fn completion_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let Some(position) = request.position() else {
            return json!([]);
        };
        let Some(source) = self.analysis.document_text(request.uri) else {
            return json!([]);
        };
        if is_config_uri(request.uri) {
            return super::config::completion_response(source, position, &request.path);
        }

        #[cfg(feature = "luau-migration-spike")]
        {
            json!([])
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        {
            if let Some(completions) = self
                .analysis
                .fast_field_completion_for_uri(request.uri, position)
            {
                if !completions.is_empty() {
                    return lsp_completion_array(
                        request.uri,
                        position,
                        source,
                        completions,
                        self.client_completion_label_details,
                        self.client_completion_snippets,
                    );
                }
            }
            if completion_request_is_invoked(message) {
                if let Some((position, mut completions)) = self
                    .analysis
                    .fast_identifier_completion_for_uri(request.uri, position)
                {
                    let snapshot = self
                        .analysis
                        .snapshot(&self.workspace_folders, &self.settings);
                    snapshot.augment_auto_import_completions(
                        &request.path,
                        position,
                        &mut completions,
                    );
                    return lsp_completion_array(
                        request.uri,
                        position,
                        source,
                        completions,
                        self.client_completion_label_details,
                        self.client_completion_snippets,
                    );
                }
            }

            let snapshot = {
                let _profile = tua_core::profile::span("lsp.completion.snapshot");

                self.analysis
                    .snapshot(&self.workspace_folders, &self.settings)
            };
            let mut completions = {
                let _profile = tua_core::profile::span("lsp.completion.query");

                snapshot.completion(&request.path, position)
            };
            let primary_candidate_count = completions.len();

            completions.extend(snapshot.multi_token_completion(
                &request.path,
                position,
                primary_candidate_count,
            ));

            lsp_completion_array(
                request.uri,
                position,
                source,
                completions,
                self.client_completion_label_details,
                self.client_completion_snippets,
            )
        }
    }

    fn completion_resolve_response(&self, message: Value) -> Value {
        let Some(item) = message.get("params").cloned() else {
            return Value::Null;
        };
        #[cfg(feature = "luau-migration-spike")]
        {
            item
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        {
            let Some(data) = completion_resolve_data(&item) else {
                return item;
            };

            let path = path_from_uri(&data.uri);
            if self.analysis.is_luau_path(&path) {
                return item;
            }
            let snapshot = {
                let _profile = tua_core::profile::span("lsp.completion.resolve.snapshot");

                self.analysis
                    .snapshot(&self.workspace_folders, &self.settings)
            };
            let completion = {
                let _profile = tua_core::profile::span("lsp.completion.resolve.query");

                snapshot.resolve_completion(
                    &path,
                    data.position,
                    &data.label,
                    data.kind,
                    data.module_path.as_deref(),
                    data.source_module.as_deref(),
                )
            };

            lsp_resolved_completion_item(
                item,
                completion.and_then(|completion| {
                    completion_for_client(completion, self.client_completion_snippets)
                }),
                snapshot.source(&path).unwrap_or(""),
            )
        }
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn signature_help_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let position = request.position()?;
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.signature_help.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let help = {
            let _profile = tua_core::profile::span("lsp.signature_help.query");

            snapshot.signature_help(&request.path, position)?
        };

        Some(lsp_signature_help_from_core(help))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn definition_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let position = request.position()?;
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.definition.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let definition = {
            let _profile = tua_core::profile::span("lsp.definition.query");

            snapshot.definitions(&request.path, position)
        };

        match definition.len() {
            0 => None,
            1 => Some(lsp_location_from_core(
                definition.into_iter().next()?,
                &snapshot,
            )),
            _ => Some(Value::Array(
                definition
                    .into_iter()
                    .map(|item| lsp_location_from_core(item, &snapshot))
                    .collect(),
            )),
        }
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn type_definition_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let position = request.position()?;
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.type_definition.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let definition = {
            let _profile = tua_core::profile::span("lsp.type_definition.query");

            snapshot.type_definition(&request.path, position)?
        };

        Some(lsp_location_from_core(definition, &snapshot))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn implementation_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let Some(position) = request.position() else {
            return json!([]);
        };
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.implementation.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let definitions = {
            let _profile = tua_core::profile::span("lsp.implementation.query");

            snapshot.implementation(&request.path, position)
        };

        Value::Array(
            definitions
                .into_iter()
                .map(|item| lsp_location_from_core(item, &snapshot))
                .collect(),
        )
    }

    fn builtin_document_response(&self, message: &Value) -> Option<Value> {
        let uri = message.get("params")?.get("uri")?.as_str()?;
        let source = tua_core::builtin_definition_document(uri)?;

        Some(Value::String(source))
    }

    fn project_layout_response(&self, message: &Value) -> Value {
        let Some(uri) = message
            .get("params")
            .and_then(|params| params.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Null;
        };
        let path = path_from_uri(uri);
        let Some(workspace_root) = self
            .workspace_folders
            .iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
        else {
            return Value::Null;
        };
        let Ok(model) = ProjectModel::load_for_path(&path) else {
            return Value::Null;
        };
        let Some(project) = model.primary_workspace() else {
            return Value::Null;
        };
        let generated_path = project
            .lua_output_paths_for_tua_source(&path)
            .and_then(|paths| {
                if path == project.configured_main_source_path() {
                    paths.last().cloned()
                } else {
                    paths.first().cloned()
                }
            });
        let test_source_root = project
            .test_source_root()
            .unwrap_or_else(|| project.primary_source_root().to_path_buf());

        json!({
            "workspaceUri": uri_from_path(workspace_root),
            "configUri": project.config_found().then(|| uri_from_path(project.config_path())),
            "projectUri": uri_from_path(project.root()),
            "sourceUri": uri_from_path(project.primary_source_root()),
            "outputUri": uri_from_path(project.primary_output_root()),
            "mainSource": project.configured_main().to_string_lossy(),
            "target": project.target().raw,
            "generatedUri": generated_path.as_deref().map(uri_from_path),
            "moduleName": project.module_name_for_path(&path),
            "testSourceUri": uri_from_path(&test_source_root),
        })
    }

    fn cache_stats_response(&self) -> Value {
        let stats = self.analysis.cache_stats();
        let corpus = self.analysis.project_pattern_corpus_stats();
        let corpus_disposals = self
            .pattern_corpus
            .disposals
            .lock()
            .expect("pattern corpus disposal queue lock poisoned")
            .len();

        let mut result = json!({
            "parse": {
                "hits": stats.parse_hits,
                "misses": stats.parse_misses
            },
            "hir": {
                "hits": stats.hir_hits,
                "misses": stats.hir_misses
            },
            "scope": {
                "hits": stats.scope_hits,
                "misses": stats.scope_misses
            },
            "typeEnvironment": {
                "hits": stats.type_environment_hits,
                "misses": stats.type_environment_misses
            },
            "diagnostics": {
                "hits": stats.diagnostics_hits,
                "misses": stats.diagnostics_misses
            },
            "moduleExports": {
                "hits": stats.module_export_hits,
                "misses": stats.module_export_misses
            },
            "requireEdges": {
                "hits": stats.require_edge_hits,
                "misses": stats.require_edge_misses
            },
            "symbolIndex": {
                "hits": stats.symbol_index_hits,
                "misses": stats.symbol_index_misses
            },
            "usageIndex": {
                "hits": stats.usage_index_hits,
                "misses": stats.usage_index_misses
            },
            "completionContext": {
                "hits": stats.completion_context_hits,
                "misses": stats.completion_context_misses
            },
            "inlineCompletion": {
                "requests": stats.inline_completion_requests,
                "skippedOversized": stats.inline_skipped_oversized,
                "cachePeek": hit_miss(stats.inline_cache_peek_hits, stats.inline_cache_peek_misses),
                "candidateAttempts": stats.inline_validation_attempts,
                "candidateParses": stats.inline_candidate_parses,
                "baselineParses": stats.inline_baseline_parses,
                "candidateParseDistribution": inline_parse_distribution(&stats),
                "returnedParseDistribution": inline_returned_parse_distribution(&stats),
                "editedParseSufficient": stats.inline_edited_parse_sufficient,
                "candidatesReturned": stats.inline_candidates_returned,
                "statisticalScopeFiles": stats.inline_statistical_scope_files,
                "statisticalScopeBytes": stats.inline_statistical_scope_bytes,
                "parsesPerRequest": ratio(
                    stats.inline_candidate_parses + stats.inline_baseline_parses,
                    stats.inline_completion_requests
                ),
                "editedParseSufficiencyRate": ratio(
                    stats.inline_edited_parse_sufficient,
                    stats.inline_candidate_parses
                )
            },
            "nativeLuau": self.analysis.luau_session_health(),
            "workspaceWarm": self.workspace_warm_stats(),
            "patternCorpus": {
                "enabled": self.pattern_corpus.enabled,
                "generation": self.pattern_corpus.generation,
                "discovered": self.pattern_corpus.files_discovered,
                "queued": self.pattern_corpus.pending.len(),
                "inFlight": self.pattern_corpus.in_flight.len()
                    + usize::from(self.pattern_corpus.remerge_in_flight),
                "batchesCompleted": self.pattern_corpus.batches_completed,
                "filesBuilt": self.pattern_corpus.files_built,
                "adopted": self.pattern_corpus.adopted,
                "tombstoned": self.pattern_corpus.tombstoned,
                "stale": self.pattern_corpus.stale,
                "skipped": self.pattern_corpus.skipped,
                "overBudget": self.pattern_corpus.over_budget,
                "fileLimit": self.pattern_corpus.file_limit,
                "generationRejections": self.pattern_corpus.generation_rejections,
                "lineageRejections": self.pattern_corpus.lineage_rejections,
                "cancelledBatches": self.pattern_corpus.cancelled_batches,
                "remerges": self.pattern_corpus.remerges,
                "remergePending": self.pattern_corpus.remerge_pending,
                "remergeInFlight": self.pattern_corpus.remerge_in_flight,
                "remergeRejections": self.pattern_corpus.remerge_rejections,
                "disposalsQueued": corpus_disposals,
                "lastBuildMs": self.pattern_corpus.last_build_ms,
                "files": corpus.files,
                "baseFiles": corpus.base_files,
                "overlayFiles": corpus.overlay_files,
                "tombstones": corpus.tombstones,
                "approximateBytes": corpus.approximate_bytes
            },
            "invalidations": stats.invalidations,
            "dependentInvalidations": stats.dependent_invalidations
        });
        result["nativeCompletionCache"] = json!(self.scheduler_health.native_completion);
        result["nativeDefinitionCache"] = json!(self.scheduler_health.native_definition);
        result["nativeInlayCache"] = json!(self.scheduler_health.native_inlay);
        result
    }

    fn health_response(&self) -> Value {
        let stats = self.analysis.cache_stats();
        let cache_hits = cache_hits(&stats);
        let cache_misses = cache_misses(&stats);
        let warm = self.workspace_warm_stats();
        let warm_queued = warm.queued_high + warm.queued_low;
        let warm_coverage = percentage(warm.warmed, warm.discovered);
        let corpus = self.analysis.project_pattern_corpus_stats();
        let corpus_queued = self.pattern_corpus.pending.len();
        let corpus_in_flight = self.pattern_corpus.in_flight.len()
            + usize::from(self.pattern_corpus.remerge_in_flight);
        let corpus_disposals = self
            .pattern_corpus
            .disposals
            .lock()
            .expect("pattern corpus disposal queue lock poisoned")
            .len();
        let latency = latency_summary(&self.request_health.recent_latencies);
        let queue_total = self.scheduler_health.coordinator_queue_depth
            + self.scheduler_health.in_flight_jobs
            + warm_queued
            + corpus_queued
            + corpus_disposals;

        let mut result = json!({
            "revision": self.analysis.revision(),
            "documents": {
                "open": self.document_versions.len(),
                "recentChanges": self.recent_document_changes.len()
            },
            "workspaceWarm": {
                "enabled": warm.enabled,
                "discovered": warm.discovered,
                "warmed": warm.warmed,
                "failed": warm.failed,
                "queuedHigh": warm.queued_high,
                "queuedLow": warm.queued_low,
                "queued": warm_queued,
                "coveragePercent": warm_coverage,
                "snapshotReadyRevision": warm.snapshot_ready_revision,
                "snapshotFailedRevision": warm.snapshot_failed_revision,
                "staleResults": warm.stale_results
            },
            "queue": {
                "coordinator": self.scheduler_health.coordinator_queue_depth,
                "inFlight": self.scheduler_health.in_flight_jobs,
                "workspaceWarmHigh": warm.queued_high,
                "workspaceWarmLow": warm.queued_low,
                "patternCorpus": corpus_queued,
                "total": queue_total
            },
            "patternCorpus": {
                "enabled": self.pattern_corpus.enabled,
                "generation": self.pattern_corpus.generation,
                "queued": corpus_queued,
                "inFlight": corpus_in_flight,
                "files": corpus.files,
                "baseFiles": corpus.base_files,
                "overlayFiles": corpus.overlay_files,
                "tombstones": corpus.tombstones,
                "approximateBytes": corpus.approximate_bytes,
                "stale": self.pattern_corpus.stale,
                "generationRejections": self.pattern_corpus.generation_rejections,
                "lineageRejections": self.pattern_corpus.lineage_rejections,
                "cancelledBatches": self.pattern_corpus.cancelled_batches,
                "remergePending": self.pattern_corpus.remerge_pending,
                "remergeInFlight": self.pattern_corpus.remerge_in_flight,
                "remergeRejections": self.pattern_corpus.remerge_rejections,
                "disposalsQueued": corpus_disposals,
                "lastBuildMs": self.pattern_corpus.last_build_ms
            },
            "cache": {
                "hits": cache_hits,
                "misses": cache_misses,
                "hitRate": percentage(cache_hits, cache_hits + cache_misses),
                "parse": hit_miss(stats.parse_hits, stats.parse_misses),
                "hir": hit_miss(stats.hir_hits, stats.hir_misses),
                "scope": hit_miss(stats.scope_hits, stats.scope_misses),
                "typeEnvironment": hit_miss(
                    stats.type_environment_hits,
                    stats.type_environment_misses
                ),
                "diagnostics": hit_miss(stats.diagnostics_hits, stats.diagnostics_misses),
                "moduleExports": hit_miss(stats.module_export_hits, stats.module_export_misses),
                "requireEdges": hit_miss(stats.require_edge_hits, stats.require_edge_misses),
                "symbolIndex": hit_miss(stats.symbol_index_hits, stats.symbol_index_misses),
                "usageIndex": hit_miss(stats.usage_index_hits, stats.usage_index_misses),
                "completionContext": hit_miss(
                    stats.completion_context_hits,
                    stats.completion_context_misses
                ),
                "inlineCurrentFile": hit_miss(
                    stats.inline_cache_peek_hits,
                    stats.inline_cache_peek_misses
                )
            },
            "inlineCompletion": {
                "requests": stats.inline_completion_requests,
                "skippedOversized": stats.inline_skipped_oversized,
                "candidateAttempts": stats.inline_validation_attempts,
                "candidateParses": stats.inline_candidate_parses,
                "baselineParses": stats.inline_baseline_parses,
                "candidateParseDistribution": inline_parse_distribution(&stats),
                "returnedParseDistribution": inline_returned_parse_distribution(&stats),
                "editedParseSufficient": stats.inline_edited_parse_sufficient,
                "candidatesReturned": stats.inline_candidates_returned,
                "parsesPerRequest": ratio(
                    stats.inline_candidate_parses + stats.inline_baseline_parses,
                    stats.inline_completion_requests
                ),
                "editedParseSufficiencyRate": ratio(
                    stats.inline_edited_parse_sufficient,
                    stats.inline_candidate_parses
                )
            },
            "staleResults": {
                "requests": self.request_health.stale_results,
                "workspaceWarm": warm.stale_results,
                "patternCorpus": self.pattern_corpus.stale + self.pattern_corpus.generation_rejections,
                "total": self.request_health.stale_results
                    + warm.stale_results
                    + self.pattern_corpus.stale
                    + self.pattern_corpus.generation_rejections
            },
            "latency": latency
        });
        result["nativeCompletionCache"] = json!(self.scheduler_health.native_completion);
        result["nativeDefinitionCache"] = json!(self.scheduler_health.native_definition);
        result["nativeInlayCache"] = json!(self.scheduler_health.native_inlay);
        result
    }

    fn reset_completion_stats_response(&mut self) -> Value {
        let removed_files = self
            .analysis
            .reset_completion_adaptive_stats(&self.workspace_folders, &self.settings);

        json!({
            "removedFiles": removed_files
        })
    }

    #[cfg(feature = "luau-migration-spike")]
    fn retained_signal_graph_response(
        &self,
        id: Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::LuauEditorOperation;
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate native Signal graph cancellation".into(),
            );
        };
        let mut graph = tua_core::SignalGraph::default();
        if let Err(error) = self.analysis.collect_luau_game_graphs(
            LuauEditorOperation::SignalGraph,
            cancellation,
            |analysis| graph.events.extend(analysis.signal_catalog.graph().events),
        ) {
            return adopted_error(id, error);
        }
        graph.events.sort_by(|left, right| left.id.cmp(&right.id));
        response(
            id,
            super::protocol::lsp_signal_graph_from_sources(graph, |path| {
                self.analysis.luau_source_text(path)
            }),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn signal_graph_response(&self) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        lsp_signal_graph_from_core(snapshot.signal_graph(), &snapshot)
    }

    #[cfg(feature = "luau-migration-spike")]
    fn retained_asset_inventory_response(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let (mut inventory, complete) =
            match self.analysis.retained_asset_inventory(tokens.luau.as_ref()) {
                Ok(result) => result,
                Err(error) => return adopted_error(id, error),
            };
        if message
            .pointer("/params/diagnosticsOnly")
            .and_then(Value::as_bool)
            == Some(true)
        {
            inventory.assets.clear();
        }
        let mut result = json!({
            "analysisRevision": self.analysis.revision(),
            "inventory": super::protocol::lsp_asset_inventory_from_sources(inventory, |path| self.analysis.luau_source_text(path)),
        });
        if self.analysis.has_luau_projects() {
            result["coverage"] = json!(if complete {
                "static-typed"
            } else {
                "checked-typed-partial"
            });
        }
        response(id, result)
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn asset_inventory_response(&self, message: &Value) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let diagnostics_only = message
            .get("params")
            .and_then(|params| params.get("diagnosticsOnly"))
            .and_then(Value::as_bool)
            == Some(true);
        let inventory = if diagnostics_only {
            AssetInventory {
                assets: Vec::new(),
                diagnostics: snapshot.asset_inventory_diagnostics(),
            }
        } else {
            snapshot.asset_inventory()
        };

        json!({
            "analysisRevision": snapshot.revision(),
            "inventory": lsp_asset_inventory_from_core(inventory, &snapshot)
        })
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn module_dependency_graph_response(&self) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        json!({
            "analysisRevision": snapshot.revision(),
            "graph": lsp_module_dependency_graph_from_core(snapshot.module_dependency_graph(), &snapshot)
        })
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn localization_catalog_response(&self, id: Value, message: &Value) -> Value {
        let params = message.get("params");
        let search = params
            .and_then(|params| params.get("search"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let offset = params
            .and_then(|params| params.get("offset"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let source_uri = params
            .and_then(|params| params.get("uri"))
            .and_then(Value::as_str);
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let page = snapshot.localization_page(source_uri, search, offset, 100);
        let rows = page.rows.into_iter().map(|row| json!({
            "key": row.key,
            "source": row.source.map(|cell| {
                let range = cell.path.as_ref().zip(cell.span).and_then(|(path, span)| snapshot.source(path).map(|source| lsp_range_for_source(source, span)));
                json!({ "preview": cell.preview, "placeholders": cell.placeholders, "uri": cell.path.as_deref().map(uri_from_path), "range": range })
            }),
            "cells": row.cells.into_iter().map(|cell| {
                let range = cell.path.as_ref().zip(cell.span).and_then(|(path, span)| snapshot.source(path).map(|source| lsp_range_for_source(source, span)));
                json!({ "locale": cell.locale, "status": cell.status, "preview": cell.preview,
                    "forms": cell.forms, "placeholders": cell.placeholders,
                    "uri": cell.path.as_deref().map(uri_from_path), "range": range })
            }).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        response(
            id,
            json!({ "analysisRevision": snapshot.revision(), "enabled": page.enabled,
            "locales": page.locales, "total": page.total, "offset": offset, "rows": rows }),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn ecs_graph_response(&self) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        json!({
            "analysisRevision": snapshot.revision(),
            "graph": lsp_ecs_graph_from_core(snapshot.ecs_graph(), &snapshot)
        })
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn object_pool_graph_response(&self) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        json!({
            "analysisRevision": snapshot.revision(),
            "graph": lsp_object_pool_graph_from_core(snapshot.object_pool_graph(), &snapshot)
        })
    }

    #[cfg(feature = "luau-migration-spike")]
    fn retained_game_graph_response(
        &self,
        id: Value,
        pool: bool,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::LuauEditorOperation;
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate native game graph cancellation".into(),
            );
        };
        let mut pools = tua_core::ObjectPoolGraph::default();
        let mut ecs = tua_core::EcsGraph::default();
        let operation = if pool {
            LuauEditorOperation::ObjectPoolGraph
        } else {
            LuauEditorOperation::EcsGraph
        };
        if let Err(error) =
            self.analysis
                .collect_luau_game_graphs(operation, cancellation, |analysis| {
                    if pool {
                        let graph = analysis.object_pool_graph;
                        pools.pools.extend(graph.pools);
                        pools.operations.extend(graph.operations);
                        pools.insights.extend(graph.insights);
                    } else {
                        let graph = analysis.ecs_graph;
                        ecs.components.extend(graph.components);
                        ecs.systems.extend(graph.systems);
                        ecs.queries.extend(graph.queries);
                        ecs.insights.extend(graph.insights);
                    }
                })
        {
            return adopted_error(id, error);
        }
        let source = |path: &std::path::Path| self.analysis.luau_source_text(path);
        let graph = if pool {
            pools
                .pools
                .sort_by(|left, right| left.name.cmp(&right.name).then(left.id.cmp(&right.id)));
            if pools
                .pools
                .iter()
                .map(|fact| &fact.path)
                .chain(pools.operations.iter().map(|fact| &fact.path))
                .chain(pools.insights.iter().map(|fact| &fact.path))
                .any(|path| source(path).is_none())
            {
                return error_response(
                    id,
                    -32603,
                    "ObjectPool graph source is no longer available".into(),
                );
            }
            crate::server::protocol::lsp_object_pool_graph_from_sources(pools, source)
        } else {
            ecs.components.sort_by(|left, right| {
                left.runtime_name
                    .cmp(&right.runtime_name)
                    .then(left.id.cmp(&right.id))
            });
            if ecs
                .components
                .iter()
                .map(|fact| &fact.path)
                .chain(ecs.systems.iter().map(|fact| &fact.path))
                .chain(ecs.queries.iter().map(|fact| &fact.path))
                .chain(ecs.insights.iter().map(|fact| &fact.path))
                .any(|path| source(path).is_none())
            {
                return error_response(
                    id,
                    -32603,
                    "ECS graph source is no longer available".into(),
                );
            }
            crate::server::protocol::lsp_ecs_graph_from_sources(ecs, source)
        };
        response(
            id,
            json!({"analysisRevision": self.analysis.revision(), "graph": graph}),
        )
    }

    #[cfg(feature = "luau-migration-spike")]
    fn retained_audio_graph_response(
        &self,
        id: Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::LuauEditorOperation;
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate native Audio graph cancellation".into(),
            );
        };
        let mut graph = tua_core::AudioGraph::default();
        if let Err(error) = self.analysis.collect_luau_game_graphs(
            LuauEditorOperation::AudioGraph,
            cancellation,
            |analysis| graph.systems.extend(analysis.audio_graph.systems),
        ) {
            return adopted_error(id, error);
        }
        graph.systems.sort_by(|left, right| left.id.cmp(&right.id));
        let source = |path: &std::path::Path| self.analysis.luau_source_text(path);
        if graph
            .systems
            .iter()
            .any(|system| source(&system.path).is_none())
        {
            return error_response(
                id,
                -32603,
                "Audio graph source is no longer available".into(),
            );
        }
        response(
            id,
            json!({
                "analysisRevision": self.analysis.revision(),
                "graph": crate::server::protocol::lsp_audio_graph_from_sources(graph, source)
            }),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn audio_graph_response(&self) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        json!({
            "analysisRevision": snapshot.revision(),
            "graph": crate::server::protocol::lsp_audio_graph_from_core(snapshot.audio_graph(), &snapshot)
        })
    }

    fn dialogue_preview_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!({"analysisRevision": null, "documentVersion": null, "preview": null});
        };
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let mock = request.params.get("mockContext").map(|value| {
            value
                .as_str()
                .ok_or_else(|| "mockContext must be JSON text".to_owned())
                .and_then(tua_core::dialogue_asset::mock::DialogueMockContext::parse)
        });
        let mock_error = mock.as_ref().and_then(|result| result.as_ref().err());
        let facts = mock.as_ref().and_then(|result| result.as_ref().ok());
        json!({
            "analysisRevision": snapshot.revision(),
            "documentVersion": self.document_versions.get(request.uri).copied(),
            "mockError": mock_error,
            "preview": snapshot.dialogue_preview(&request.path).map(|preview| {
                let evaluated = facts.map(|facts| preview.evaluate_conditions(facts));
                let text = facts.map(|facts| preview.format_texts(facts));
                let mut output = super::protocol::lsp_dialogue_preview_from_core(preview, request.source);
                output["mock"] = evaluated.map(|mock| {
                    let mut result = super::protocol::lsp_dialogue_mock_from_core(mock, request.source);
                    result["text"] = text.map(|text| super::protocol::lsp_dialogue_mock_text_from_core(text, request.source)).unwrap_or(Value::Null);
                    result
                }).unwrap_or(Value::Null);
                output
            })
        })
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_inspector_response(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(request) = self.document_request(message) else {
            return error_response(id, -32602, "Expected open text document".into());
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate native preview cancellation".into(),
            );
        };
        use tua_core::analysis::luau_spike::{LuauEditorOperation, LuauQuery};
        let analysis = match self.analysis.luau_analysis(
            &request.path,
            &[LuauQuery {
                id: "inspect".into(),
                position: SourcePosition { line: 1, column: 1 },
                complete: false,
                operation: Some(LuauEditorOperation::Inspect),
                options: None,
            }],
            cancellation,
        ) {
            Ok(analysis) => analysis,
            Err(error) => return adopted_error(id, error),
        };
        if analysis.analysis.status != tua_core::analysis::luau_spike::LuauStatus::Checked {
            return error_response(
                id,
                -32603,
                format!(
                    "Native inspection did not return checked facts: {:?}",
                    analysis.analysis.status
                ),
            );
        }
        let kind = request.params.get("kind").and_then(Value::as_str);
        let inspect = |position| {
            let mut items = self.analysis.adopted_inspections(&analysis, position);
            if let Some(kind) = kind {
                items.retain(|item| {
                    matches!(
                        (kind, item),
                        ("spriteSheet", InspectorItem::SpriteSheet(_))
                            | ("stateMachine", InspectorItem::StateMachine(_))
                            | ("behaviorTree", InspectorItem::BehaviorTree(_))
                    )
                });
            }
            items
        };
        let position = request.position();
        let mut items = inspect(position);
        let fallback_applied = position.is_some()
            && items.is_empty()
            && request.params.get("fallbackToAll").and_then(Value::as_bool) == Some(true);
        if fallback_applied {
            items = inspect(None);
        }
        response(
            id,
            json!({
                "analysisRevision": analysis.analysis.revision(),
                "documentVersion": self.document_versions.get(request.uri).copied(),
                "fallbackApplied": fallback_applied,
                "items": lsp_inspector_items_from_core(items, request.source),
            }),
        )
    }

    fn inspector_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!({
                "analysisRevision": Value::Null,
                "documentVersion": Value::Null,
                "items": []
            });
        };
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let kind = request.params.get("kind").and_then(Value::as_str);
        let inspect = |position| {
            let mut items = snapshot.inspect(&request.path, position);
            if let Some(kind) = kind {
                items.retain(|item| {
                    matches!(
                        (kind, item),
                        ("spriteSheet", InspectorItem::SpriteSheet(_))
                            | ("stateMachine", InspectorItem::StateMachine(_))
                            | ("behaviorTree", InspectorItem::BehaviorTree(_))
                    )
                });
            }
            items
        };
        let position = request.position();
        let mut items = inspect(position);
        let fallback_applied = position.is_some()
            && items.is_empty()
            && request.params.get("fallbackToAll").and_then(Value::as_bool) == Some(true);
        if fallback_applied {
            items = inspect(None);
        }

        json!({
            "analysisRevision": snapshot.revision(),
            "documentVersion": self.document_versions.get(request.uri).copied(),
            "fallbackApplied": fallback_applied,
            "items": lsp_inspector_items_from_core(items, request.source)
        })
    }

    #[cfg(feature = "luau-migration-spike")]
    fn adopted_type_explanation_response(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::{LuauEditorOperation, LuauQuery, LuauQueryDetails};
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(document) = self.document_request(message) else {
            return error_response(id, -32602, "Missing authored document".into());
        };
        let Some(position) = document.position() else {
            return error_response(id, -32602, "Invalid explanation position".into());
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native cancellation".into());
        };
        let result = match self.analysis.luau_analysis(
            &document.path,
            &[LuauQuery {
                id: "explain-type".into(),
                position,
                complete: false,
                operation: Some(LuauEditorOperation::ExplainType),
                options: None,
            }],
            cancellation,
        ) {
            Ok(result) => result,
            Err(error) => return adopted_error(id, error),
        };
        let explanation = (|| {
            let Some(LuauQueryDetails::ExplainType { fact: Some(fact) }) =
                result.analysis.queries.first()?.details.as_ref()
            else {
                return None;
            };
            let span = fact.selection.span.to_source_span(document.source)?;
            let range = lsp_range_for_source(document.source, span);
            let start = exact_byte_offset_from_lsp_position(document.source, range.get("start")?)?;
            let end = exact_byte_offset_from_lsp_position(document.source, range.get("end")?)?;
            let expression = document.source.get(start..end)?;
            let mut steps = vec![json!({
                "kind": if fact.is_any {"dynamic"} else {"inference"},
                "title": "Checked expression type", "detail": "Type at this authored expression in the upstream Luau snapshot.",
                "type": fact.ty, "uri": document.uri, "range": range,
            })];
            if let Some(origin) = &fact.explicit_any_receiver {
                if let Some(span) = origin.span.to_source_span(document.source) {
                    steps.push(json!({"kind":"dynamic", "title":"Explicit `any` annotation",
                        "detail":"The receiver is `any` because its binding has this annotation.",
                        "type":"any", "uri":document.uri, "range":lsp_range_for_source(document.source, span)}));
                }
            }
            if let Some(ty) = &fact.expected_type {
                steps.push(json!({"kind":"inference","title":"Expected type","detail":"Contextual expected type recorded by Luau.",
                    "type":ty,"uri":document.uri,"range":range}));
            }
            if let Some(ty) = &fact.binding_type {
                steps.push(json!({"kind":"inference","title":"Binding type","detail":"Type of the resolved binding in Luau scope.",
                    "type":ty,"uri":document.uri,"range":range}));
            }
            for location in &fact.locations {
                if let Some(source) = self.analysis.luau_source_text(&location.module) {
                    if let Some(span) = location.span.to_source_span(source) {
                        steps.push(json!({"kind":"module","title":"Resolved declaration","detail":"Authored declaration found by Luau navigation.",
                            "type":fact.binding_type,"uri":uri_from_path(&location.module),"range":lsp_range_for_source(source, span)}));
                    }
                }
            }
            Some(
                json!({"expression":expression, "type":fact.ty, "isAny":fact.is_any, "range":range, "steps":steps}),
            )
        })();
        response(
            id,
            json!({"analysisRevision":result.analysis.revision(),
            "documentVersion":self.document_versions.get(document.uri).copied(),"explanation":explanation}),
        )
    }

    fn type_explanation_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!({
                "analysisRevision": Value::Null,
                "documentVersion": Value::Null,
                "explanation": Value::Null
            });
        };
        let Some(position) = request.position() else {
            return json!({
                "analysisRevision": Value::Null,
                "documentVersion": self.document_versions.get(request.uri).copied(),
                "explanation": Value::Null
            });
        };
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);

        json!({
            "analysisRevision": snapshot.revision(),
            "documentVersion": self.document_versions.get(request.uri).copied(),
            "explanation": snapshot
                .explain_type(&request.path, position)
                .map(|explanation| lsp_type_explanation_from_core(explanation, request.source, &snapshot))
        })
    }

    fn inline_completion_context_response(
        &self,
        message: &Value,
        #[cfg_attr(not(feature = "luau-migration-spike"), allow(unused_variables))]
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let Some(request) = self.document_request(message) else {
            return Value::Null;
        };
        let Some(position) = request.params.get("position").and_then(|lsp_position| {
            self.analysis
                .document_text(request.uri)
                .and_then(|source| model_completion_position(source, lsp_position))
        }) else {
            return Value::Null;
        };
        let current_version = self.document_versions.get(request.uri).copied();
        if requested_document_version(request.params)
            .is_some_and(|version| current_version.is_some_and(|current| current != version))
        {
            return Value::Null;
        }

        let budget = request
            .params
            .get("contextBytes")
            .and_then(Value::as_u64)
            .map(|value| value as usize)
            .unwrap_or(DEFAULT_MODEL_CONTEXT_BYTES)
            .min(MAX_MODEL_CONTEXT_BYTES);
        let legacy = || {
            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
                .model_completion_context(&request.path, position, budget)
        };
        #[cfg(feature = "luau-migration-spike")]
        let context = if self.analysis.is_luau_path(&request.path) {
            match self.analysis.adopted_model_context(
                &request.path,
                position,
                budget,
                tokens.luau.as_ref(),
            ) {
                Ok(context) => context,
                Err(_) => return Value::Null,
            }
        } else {
            legacy()
        };
        #[cfg(not(feature = "luau-migration-spike"))]
        let context = legacy();
        let Some(context) = context else {
            return Value::Null;
        };

        json!({
            "contextId": context.context_id,
            "analysisRevision": context.analysis_revision,
            "contextBytes": context.context_bytes,
            "documentVersion": current_version,
            "sourceFingerprint": context.source_fingerprint,
            "position": lsp_position_for_source(request.source, context.position),
            "prompt": context.prompt,
            "suffix": context.suffix,
            "completionScope": context.completion_scope.as_str(),
            "maxCompletionBytes": context.max_completion_bytes,
            "maxCompletionLines": context.max_completion_lines,
            "range": inline_request_range(request.params)
        })
    }

    pub(super) fn prepare_local_inline_completion(
        &self,
        message: &Value,
    ) -> LocalInlineCompletionWork {
        self.prepare_inline_completion(message, InlineCompletionResponseKind::Custom)
    }

    pub(super) fn prepare_standard_inline_completion(
        &self,
        message: &Value,
    ) -> LocalInlineCompletionWork {
        self.prepare_inline_completion(message, InlineCompletionResponseKind::Standard)
    }

    fn prepare_inline_completion(
        &self,
        message: &Value,
        response_kind: InlineCompletionResponseKind,
    ) -> LocalInlineCompletionWork {
        let Some(request) = self.document_request(message) else {
            return LocalInlineCompletionWork::empty(None, response_kind);
        };
        let current_version = self.document_versions.get(request.uri).copied();
        let version_is_current = match response_kind {
            InlineCompletionResponseKind::Custom => {
                requested_document_version(request.params) == current_version
            }
            InlineCompletionResponseKind::Standard => true,
        };
        if !self.settings.inline_completion_enabled() || !version_is_current {
            return LocalInlineCompletionWork::empty(current_version, response_kind);
        }
        let include_project = self.settings.inline_project_enabled();
        let include_statistical = self.settings.inline_statistical_enabled();
        let Some(prepared) = self.analysis.prepare_local_inline_completion(
            &request.path,
            include_project,
            include_statistical,
        ) else {
            return LocalInlineCompletionWork::empty(current_version, response_kind);
        };
        let Some(position) = request
            .params
            .get("position")
            .and_then(|position| model_completion_position(prepared.source(), position))
        else {
            return LocalInlineCompletionWork::empty(current_version, response_kind);
        };
        let options = InlineCompletionOptions {
            semantic: self.settings.inline_semantic_enabled(),
            current_file: self.settings.inline_current_file_enabled(),
            project: include_project,
            statistical: include_statistical,
        };

        LocalInlineCompletionWork {
            prepared: Some(prepared),
            position: Some(position),
            lsp_position: request.params.get("position").cloned(),
            options,
            selected_completion: match response_kind {
                InlineCompletionResponseKind::Custom => {
                    request.params.get("selectedCompletion").cloned()
                }
                InlineCompletionResponseKind::Standard => request
                    .params
                    .get("context")
                    .and_then(|context| context.get("selectedCompletionInfo"))
                    .cloned(),
            },
            document_version: current_version,
            response_kind,
        }
    }

    pub(super) fn local_inline_completion_is_enabled(&self) -> bool {
        self.settings.inline_completion_enabled()
    }

    fn local_inline_completion_response(&self, message: &Value, cancelled: &AtomicBool) -> Value {
        self.prepare_local_inline_completion(message)
            .execute(cancelled)
    }

    fn standard_inline_completion_response(
        &self,
        message: &Value,
        cancelled: &AtomicBool,
    ) -> Value {
        self.prepare_standard_inline_completion(message)
            .execute(cancelled)
    }

    fn validate_inline_completion_response(
        &self,
        message: &Value,
        #[cfg_attr(not(feature = "luau-migration-spike"), allow(unused_variables))]
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let Some(request) = self.document_request(message) else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Stale, None);
        };
        let Some(position) = request.params.get("position").and_then(|lsp_position| {
            self.analysis
                .document_text(request.uri)
                .and_then(|source| model_completion_position(source, lsp_position))
        }) else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Stale, None);
        };
        let current_version = self.document_versions.get(request.uri).copied();
        if requested_document_version(request.params) != current_version {
            return rejected_inline_completion(
                ModelCompletionRejectionReason::Stale,
                Some(lsp_range_for_source(
                    request.source,
                    SourceSpan {
                        start: position,
                        end: position,
                    },
                )),
            );
        }
        let Some(context_id) = request.params.get("contextId").and_then(Value::as_str) else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Stale, None);
        };
        let Some(analysis_revision) = request
            .params
            .get("analysisRevision")
            .and_then(Value::as_u64)
        else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Stale, None);
        };
        let Some(context_bytes) = request.params.get("contextBytes").and_then(Value::as_u64) else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Stale, None);
        };
        let Some(source_fingerprint) = request
            .params
            .get("sourceFingerprint")
            .and_then(Value::as_str)
        else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Stale, None);
        };
        let Some(candidate) = request.params.get("candidate").and_then(Value::as_str) else {
            return rejected_inline_completion(ModelCompletionRejectionReason::Empty, None);
        };

        let validation_request = ModelCompletionValidationRequest {
            context_id,
            analysis_revision,
            context_bytes: (context_bytes as usize).min(MAX_MODEL_CONTEXT_BYTES),
            source_fingerprint,
            position,
            candidate,
        };
        #[cfg(feature = "luau-migration-spike")]
        let validation = if self.analysis.is_luau_path(&request.path) {
            match self.analysis.adopted_validate_model(
                &request.path,
                validation_request,
                tokens.luau.as_ref(),
            ) {
                Ok(validation) => validation,
                Err(_) => {
                    return rejected_inline_completion(
                        ModelCompletionRejectionReason::NewError,
                        None,
                    )
                }
            }
        } else {
            self.analysis
                .validate_model_completion(&request.path, validation_request)
        };
        #[cfg(not(feature = "luau-migration-spike"))]
        let validation = self
            .analysis
            .validate_model_completion(&request.path, validation_request);
        json!({
            "status": validation.status.as_str(),
            "reason": validation.reason.map(|reason| reason.as_str()),
            "insertText": validation.normalized_insertion,
            "range": inline_request_range(request.params),
            "documentVersion": current_version
        })
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn prepare_call_hierarchy_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let Some(position) = request.position() else {
            return json!([]);
        };
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let items = snapshot.prepare_call_hierarchy(&request.path, position);

        Value::Array(
            items
                .into_iter()
                .map(|item| lsp_call_hierarchy_item(item, &snapshot))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn call_hierarchy_incoming_response(&self, message: &Value) -> Value {
        let Some(item) = message.get("params").and_then(|params| params.get("item")) else {
            return json!([]);
        };
        let Some(identity) = call_hierarchy_identity_from_lsp(item) else {
            return json!([]);
        };
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let calls = snapshot.incoming_calls(&identity);

        Value::Array(
            calls
                .into_iter()
                .map(|item| lsp_call_hierarchy_incoming_call(item, &snapshot))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn call_hierarchy_outgoing_response(&self, message: &Value) -> Value {
        let Some(item) = message.get("params").and_then(|params| params.get("item")) else {
            return json!([]);
        };
        let Some(identity) = call_hierarchy_identity_from_lsp(item) else {
            return json!([]);
        };
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let calls = snapshot.outgoing_calls(&identity);

        Value::Array(
            calls
                .into_iter()
                .map(|call| {
                    lsp_call_hierarchy_outgoing_call(
                        call,
                        &snapshot,
                        snapshot.source(&identity.path).unwrap_or(""),
                    )
                })
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn document_link_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let links = self.analysis.document_links(&request.path);

        Value::Array(
            links
                .into_iter()
                .map(|item| lsp_document_link_from_core(item, request.source))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn document_highlight_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let Some(position) = request.position() else {
            return json!([]);
        };
        let highlights = self.analysis.document_highlights(&request.path, position);

        Value::Array(
            highlights
                .into_iter()
                .map(|item| lsp_document_highlight_from_core(item, request.source))
                .collect(),
        )
    }

    fn document_symbol_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let symbols = self.analysis.document_symbols(&request.path);

        Value::Array(
            symbols
                .into_iter()
                .map(|item| lsp_document_symbol_from_core(item, request.source))
                .collect(),
        )
    }

    fn selection_range_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let positions = request
            .params
            .get("positions")
            .and_then(Value::as_array)
            .map(|positions| {
                positions
                    .iter()
                    .filter_map(|position| source_position_for_source(request.source, position))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.selection_ranges_for_document(&request, &positions)
    }

    fn selection_ranges_for_document(
        &self,
        document: &DocumentRequest<'_>,
        positions: &[SourcePosition],
    ) -> Value {
        let ranges = self.analysis.selection_ranges(&document.path, positions);

        Value::Array(
            ranges
                .into_iter()
                .flatten()
                .map(|item| lsp_selection_range_from_core(item, document.source))
                .collect(),
        )
    }

    fn folding_range_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let ranges = self.analysis.folding_ranges(&request.path);

        Value::Array(
            ranges
                .into_iter()
                .map(|item| lsp_folding_range_from_core(item, request.source))
                .collect(),
        )
    }

    fn code_action_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let range = request
            .params
            .get("range")
            .and_then(|range| source_range_for_source(request.source, range));
        let diagnostics = request
            .params
            .pointer("/context/diagnostics")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let requested_kinds = code_action_kinds_from_request(message);
        match (is_config_uri(request.uri), range) {
            (true, Some(_)) => {
                super::config::code_action_response(request.uri, diagnostics, &requested_kinds)
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            (false, Some(range)) => {
                self.legacy_code_actions(&request, range, diagnostics, &requested_kinds)
            }
            _ => json!([]),
        }
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn legacy_code_actions(
        &self,
        request: &DocumentRequest<'_>,
        range: SourceRange,
        diagnostics: &[Value],
        requested_kinds: &[AssistKind],
    ) -> Value {
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let diagnostics = if requested_kinds.contains(&AssistKind::SourceFixAll) {
            snapshot.diagnostics_for_uri(request.uri)
        } else {
            diagnostics
                .iter()
                .filter_map(|diagnostic| {
                    core_diagnostic_from_lsp_with_snapshot(
                        &request.path,
                        diagnostic,
                        request.source,
                        Some(&snapshot),
                    )
                })
                .collect()
        };
        let actions = snapshot.code_actions(
            &request.path,
            tua_core::CodeActionRange {
                start: range.start,
                end: range.end,
            },
            &diagnostics,
            requested_kinds,
        );

        Value::Array(
            actions
                .into_iter()
                .map(|item| lsp_code_action_from_core(item, &snapshot))
                .collect(),
        )
    }

    fn formatting_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let source = self.analysis.document_text(request.uri)?;
        let options = self.format_options_for_path(&request.path);
        let formatted = if self.analysis.uses_luau_formatter(request.uri) {
            #[cfg(feature = "luau-migration-spike")]
            {
                tua_core::formatter::format_luau_source(&request.path, source, &options)
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            {
                return None;
            }
        } else {
            tua_core::format_source(
                &request.path,
                source,
                &options,
                self.analysis.format_language_for_path(&request.path),
            )
        }
        .ok()?;

        if formatted == source {
            Some(json!([]))
        } else {
            Some(json!([lsp_full_document_text_edit(source, formatted)]))
        }
    }

    fn range_formatting_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        if request
            .path
            .extension()
            .is_some_and(|extension| extension == "tdialogue")
        {
            return Some(json!([]));
        }
        let range = request
            .params
            .get("range")
            .and_then(|range| source_range_for_source(request.source, range))?;
        let source = self.analysis.document_text(request.uri)?;
        let options = self.format_options_for_path(&request.path);
        let edits = if self.analysis.uses_luau_formatter(request.uri) {
            #[cfg(feature = "luau-migration-spike")]
            {
                tua_core::formatter::format_luau_source_range(
                    &request.path,
                    source,
                    &options,
                    SourceSpan {
                        start: range.start,
                        end: range.end,
                    },
                )
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            {
                return None;
            }
        } else {
            tua_core::format_source_range(
                &request.path,
                source,
                &options,
                SourceSpan {
                    start: range.start,
                    end: range.end,
                },
                self.analysis.format_language_for_path(&request.path),
            )
        }
        .ok()?;

        Some(Value::Array(
            edits
                .into_iter()
                .map(|edit| lsp_text_edit(edit, source))
                .collect(),
        ))
    }

    fn on_type_formatting_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        if request
            .path
            .extension()
            .is_some_and(|extension| extension == "tdialogue")
        {
            return Some(json!([]));
        }
        let position = request.position()?;
        let trigger = request.params.get("ch").and_then(Value::as_str)?;
        let source = self.analysis.document_text(request.uri)?;
        let options = self.format_options_for_path(&request.path);
        let edits = if self.analysis.uses_luau_formatter(request.uri) {
            #[cfg(feature = "luau-migration-spike")]
            {
                tua_core::formatter::format_luau_source_on_type(
                    &request.path,
                    source,
                    &options,
                    position,
                    trigger,
                )
            }
            #[cfg(not(feature = "luau-migration-spike"))]
            {
                return None;
            }
        } else {
            tua_core::format_source_on_type(
                &request.path,
                source,
                &options,
                position,
                trigger,
                self.analysis.format_language_for_path(&request.path),
            )
        }
        .ok()?;

        Some(Value::Array(
            edits
                .into_iter()
                .map(|edit| lsp_text_edit(edit, source))
                .collect(),
        ))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn references_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let Some(position) = request.position() else {
            return json!([]);
        };
        let include_declaration = request
            .params
            .get("context")
            .and_then(|context| context.get("includeDeclaration"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.references.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let references = {
            let _profile = tua_core::profile::span("lsp.references.query");

            snapshot.references(&request.path, position, include_declaration)
        };

        Value::Array(
            references
                .into_iter()
                .map(|item| lsp_reference_location(item, &snapshot))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn code_lens_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.code_lens.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let lenses = {
            let _profile = tua_core::profile::span("lsp.code_lens.query");

            snapshot.code_lenses(&request.path)
        };

        Value::Array(
            lenses
                .into_iter()
                .map(|item| lsp_code_lens_from_core(item, request.source))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn code_lens_resolve_response(&self, message: Value, cancelled: &AtomicBool) -> Option<Value> {
        if cancelled.load(Ordering::Acquire) {
            return None;
        }
        let Some(lens) = message.get("params").cloned() else {
            return Some(Value::Null);
        };
        let Some(data) = code_lens_resolve_data(&lens) else {
            return Some(lens);
        };
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.code_lens.resolve.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let references = {
            let _profile = tua_core::profile::span("lsp.code_lens.resolve.references");

            snapshot.references_cancellable(
                &data.target.path,
                data.target.position,
                false,
                cancelled,
            )?
        };

        if cancelled.load(Ordering::Acquire) {
            return None;
        }
        let resolved = lsp_resolved_reference_code_lens(lens, &data.target, references, &snapshot);
        (!cancelled.load(Ordering::Acquire)).then_some(resolved)
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn prepare_rename_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let position = request.position()?;
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.prepare_rename.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let target = {
            let _profile = tua_core::profile::span("lsp.prepare_rename.query");

            snapshot.prepare_rename(&request.path, position)?
        };

        Some(lsp_prepare_rename_from_core(target, request.source))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn rename_response(&self, message: &Value) -> Option<Value> {
        let request = self.document_request(message)?;
        let position = request.position()?;
        let new_name = request.params.get("newName")?.as_str()?;
        let snapshot = {
            let _profile = tua_core::profile::span("lsp.rename.snapshot");

            self.analysis
                .snapshot(&self.workspace_folders, &self.settings)
        };
        let edit = {
            let _profile = tua_core::profile::span("lsp.rename.query");

            snapshot.rename(&request.path, position, new_name)?
        };

        Some(lsp_workspace_edit(edit, &snapshot))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn inlay_hint_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!([]);
        };
        let range = request
            .params
            .get("range")
            .and_then(|range| source_range_for_source(request.source, range));
        let core_range = range.map(|range| SourceSpan {
            start: range.start,
            end: range.end,
        });
        let cached_snapshot = self
            .analysis
            .cached_snapshot(&self.workspace_folders, &self.settings);
        let hints = if let Some(snapshot) = cached_snapshot {
            let _profile = tua_core::profile::span("lsp.inlay_hints.cached_snapshot");

            core_range
                .map(|range| snapshot.inlay_hints_in_range(&request.path, range))
                .unwrap_or_else(|| snapshot.inlay_hints(&request.path))
        } else if self
            .recent_document_changes
            .get(request.uri)
            .is_some_and(|changed_at| {
                changed_at.elapsed() < ACTIVE_EDIT_BACKGROUND_REQUEST_COOLDOWN
            })
        {
            let _profile = tua_core::profile::span("lsp.inlay_hints.current_file");

            self.analysis
                .fast_inlay_hints_for_uri(request.uri, core_range)
                .unwrap_or_default()
        } else {
            let _profile = tua_core::profile::span("lsp.inlay_hints.snapshot");
            let snapshot = self
                .analysis
                .snapshot(&self.workspace_folders, &self.settings);

            core_range
                .map(|range| snapshot.inlay_hints_in_range(&request.path, range))
                .unwrap_or_else(|| snapshot.inlay_hints(&request.path))
        };

        Value::Array(
            hints
                .into_iter()
                .filter(|hint| {
                    range
                        .map(|range| range.contains(hint.position))
                        .unwrap_or(true)
                })
                .map(|item| lsp_inlay_hint_from_core(item, request.source))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn semantic_tokens_full_response(&mut self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!({ "data": [] });
        };
        let uri = request.uri.to_owned();
        let path = request.path.clone();

        if !self.analysis.contains_document(&uri) {
            return json!({ "data": [] });
        }

        let data = self.semantic_token_data(&path, None);
        let result_id = self.store_semantic_token_result(&uri, &data);

        lsp_semantic_tokens(data, Some(&result_id))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn semantic_tokens_delta_response(&mut self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!({ "data": [] });
        };
        let uri = request.uri.to_owned();
        let path = request.path.clone();

        if !self.analysis.contains_document(&uri) {
            return json!({ "data": [] });
        }

        let previous_result_id = request
            .params
            .get("previousResultId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let previous_data = previous_result_id.as_ref().and_then(|result_id| {
            self.semantic_tokens
                .lock()
                .expect("semantic tokens lock poisoned")
                .results
                .get(result_id)
                .filter(|entry| entry.uri == uri)
                .map(|entry| entry.data.clone())
        });
        let data = self.semantic_token_data(&path, None);
        let result_id = self.store_semantic_token_result(&uri, &data);

        match previous_data {
            Some(previous_data) => lsp_semantic_token_delta(&previous_data, data, &result_id),
            None => lsp_semantic_tokens(data, Some(&result_id)),
        }
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn semantic_tokens_range_response(&self, message: &Value) -> Value {
        let Some(request) = self.document_request(message) else {
            return json!({ "data": [] });
        };

        let range = request
            .params
            .get("range")
            .and_then(|range| source_range_for_source(request.source, range));
        lsp_semantic_tokens_from_core(
            self.semantic_tokens_for_range(&request.path, range),
            request.source,
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn semantic_token_data(&self, path: &Path, range: Option<SourceRange>) -> Vec<usize> {
        lsp_semantic_token_data_from_core(
            self.semantic_tokens_for_range(path, range),
            self.analysis
                .document_text(&uri_from_path(path))
                .unwrap_or(""),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn semantic_tokens_for_range(
        &self,
        path: &Path,
        range: Option<SourceRange>,
    ) -> Vec<tua_core::SemanticToken> {
        let mut tokens = self.analysis.semantic_tokens(path);

        if let Some(range) = range {
            tokens.retain(|token| source_span_intersects_range(token.span, range));
        }

        tokens
    }

    pub(super) fn store_semantic_token_result(&self, uri: &str, data: &[usize]) -> String {
        let mut semantic_tokens = self
            .semantic_tokens
            .lock()
            .expect("semantic tokens lock poisoned");
        semantic_tokens.next_result_id = semantic_tokens.next_result_id.saturating_add(1);
        let sequence = semantic_tokens.next_result_id;
        let document_version = self.document_versions.get(uri).copied();
        let analysis_revision = self.analysis.revision();
        let version = document_version
            .map(|version| version.to_string())
            .unwrap_or_else(|| "none".to_owned());
        let result_id = format!("{analysis_revision}:{version}:{sequence}");

        semantic_tokens.results.insert(
            result_id.clone(),
            super::SemanticTokensCacheEntry {
                uri: uri.to_owned(),
                data: data.to_vec(),
                document_version,
                analysis_revision,
                sequence,
            },
        );
        Self::prune_semantic_token_results(&mut semantic_tokens, uri);

        result_id
    }

    fn prune_semantic_token_results(semantic_tokens: &mut super::SemanticTokensState, uri: &str) {
        const MAX_SEMANTIC_TOKEN_RESULTS_PER_DOCUMENT: usize = 8;

        let mut result_ids = semantic_tokens
            .results
            .iter()
            .filter(|(_, entry)| entry.uri == uri)
            .map(|(result_id, entry)| (entry.sequence, result_id.clone()))
            .collect::<Vec<_>>();

        result_ids.sort();

        let remove_count = result_ids
            .len()
            .saturating_sub(MAX_SEMANTIC_TOKEN_RESULTS_PER_DOCUMENT);

        for (_, result_id) in result_ids.into_iter().take(remove_count) {
            semantic_tokens.results.remove(&result_id);
        }
    }

    fn clear_semantic_token_results(&self, uri: &str) {
        self.semantic_tokens
            .lock()
            .expect("semantic tokens lock poisoned")
            .results
            .retain(|_, entry| entry.uri != uri);
    }

    #[cfg(feature = "luau-migration-spike")]
    fn retained_workspace_symbol_response(
        &self,
        message: &Value,
        tokens: &super::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let query = message
            .pointer("/params/query")
            .and_then(Value::as_str)
            .unwrap_or("");
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Missing native workspace-symbol cancellation".into(),
            );
        };
        let symbols = match self.analysis.luau_workspace_symbols(query, cancellation) {
            Ok(symbols) => symbols,
            Err(error) => return adopted_error(id, error),
        };
        let mut items = Vec::new();
        for symbol in symbols {
            let Some(source) = self.analysis.luau_source_text(&symbol.path) else {
                return error_response(
                    id,
                    -32603,
                    "Missing authored workspace-symbol source".into(),
                );
            };
            items.push(super::protocol::lsp_workspace_symbol_for_source(
                symbol, source,
            ));
        }
        response(id, json!(items))
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn workspace_symbol_response(&self, message: &Value) -> Value {
        let Some(params) = message.get("params") else {
            return json!([]);
        };
        let query = params.get("query").and_then(Value::as_str).unwrap_or("");
        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let symbols = snapshot.workspace_symbols(query);

        Value::Array(
            symbols
                .into_iter()
                .map(|item| lsp_workspace_symbol_from_core(item, &snapshot))
                .collect(),
        )
    }

    #[cfg(not(feature = "luau-migration-spike"))]
    fn will_rename_files_response(&self, message: &Value) -> Value {
        let file_renames = file_renames_from_request(message);

        if file_renames.is_empty() {
            return Value::Null;
        }

        let snapshot = self
            .analysis
            .snapshot(&self.workspace_folders, &self.settings);
        let mut edits = Vec::new();

        for rename in file_renames {
            edits.extend(snapshot.file_rename_edits(&rename.old_path, &rename.new_path));
        }

        if edits.is_empty() {
            return Value::Null;
        }

        lsp_workspace_edit(RenameEdit { edits }, &snapshot)
    }

    fn document_request<'a>(&'a self, message: &'a Value) -> Option<DocumentRequest<'a>> {
        let params = message.get("params")?;
        let uri = document_uri(params)?;
        let source = self.analysis.document_text(uri)?;

        Some(DocumentRequest {
            params,
            source,
            uri,
            path: path_from_uri(uri),
        })
    }

    fn format_options_for_path(&self, path: &Path) -> tua_core::FormatOptions {
        self.analysis.format_options_for_path(path, &self.settings)
    }
}

#[cfg(feature = "luau-migration-spike")]
fn adopted_symbol_kind(kind: tua_core::analysis::luau_spike::LuauDocumentSymbolKind) -> u8 {
    use tua_core::analysis::luau_spike::LuauDocumentSymbolKind::*;
    match kind {
        Variable | Parameter => 13,
        Function => 12,
        Method => 6,
        TypeAlias => 11,
        Field => 8,
        ExportTable => 19,
    }
}

#[cfg(feature = "luau-migration-spike")]
fn adopted_document_symbol(
    symbol: &tua_core::analysis::luau_spike::LuauDocumentSymbol,
    source: &str,
) -> Option<Value> {
    let mut value = json!({
        "name":symbol.name,
        "kind":adopted_symbol_kind(symbol.kind),
        "range":lsp_range_for_source(source, symbol.range.to_source_span(source)?),
        "selectionRange":lsp_range_for_source(source, symbol.selection_range.to_source_span(source)?),
        "children":symbol.children.iter().map(|child| adopted_document_symbol(child, source))
            .collect::<Option<Vec<_>>>()?,
    });
    if let Some(detail) = &symbol.detail {
        value["detail"] = json!(detail);
    }
    Some(value)
}

#[cfg(feature = "luau-migration-spike")]
fn adopted_error(id: Value, error: tua_core::analysis::luau_spike::LuauError) -> Value {
    use tua_core::analysis::luau_spike::LuauError;
    let code = match error {
        LuauError::Cancelled => -32800,
        LuauError::Stale { .. } | LuauError::Conflict { .. } => -32801,
        LuauError::InvalidInput(_)
        | LuauError::DomainRejected(_)
        | LuauError::LuaRuntime { .. } => -32602,
        LuauError::Transport(_) => -32603,
    };
    error_response(id, code, error.to_string())
}

pub(super) fn request_document_uri<'a>(params: &'a Value, method: &str) -> Option<&'a str> {
    document_uri(params).or_else(|| match method {
        "callHierarchy/incomingCalls" | "callHierarchy/outgoingCalls" => {
            params.pointer("/item/uri").and_then(Value::as_str)
        }
        "codeLens/resolve" if params.pointer("/data/nativeLens").is_some() => {
            params.pointer("/data/uri").and_then(Value::as_str)
        }
        "completionItem/resolve" if params.pointer("/data/tuaNativeCompletion").is_some() => {
            params.pointer("/data/uri").and_then(Value::as_str)
        }
        _ => None,
    })
}

fn document_uri(params: &Value) -> Option<&str> {
    params
        .get("textDocument")
        .and_then(|document| document.get("uri"))
        .and_then(Value::as_str)
}

fn requested_document_version(params: &Value) -> Option<i64> {
    params.get("documentVersion").and_then(Value::as_i64)
}

fn selected_completion_range_ends_at_cursor(start: &Value, end: &Value, cursor: &Value) -> bool {
    let Some(start_line) = start.get("line").and_then(Value::as_u64) else {
        return false;
    };
    let Some(start_character) = start.get("character").and_then(Value::as_u64) else {
        return false;
    };
    let Some(end_line) = end.get("line").and_then(Value::as_u64) else {
        return false;
    };
    let Some(end_character) = end.get("character").and_then(Value::as_u64) else {
        return false;
    };
    let Some(cursor_line) = cursor.get("line").and_then(Value::as_u64) else {
        return false;
    };
    let Some(cursor_character) = cursor.get("character").and_then(Value::as_u64) else {
        return false;
    };

    start_line == cursor_line
        && end_line == cursor_line
        && start_character <= cursor_character
        && end_character == cursor_character
}

fn empty_local_inline_completion(document_version: Option<i64>) -> Value {
    json!({
        "documentVersion": document_version,
        "items": []
    })
}

fn standard_inline_completion_item(mut item: Value) -> Value {
    let is_snippet = item
        .get("isSnippet")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let insert_text = item
        .get_mut("insertText")
        .map(Value::take)
        .unwrap_or(Value::String(String::new()));
    let range = item
        .get_mut("range")
        .map(Value::take)
        .unwrap_or(Value::Null);

    json!({
        "insertText": if is_snippet {
            json!({ "kind": "snippet", "value": insert_text })
        } else {
            insert_text
        },
        "range": range
    })
}

fn model_completion_position(source: &str, lsp_position: &Value) -> Option<SourcePosition> {
    let line = lsp_position.get("line")?.as_u64()? as usize;
    let offset = byte_offset_from_lsp_position(source, lsp_position)?;
    let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
    Some(SourcePosition {
        line: line + 1,
        column: source[line_start..offset].chars().count() + 1,
    })
}

fn inline_request_range(params: &Value) -> Value {
    let position = params.get("position").cloned().unwrap_or(Value::Null);
    json!({"start": position, "end": position})
}

fn rejected_inline_completion(
    reason: ModelCompletionRejectionReason,
    range: Option<Value>,
) -> Value {
    json!({
        "status": "rejected",
        "reason": reason.as_str(),
        "insertText": Value::Null,
        "range": range,
        "documentVersion": Value::Null
    })
}

#[cfg(not(feature = "luau-migration-spike"))]
fn completion_request_is_invoked(message: &Value) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("context"))
        .and_then(|context| context.get("triggerKind"))
        .and_then(Value::as_u64)
        == Some(1)
}

fn lsp_completion_array(
    uri: &str,
    position: SourcePosition,
    source: &str,
    completions: Vec<tua_core::Completion>,
    client_completion_label_details: bool,
    client_completion_snippets: bool,
) -> Value {
    let replacement_span = uri
        .ends_with(".tdialogue")
        .then(|| {
            tua_core::dialogue_asset::flow::replacement_span(source, position)
                .or_else(|| {
                    tua_core::dialogue_asset::placeholders::replacement_span(source, position)
                })
                .or_else(|| tua_core::dialogue_asset::contracts::replacement_span(source, position))
                .or_else(|| tua_core::dialogue_asset::paths::replacement_span(source, position))
                .or_else(|| {
                    tua_core::dialogue_asset::expressions::replacement_span(source, position)
                })
                .or_else(|| tua_core::dialogue_asset::voice::replacement_span(source, position))
        })
        .flatten()
        .or_else(|| tua_core::completion::completion_replacement_span(source, position));
    Value::Array(
        completions
            .into_iter()
            .filter_map(|completion| completion_for_client(completion, client_completion_snippets))
            .enumerate()
            .map(|(index, completion)| {
                let mut item = lsp_completion_from_core(
                    uri,
                    position,
                    completion,
                    replacement_span,
                    client_completion_label_details,
                    source,
                );
                let label = item
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or_default();

                item["sortText"] = json!(format!("{index:04}_{label}"));
                item
            })
            .collect(),
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct WatchedFileChange {
    uri: String,
    kind: FileChangeKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FileChangeKind {
    Created,
    Changed,
    Deleted,
}

fn watched_file_changes(message: &Value) -> Vec<WatchedFileChange> {
    message
        .get("params")
        .and_then(|params| params.get("changes"))
        .and_then(Value::as_array)
        .map(|changes| {
            changes
                .iter()
                .filter_map(|change| {
                    Some(WatchedFileChange {
                        uri: change.get("uri")?.as_str()?.to_owned(),
                        kind: file_change_kind(change.get("type")?.as_u64()?)?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(feature = "luau-migration-spike")]
fn stock_lua_navigation_operation(
    request: RequestKind,
) -> Option<tua_core::analysis::luau_spike::LuauEditorOperation> {
    use tua_core::analysis::luau_spike::LuauEditorOperation;
    Some(match request {
        RequestKind::Definition => LuauEditorOperation::Definition,
        RequestKind::References => LuauEditorOperation::References,
        RequestKind::DocumentHighlight => LuauEditorOperation::DocumentHighlights,
        RequestKind::PrepareRename => LuauEditorOperation::PrepareRename,
        RequestKind::Rename => LuauEditorOperation::Rename,
        _ => return None,
    })
}

fn file_renames_from_request(message: &Value) -> Vec<FileRename> {
    message
        .get("params")
        .and_then(|params| params.get("files"))
        .and_then(Value::as_array)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| {
                    Some(FileRename {
                        old_path: path_from_uri(file.get("oldUri")?.as_str()?),
                        new_path: path_from_uri(file.get("newUri")?.as_str()?),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn code_action_kinds_from_request(message: &Value) -> Vec<AssistKind> {
    let Some(only) = message
        .get("params")
        .and_then(|params| params.get("context"))
        .and_then(|context| context.get("only"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    let mut kinds = BTreeSet::new();

    for kind in only.iter().filter_map(Value::as_str) {
        match kind {
            "refactor" | "refactor.rewrite" | "refactor.rewrite.dialogueText" => {
                kinds.insert(AssistKind::RefactorDialogueText);
            }
            "quickfix" => {
                kinds.insert(AssistKind::QuickFix);
            }
            "source" => {
                kinds.insert(AssistKind::SourceOrganizeImports);
                kinds.insert(AssistKind::SourceSortImports);
                kinds.insert(AssistKind::SourceRemoveUnusedImports);
                kinds.insert(AssistKind::SourceCreateLoveCallbacks);
                kinds.insert(AssistKind::SourceFixAll);
            }
            "source.organizeImports" => {
                kinds.insert(AssistKind::SourceOrganizeImports);
            }
            "source.sortImports" => {
                kinds.insert(AssistKind::SourceSortImports);
            }
            "source.removeUnusedImports" => {
                kinds.insert(AssistKind::SourceRemoveUnusedImports);
            }
            "source.tua.createMissingLoveCallbacks" => {
                kinds.insert(AssistKind::SourceCreateLoveCallbacks);
            }
            "source.fixAll" | "source.fixAll.tua" => {
                kinds.insert(AssistKind::SourceFixAll);
            }
            _ => {}
        }
    }

    kinds.into_iter().collect()
}

fn file_change_kind(value: u64) -> Option<FileChangeKind> {
    match value {
        1 => Some(FileChangeKind::Created),
        2 => Some(FileChangeKind::Changed),
        3 => Some(FileChangeKind::Deleted),
        _ => None,
    }
}

fn push_diagnostics_publication(
    publications: &mut Vec<Value>,
    published: &mut BTreeSet<String>,
    uri: &str,
    diagnostics: Vec<Value>,
) {
    if published.insert(uri.to_owned()) {
        publications.push(publish_diagnostics(uri, diagnostics));
    }
}

fn client_supports_watched_files_dynamic_registration(message: &Value) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("capabilities"))
        .and_then(|capabilities| capabilities.get("workspace"))
        .and_then(|workspace| workspace.get("didChangeWatchedFiles"))
        .and_then(|watched| watched.get("dynamicRegistration"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn client_supports_pull_diagnostics(message: &Value) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("capabilities"))
        .and_then(|capabilities| capabilities.get("textDocument"))
        .and_then(|text_document| text_document.get("diagnostic"))
        .is_some()
}

fn client_supports_completion_label_details(message: &Value) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("capabilities"))
        .and_then(|capabilities| capabilities.get("textDocument"))
        .and_then(|text_document| text_document.get("completion"))
        .and_then(|completion| completion.get("completionItem"))
        .and_then(|completion_item| completion_item.get("labelDetailsSupport"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn client_owns_combined_inline_completion_provider(message: &Value) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("initializationOptions"))
        .and_then(|options| options.get("combinedInlineCompletionProvider"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn client_supports_diagnostic_refresh(message: &Value) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("capabilities"))
        .and_then(|capabilities| capabilities.get("workspace"))
        .and_then(|workspace| workspace.get("diagnostics"))
        .and_then(|diagnostics| diagnostics.get("refreshSupport"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

#[cfg(not(feature = "luau-migration-spike"))]
fn client_supports_workspace_refresh(message: &Value, capability: &str) -> bool {
    message
        .get("params")
        .and_then(|params| params.get("capabilities"))
        .and_then(|capabilities| capabilities.get("workspace"))
        .and_then(|workspace| workspace.get(capability))
        .and_then(|capability| capability.get("refreshSupport"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn is_config_uri(uri: &str) -> bool {
    path_from_uri(uri)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == "tua.toml")
}

fn cache_hits(stats: &AnalysisCacheStats) -> usize {
    stats.parse_hits
        + stats.hir_hits
        + stats.scope_hits
        + stats.type_environment_hits
        + stats.diagnostics_hits
        + stats.module_export_hits
        + stats.require_edge_hits
        + stats.symbol_index_hits
        + stats.usage_index_hits
        + stats.completion_context_hits
}

fn cache_misses(stats: &AnalysisCacheStats) -> usize {
    stats.parse_misses
        + stats.hir_misses
        + stats.scope_misses
        + stats.type_environment_misses
        + stats.diagnostics_misses
        + stats.module_export_misses
        + stats.require_edge_misses
        + stats.symbol_index_misses
        + stats.usage_index_misses
        + stats.completion_context_misses
}

fn hit_miss(hits: usize, misses: usize) -> Value {
    json!({
        "hits": hits,
        "misses": misses,
        "hitRate": percentage(hits, hits + misses)
    })
}

fn percentage(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        return 0.0;
    }

    let percent = (numerator as f64 / denominator as f64) * 100.0;

    (percent * 10.0).round() / 10.0
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

fn inline_parse_distribution(stats: &AnalysisCacheStats) -> Value {
    json!({
        "zero": stats
            .inline_validation_attempts
            .saturating_sub(stats.inline_candidate_parses),
        "one": stats
            .inline_candidate_parses
            .saturating_sub(stats.inline_baseline_parses),
        "two": stats.inline_baseline_parses,
        "parsesPerAttempt": ratio(
            stats.inline_candidate_parses + stats.inline_baseline_parses,
            stats.inline_validation_attempts
        )
    })
}

fn inline_returned_parse_distribution(stats: &AnalysisCacheStats) -> Value {
    json!({
        "zero": stats.inline_returned_after_zero_parses,
        "one": stats.inline_returned_after_one_parse,
        "two": stats.inline_returned_after_two_parses,
        "atMostOneRate": ratio(
            stats.inline_returned_after_zero_parses + stats.inline_returned_after_one_parse,
            stats.inline_candidates_returned
        )
    })
}

fn latency_summary(samples: &VecDeque<RequestLatencySample>) -> Value {
    let mut latencies = samples
        .iter()
        .map(|sample| sample.elapsed_ms)
        .collect::<Vec<_>>();
    latencies.sort_unstable();

    let mut by_method = BTreeMap::<String, Vec<u64>>::new();
    for sample in samples {
        by_method
            .entry(sample.method.clone())
            .or_default()
            .push(sample.elapsed_ms);
    }

    let methods = by_method
        .into_iter()
        .map(|(method, mut method_latencies)| {
            method_latencies.sort_unstable();
            json!({
                "method": method,
                "count": method_latencies.len(),
                "p95Ms": percentile(&method_latencies, 95),
                "maxMs": method_latencies.last().copied().unwrap_or(0)
            })
        })
        .collect::<Vec<_>>();

    json!({
        "recentCount": latencies.len(),
        "p50Ms": percentile(&latencies, 50),
        "p95Ms": percentile(&latencies, 95),
        "p99Ms": percentile(&latencies, 99),
        "maxMs": latencies.last().copied().unwrap_or(0),
        "methods": methods
    })
}

fn percentile(sorted: &[u64], percentile: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }

    let rank = percentile.min(100) * sorted.len();
    let index = rank.div_ceil(100).saturating_sub(1);

    sorted[index.min(sorted.len() - 1)]
}

fn register_watched_files_request(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "client/registerCapability",
        "params": {
            "registrations": [
                {
                    "id": "tua-workspace-file-watchers",
                    "method": "workspace/didChangeWatchedFiles",
                    "registerOptions": {
                        "watchers": [
                            { "globPattern": "**/*.tua" },
                            { "globPattern": "**/*.luau" },
                            { "globPattern": "**/.luaurc" },
                            { "globPattern": "**/.tua-build-manifest.json" },
                            { "globPattern": "**/*.lua" },
                            { "globPattern": "**/*.tdialogue" },
                            { "globPattern": "**/tua.toml" },
                            { "globPattern": "**/*.bmp" },
                            { "globPattern": "**/*.exr" },
                            { "globPattern": "**/*.hdr" },
                            { "globPattern": "**/*.jpeg" },
                            { "globPattern": "**/*.jpg" },
                            { "globPattern": "**/*.pic" },
                            { "globPattern": "**/*.png" },
                            { "globPattern": "**/*.tga" },
                            { "globPattern": "**/*.flac" },
                            { "globPattern": "**/*.mp3" },
                            { "globPattern": "**/*.ogg" },
                            { "globPattern": "**/*.wav" },
                            { "globPattern": "**/*.otf" },
                            { "globPattern": "**/*.ttf" },
                            { "globPattern": "**/*.frag" },
                            { "globPattern": "**/*.fs" },
                            { "globPattern": "**/*.glsl" },
                            { "globPattern": "**/*.vert" },
                            { "globPattern": "**/*.vs" }
                        ]
                    }
                }
            ]
        }
    })
}

fn extend_optional(values: &mut Vec<Value>, value: Option<Value>) {
    if let Some(value) = value {
        values.push(value);
    }
}

fn trace_log_should_count(method: &str, request: bool) -> bool {
    if request {
        return super::method_is_background_refresh(method);
    }

    matches!(method, "$/cancelRequest")
}

fn edit_background_request_should_yield(method: &str) -> bool {
    super::method_is_background_refresh(method)
}

impl TraceLogCounts {
    fn clear(&mut self) {
        self.requests.clear();
        self.notifications.clear();
        self.total = 0;
    }

    fn is_empty(&self) -> bool {
        self.total == 0
    }

    fn increment(&mut self, request: bool, method: &str) {
        let counts = if request {
            &mut self.requests
        } else {
            &mut self.notifications
        };

        *counts.entry(method.to_owned()).or_insert(0) += 1;
        self.total += 1;
    }
}

fn trace_log_counts_summary(counts: &TraceLogCounts) -> String {
    let mut parts = vec![format!("total={}", counts.total)];

    if !counts.requests.is_empty() {
        parts.push(format!(
            "requests {}",
            trace_log_count_entries(&counts.requests)
        ));
    }
    if !counts.notifications.is_empty() {
        parts.push(format!(
            "notifications {}",
            trace_log_count_entries(&counts.notifications)
        ));
    }

    format!("tua lsp trace summary: {}", parts.join("; "))
}

fn trace_log_count_entries(counts: &std::collections::BTreeMap<String, usize>) -> String {
    counts
        .iter()
        .map(|(method, count)| format!("{method}={count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn log_message_notification(message_type: u8, message: impl Into<String>) -> Value {
    let message = format!("[lsp {}] {}", lsp_log_timestamp(), message.into());

    json!({
        "jsonrpc": "2.0",
        "method": "window/logMessage",
        "params": {
            "type": message_type,
            "message": message
        }
    })
}

fn lsp_log_timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = duration.as_secs() as i64;
    let milliseconds = duration.subsec_millis();
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_unix_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = seconds_of_day % 3_600 / 60;
    let second = seconds_of_day % 60;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milliseconds:03}Z")
}

fn civil_from_unix_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);

    (year, month, day)
}

fn completion_response_item_count(response: &Value) -> usize {
    completion_response_items(response).map_or(0, Vec::len)
}

fn hover_response_summary(response: &Value) -> String {
    let Some(result) = response.get("result") else {
        return "result=<missing>".to_owned();
    };
    if result.is_null() {
        return "result=null".to_owned();
    }

    let contents = result
        .get("contents")
        .and_then(|contents| {
            contents
                .get("value")
                .and_then(Value::as_str)
                .or_else(|| contents.as_str())
        })
        .map(debug_text_preview)
        .unwrap_or_else(|| "<unknown>".to_owned());

    format!("result=hover contents={contents}")
}

fn completion_response_label_sample(response: &Value) -> String {
    const MAX_LABELS: usize = 32;

    let labels = completion_response_items(response)
        .into_iter()
        .flat_map(|items| items.iter())
        .filter_map(completion_item_debug_label)
        .collect::<Vec<_>>();
    let visible = labels
        .iter()
        .take(MAX_LABELS)
        .map(|label| debug_text_preview(label.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    let remaining = labels.len().saturating_sub(MAX_LABELS);

    if remaining == 0 {
        format!("labels=[{visible}]")
    } else {
        format!("labels=[{visible}] labelsMore={remaining}")
    }
}

fn completion_response_items(response: &Value) -> Option<&Vec<Value>> {
    let result = response.get("result")?;

    result
        .as_array()
        .or_else(|| result.get("items").and_then(Value::as_array))
}

fn completion_item_debug_label(item: &Value) -> Option<String> {
    let label = item.get("label").and_then(Value::as_str)?;
    let filter_text = item.get("filterText").and_then(Value::as_str);

    Some(match filter_text {
        Some(filter_text) if filter_text != label => format!("{label}|filter={filter_text}"),
        _ => label.to_owned(),
    })
}

fn completion_source_context(source: &str, position: SourcePosition) -> String {
    let Some(line) = source_line_at(source, position.line) else {
        return "prefix=<missing-line> before=<missing-line> line=<missing-line>".to_owned();
    };
    let cursor = byte_for_column(line, position.column).min(line.len());
    let before = &line[..cursor];
    let prefix = identifier_prefix_from_before(before);
    let effective_position = effective_identifier_completion_position(source, position);
    let effective_context = (effective_position != position)
        .then(|| effective_completion_source_context(source, effective_position))
        .flatten()
        .unwrap_or_default();

    format!(
        "prefix={} before={} line={}{}",
        debug_text_preview(prefix),
        debug_text_preview(before),
        debug_text_preview(line),
        effective_context
    )
}

fn effective_completion_source_context(source: &str, position: SourcePosition) -> Option<String> {
    let line = source_line_at(source, position.line)?;
    let cursor = byte_for_column(line, position.column).min(line.len());
    let before = &line[..cursor];
    let prefix = identifier_prefix_from_before(before);

    Some(format!(
        " effectivePosition={}:{} effectivePrefix={} effectiveBefore={}",
        position.line,
        position.column,
        debug_text_preview(prefix),
        debug_text_preview(before)
    ))
}

fn effective_identifier_completion_position(
    source: &str,
    position: SourcePosition,
) -> SourcePosition {
    let Some(line) = source_line_at(source, position.line) else {
        return position;
    };
    let cursor = byte_for_column(line, position.column).min(line.len());
    let bytes = line.as_bytes();

    if cursor >= bytes.len() || !is_identifier_continue_byte(bytes[cursor]) {
        return position;
    }

    let mut end = cursor;

    while end < bytes.len() && is_identifier_continue_byte(bytes[end]) {
        end += 1;
    }

    SourcePosition {
        line: position.line,
        column: column_for_byte(line, end),
    }
}

fn source_line_at(source: &str, line: usize) -> Option<&str> {
    source
        .split('\n')
        .nth(line.checked_sub(1)?)
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

fn identifier_prefix_from_before(before: &str) -> &str {
    let start = before
        .char_indices()
        .rev()
        .find_map(|(index, character)| {
            (!is_identifier_continue_char(character)).then_some(index + character.len_utf8())
        })
        .unwrap_or_default();

    &before[start..]
}

fn is_identifier_continue_char(character: char) -> bool {
    character == '_' || character.is_ascii_alphanumeric()
}

fn byte_for_column(line: &str, column: usize) -> usize {
    let target = column.saturating_sub(1);

    line.char_indices()
        .nth(target)
        .map(|(index, _)| index)
        .unwrap_or(line.len())
}

fn column_for_byte(line: &str, byte: usize) -> usize {
    line[..byte.min(line.len())].chars().count() + 1
}

fn is_identifier_continue_byte(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

fn definition_response_target(response: &Value) -> String {
    let Some(result) = response.get("result") else {
        return "result=<missing>".to_owned();
    };
    if result.is_null() {
        return "result=<null>".to_owned();
    }

    let uri = result
        .get("uri")
        .and_then(Value::as_str)
        .unwrap_or("<unknown>");
    let line = result
        .get("range")
        .and_then(|range| range.get("start"))
        .and_then(|start| start.get("line"))
        .and_then(Value::as_u64)
        .map(|line| line + 1)
        .unwrap_or_default();
    let column = result
        .get("range")
        .and_then(|range| range.get("start"))
        .and_then(|start| start.get("character"))
        .and_then(Value::as_u64)
        .map(|column| column + 1)
        .unwrap_or_default();

    format!("result={uri}:{line}:{column}")
}

fn content_change_debug_label(change: &Value) -> String {
    let text = change
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let range = change
        .get("range")
        .and_then(|range| {
            let start = range.get("start")?;
            let end = range.get("end")?;
            let start_line = start.get("line")?.as_u64()?;
            let start_character = start.get("character")?.as_u64()?;
            let end_line = end.get("line")?.as_u64()?;
            let end_character = end.get("character")?.as_u64()?;

            Some(format!(
                "{start_line}:{start_character}-{end_line}:{end_character}"
            ))
        })
        .unwrap_or_else(|| "full".to_owned());

    format!(
        "range={range} text={} bytes={}",
        debug_text_preview(text),
        text.len()
    )
}

fn debug_text_preview(text: &str) -> String {
    const MAX_PREVIEW_CHARS: usize = 24;

    let mut preview = text.chars().take(MAX_PREVIEW_CHARS).collect::<String>();
    let truncated = text.chars().nth(MAX_PREVIEW_CHARS).is_some();

    if truncated {
        preview.push_str("...");
    }

    format!("{preview:?}")
}

fn trace_config_from_initialize(message: &Value) -> TraceConfig {
    trace_config_from_params(
        message
            .get("params")
            .and_then(|params| params.get("initializationOptions")),
    )
}

fn trace_config_from_params(params: Option<&Value>) -> TraceConfig {
    let server = params
        .and_then(|params| params.get("trace"))
        .and_then(|trace| trace.get("server"))
        .and_then(Value::as_str)
        .and_then(ServerTraceLevel::parse)
        .unwrap_or_default();
    let log_verbosity = params
        .and_then(|params| params.get("logVerbosity"))
        .and_then(Value::as_str)
        .and_then(LogVerbosity::parse)
        .unwrap_or_default();

    TraceConfig {
        server,
        log_verbosity,
    }
}

impl TraceConfig {
    fn enabled(self) -> bool {
        self.server != ServerTraceLevel::Off || self.log_verbosity >= LogVerbosity::Info
    }

    fn verbose(self) -> bool {
        self.server == ServerTraceLevel::Verbose || self.log_verbosity >= LogVerbosity::Debug
    }
}

impl ServerTraceLevel {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "messages" => Some(Self::Messages),
            "verbose" => Some(Self::Verbose),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Messages => "messages",
            Self::Verbose => "verbose",
        }
    }
}

impl LogVerbosity {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "error" => Some(Self::Error),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            "trace" => Some(Self::Trace),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Error => "error",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

fn source_span_intersects_range(span: SourceSpan, range: SourceRange) -> bool {
    position_key(span.start) < position_key(range.end)
        && position_key(range.start) < position_key(span.end)
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

fn apply_content_changes(current: &str, changes: &[Value]) -> Option<String> {
    let mut text = current.to_owned();

    for change in changes {
        let replacement = change.get("text")?.as_str()?;

        if change.get("range").is_none_or(Value::is_null) {
            text = replacement.to_owned();
            continue;
        }

        apply_incremental_change(&mut text, change.get("range")?, replacement)?;
    }

    Some(text)
}

fn apply_incremental_change(text: &mut String, range: &Value, replacement: &str) -> Option<()> {
    let start = byte_offset_from_lsp_position(text, range.get("start")?)?;
    let end = byte_offset_from_lsp_position(text, range.get("end")?)?;

    if start > end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return None;
    }

    text.replace_range(start..end, replacement);

    Some(())
}

fn byte_offset_from_lsp_position(source: &str, position: &Value) -> Option<usize> {
    let target_line = position.get("line")?.as_u64()? as usize;
    let target_character = position.get("character")?.as_u64()? as usize;
    let mut offset = 0;

    if source.is_empty() {
        return (target_line == 0).then_some(0);
    }

    for (line, segment) in source.split_inclusive('\n').enumerate() {
        let text = line_without_ending(segment);

        if line == target_line {
            return Some(offset + byte_for_lsp_character(text, target_character));
        }

        offset += segment.len();
    }

    (target_line == source.lines().count()).then_some(source.len())
}

fn exact_byte_offset_from_lsp_position(source: &str, position: &Value) -> Option<usize> {
    let target_line = position.get("line")?.as_u64()? as usize;
    let target_character = position.get("character")?.as_u64()? as usize;
    let offset = byte_offset_from_lsp_position(source, position)?;
    let actual_line = source[..offset]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count();
    if actual_line != target_line {
        return None;
    }
    let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
    let actual_character = source[line_start..offset].encode_utf16().count();

    (actual_character == target_character).then_some(offset)
}

fn line_without_ending(line: &str) -> &str {
    line.strip_suffix('\n')
        .unwrap_or(line)
        .strip_suffix('\r')
        .unwrap_or_else(|| line.strip_suffix('\n').unwrap_or(line))
}

fn byte_for_lsp_character(line: &str, target_character: usize) -> usize {
    let mut character = 0;

    for (index, value) in line.char_indices() {
        if character >= target_character {
            return index;
        }

        character += value.len_utf16();

        if character > target_character {
            return index;
        }
    }

    line.len()
}
