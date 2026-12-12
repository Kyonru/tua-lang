//! Shader compilation has its own idle worker; interactive requests never wait for LOVE.
use super::analysis::AnalysisSnapshot;
use super::protocol::{lsp_diagnostic_from_core, publish_diagnostics};
use super::scheduler::ServerEvent;
use super::uri::{path_from_uri, uri_from_path};
use super::LspServer;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant};
use tua_core::shader_validation::{validation_diagnostics, ShaderValidator};

const DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Clone, Default)]
pub(super) struct ShaderState {
    enabled: bool,
    generation: u64,
    due: Option<Instant>,
    busy: bool,
    observed_revision: u64,
    diagnostics: BTreeMap<String, Vec<Value>>,
    last_note: Option<String>,
    #[cfg(feature = "luau-migration-spike")]
    native_cancel: Option<tua_core::analysis::luau_spike::LuauCancellation>,
}

struct Job {
    generation: u64,
    legacy: Option<AnalysisSnapshot>,
    overlays: BTreeMap<PathBuf, String>,
    #[cfg(feature = "luau-migration-spike")]
    adopted: Option<super::analysis::AdoptedShaderBatch>,
    #[cfg(feature = "luau-migration-spike")]
    adopted_pending: Option<(
        super::analysis::AnalysisHost,
        super::configuration::WorkspaceSettings,
        tua_core::analysis::luau_spike::LuauCancellation,
    )>,
    error: Option<String>,
}

pub(super) struct ShaderResult {
    generation: u64,
    diagnostics: BTreeMap<String, Vec<Value>>,
    note: Option<String>,
}

pub(super) struct ShaderWorker {
    sender: Option<SyncSender<Job>>,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(feature = "luau-migration-spike")]
    native_cancel: std::sync::Mutex<Option<tua_core::analysis::luau_spike::LuauCancellation>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ShaderWorker {
    pub(super) fn new(
        mut validator: Box<dyn ShaderValidator>,
        events: SyncSender<ServerEvent>,
    ) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<Job>(1);
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = cancelled.clone();
        let thread = std::thread::spawn(move || {
            let mut previous_inputs = Vec::new();
            let mut previous_validator = String::new();
            let mut previous_outcomes = Vec::new();
            while let Ok(job) = receiver.recv() {
                #[cfg(feature = "luau-migration-spike")]
                let mut adopted = job.adopted;
                let result = (|| {
                    if let Some(error) = &job.error {
                        return Err(error.clone());
                    }
                    #[cfg(feature = "luau-migration-spike")]
                    if let Some((host, settings, cancellation)) = &job.adopted_pending {
                        host.qualify_idle_shader_assets(cancellation)?;
                        if cancellation.is_cancelled() {
                            return Err("shader asset qualification cancelled".to_owned());
                        }
                        adopted = Some(host.adopted_shader_batch(settings)?.ok_or_else(|| {
                            "Current shader loader facts are unavailable after qualification"
                                .to_owned()
                        })?);
                    }
                    #[allow(unused_mut)]
                    let mut requests = match &job.legacy {
                        Some(snapshot) => snapshot.shader_requests(&job.overlays)?,
                        None => Vec::new(),
                    };
                    #[cfg(feature = "luau-migration-spike")]
                    if let Some(adopted) = &adopted {
                        requests.extend(adopted.requests.iter().cloned());
                    }
                    tua_core::shader_validation::check_request_limits(&requests)?;
                    let inputs: Vec<_> = requests
                        .iter()
                        .map(|request| {
                            (
                                request.asset.path.clone(),
                                request.target,
                                request.mode,
                                request.source.clone(),
                            )
                        })
                        .collect();
                    let validator_key = validator.cache_key();
                    let outcomes =
                        if inputs == previous_inputs && validator_key == previous_validator {
                            previous_outcomes.clone()
                        } else {
                            let outcomes = validator.validate(&requests)?;
                            if outcomes.len() != requests.len() {
                                return Err("incomplete shader validator results".to_owned());
                            }
                            previous_inputs = inputs;
                            previous_validator = validator_key;
                            previous_outcomes = outcomes.clone();
                            outcomes
                        };
                    let mut diagnostics = BTreeMap::<String, Vec<Value>>::new();
                    for diagnostic in validation_diagnostics(&requests, &outcomes) {
                        #[cfg(feature = "luau-migration-spike")]
                        if let Some(adopted) = adopted
                            .as_ref()
                            .filter(|batch| batch.owns(&diagnostic.file))
                        {
                            if let Some((uri, value)) = adopted.diagnostic(diagnostic) {
                                diagnostics.entry(uri).or_default().push(value);
                            }
                            continue;
                        }
                        if let Some(snapshot) = &job.legacy {
                            for diagnostic in snapshot.apply_shader_policy(vec![diagnostic]) {
                                let source = snapshot.source(&diagnostic.file).unwrap_or("");
                                diagnostics
                                    .entry(uri_from_path(&diagnostic.file))
                                    .or_default()
                                    .push(lsp_diagnostic_from_core(diagnostic, source));
                            }
                        }
                    }
                    Ok(diagnostics)
                })();
                // The validator may own a LOVE process. A job is the full batch
                // of work, so release it before publishing results or waiting
                // for the next edit. Cached outcomes still avoid revalidation.
                validator.stop();
                let (diagnostics, note) = match result {
                    Ok(diagnostics) => (diagnostics, None),
                    Err(note) => (BTreeMap::new(), Some(note)),
                };
                let mut event = ServerEvent::ShadersFinished(ShaderResult {
                    generation: job.generation,
                    diagnostics,
                    note,
                });
                loop {
                    if stopped.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    match events.try_send(event) {
                        Ok(()) => break,
                        Err(mpsc::TrySendError::Disconnected(_)) => return,
                        Err(mpsc::TrySendError::Full(pending)) => {
                            event = pending;
                            std::thread::sleep(Duration::from_millis(5));
                        }
                    }
                }
            }
        });
        Self {
            sender: Some(sender),
            cancelled,
            #[cfg(feature = "luau-migration-spike")]
            native_cancel: std::sync::Mutex::new(None),
            thread: Some(thread),
        }
    }

    pub(super) fn dispatch_due(&self, server: &mut LspServer) {
        let now = Instant::now();
        if !server.shaders.enabled
            || server.shaders.busy
            || server.shaders.due.is_none_or(|due| due > now)
        {
            return;
        }
        // Adopted projects supply actual checked loader facts from the
        // retained upstream session. No legacy snapshot or second Lua
        // analysis is run to construct their GLSL validation work.
        #[cfg(feature = "luau-migration-spike")]
        let mut error = None;
        #[cfg(not(feature = "luau-migration-spike"))]
        let error = None;
        #[cfg(feature = "luau-migration-spike")]
        let mut adopted_pending = None;
        #[cfg(feature = "luau-migration-spike")]
        let mut native_cancel = None;
        #[cfg(feature = "luau-migration-spike")]
        let adopted = if server.analysis.has_luau_projects() {
            match server.analysis.adopted_shader_batch(&server.settings) {
                Ok(Some(batch)) => Some(batch),
                Ok(None) => {
                    // Disconnected loader candidates may never be visited by
                    // an open document diagnostic. Qualify only their dirty
                    // closure on the idle worker using the SAME retained
                    // native session, not a second project type engine.
                    match tua_core::analysis::luau_spike::LuauCancellation::new() {
                        Ok(token) => {
                            native_cancel = Some(token.clone());
                            adopted_pending =
                                Some((server.analysis.clone(), server.settings.clone(), token));
                        }
                        Err(error_value) => error = Some(error_value.to_string()),
                    }
                    None
                }
                Err(note) => {
                    error = Some(note);
                    None
                }
            }
        } else {
            None
        };
        let legacy = server.analysis.has_legacy_projects().then(|| {
            server
                .analysis
                .snapshot(&server.workspace_folders, &server.settings)
        });
        let overlays = server
            .analysis
            .open_uris()
            .into_iter()
            .filter_map(|uri| {
                let path = path_from_uri(&uri);
                let extension = path.extension()?.to_str()?;
                matches!(extension, "glsl" | "vert" | "frag" | "vs" | "fs")
                    .then(|| {
                        server
                            .analysis
                            .document_text(&uri)
                            .map(|source| (path, source.to_owned()))
                    })
                    .flatten()
            })
            .collect();
        let job = Job {
            generation: server.shaders.generation,
            legacy,
            overlays,
            #[cfg(feature = "luau-migration-spike")]
            adopted,
            #[cfg(feature = "luau-migration-spike")]
            adopted_pending,
            error,
        };
        if self
            .sender
            .as_ref()
            .is_some_and(|sender| sender.try_send(job).is_ok())
        {
            server.shaders.busy = true;
            server.shaders.due = None;
            #[cfg(feature = "luau-migration-spike")]
            {
                if let Ok(mut active) = self.native_cancel.lock() {
                    *active = native_cancel.clone();
                }
                server.shaders.native_cancel = native_cancel;
            }
        }
    }
}

impl LspServer {
    pub(super) fn configure_shaders(&mut self, message: &Value) {
        // Clients must explicitly attest workspace trust before external tools run.
        self.shaders.enabled = message
            .pointer("/params/initializationOptions/workspaceTrusted")
            .and_then(Value::as_bool)
            == Some(true);
        self.queue_shaders();
    }

    pub(super) fn queue_shaders(&mut self) {
        if self.shaders.enabled {
            #[cfg(feature = "luau-migration-spike")]
            if let Some(cancel) = self.shaders.native_cancel.take() {
                cancel.cancel();
            }
            self.shaders.generation = self.shaders.generation.wrapping_add(1);
            self.shaders.due = Some(Instant::now() + DEBOUNCE);
            self.shaders.observed_revision = self.analysis.revision();
        }
    }

    pub(super) fn observe_shader_revision(&mut self) {
        if self.shaders.observed_revision != self.analysis.revision() {
            self.queue_shaders();
        }
    }

    pub(super) fn shader_due(&self) -> Option<Instant> {
        (!self.shaders.busy).then_some(self.shaders.due).flatten()
    }

    pub(super) fn shader_diagnostics(&self, uri: &str) -> impl Iterator<Item = Value> + '_ {
        self.shaders
            .diagnostics
            .get(uri)
            .into_iter()
            .flatten()
            .cloned()
    }

    pub(super) fn finish_shaders(&mut self, result: ShaderResult) -> Vec<Value> {
        self.shaders.busy = false;
        #[cfg(feature = "luau-migration-spike")]
        {
            self.shaders.native_cancel = None;
        }
        if result.generation != self.shaders.generation {
            return Vec::new();
        }
        let mut messages = Vec::new();
        if let Some(note) = &result.note {
            if self.shaders.last_note.as_ref() != Some(note) {
                messages.push(
                    json!({"jsonrpc":"2.0", "method":"window/logMessage", "params":{
                        "type": 2, "message": format!("Shader validation unavailable: {note}")
                    }}),
                );
            }
        }
        self.shaders.last_note = result.note;
        let old = std::mem::replace(&mut self.shaders.diagnostics, result.diagnostics);
        let paths: std::collections::BTreeSet<_> = old
            .keys()
            .chain(self.shaders.diagnostics.keys())
            .cloned()
            .collect();
        let mut changed = false;
        for uri in paths {
            if old.get(&uri) == self.shaders.diagnostics.get(&uri) {
                continue;
            }
            changed = true;
            // Pull clients own source-document diagnostics. Refresh their full
            // report instead of replacing it with a shader-only publication.
            let path = path_from_uri(&uri);
            let shader_file = path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    matches!(extension, "glsl" | "vert" | "frag" | "vs" | "fs")
                });
            if self.client_pull_diagnostics && !shader_file {
                continue;
            }
            // Preserve existing language diagnostics and replace only validator-owned entries.
            let mut diagnostics = self
                .last_published_diagnostics
                .get(&uri)
                .cloned()
                .unwrap_or_default();
            diagnostics.retain(|diagnostic| {
                diagnostic.get("code").and_then(Value::as_str) != Some("TL2016")
            });
            diagnostics.extend(self.shader_diagnostics(&uri));
            self.last_published_diagnostics
                .insert(uri.clone(), diagnostics.clone());
            messages.push(publish_diagnostics(&uri, diagnostics));
        }
        if changed && self.client_pull_diagnostics && self.client_diagnostic_refresh {
            let id = self.next_request_id();
            messages.push(super::protocol::workspace_diagnostic_refresh_request(id));
        }
        messages
    }
}

impl Drop for ShaderWorker {
    fn drop(&mut self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
        #[cfg(feature = "luau-migration-spike")]
        if let Ok(mut active) = self.native_cancel.lock() {
            if let Some(cancel) = active.take() {
                cancel.cancel();
            }
        }
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_shader_result_is_discarded_without_replacing_current_diagnostics() {
        let mut server = LspServer::default();
        server.shaders.enabled = true;
        server.queue_shaders();
        let generation = server.shaders.generation;
        server.queue_shaders();
        let messages = server.finish_shaders(ShaderResult {
            generation,
            diagnostics: BTreeMap::from([(
                "file:///old.glsl".into(),
                vec![json!({"code":"TL2016"})],
            )]),
            note: None,
        });
        assert!(messages.is_empty());
        assert!(server.shaders.diagnostics.is_empty());
        assert!(server.shader_due().is_some());
    }
    #[test]
    fn pull_clients_refresh_source_reports_without_shader_only_replacements() {
        let mut server = LspServer {
            client_pull_diagnostics: true,
            client_diagnostic_refresh: true,
            ..Default::default()
        };
        let messages = server.finish_shaders(ShaderResult {
            generation: 0,
            diagnostics: BTreeMap::from([
                ("file:///main.tua".into(), vec![json!({"code":"TL2016"})]),
                ("file:///effect.glsl".into(), vec![json!({"code":"TL2016"})]),
            ]),
            note: None,
        });
        assert!(messages
            .iter()
            .any(|message| message["method"] == "workspace/diagnostic/refresh"));
        assert!(messages
            .iter()
            .any(|message| message["params"]["uri"] == "file:///effect.glsl"));
        assert!(!messages
            .iter()
            .any(|message| message["params"]["uri"] == "file:///main.tua"));
        assert_eq!(server.shader_diagnostics("file:///main.tua").count(), 1);
    }

    #[test]
    fn validator_publications_preserve_language_diagnostics() {
        let mut server = LspServer::default();
        let uri = "file:///main.tua";
        server
            .last_published_diagnostics
            .insert(uri.into(), vec![json!({"code":"TL1003"})]);
        let messages = server.finish_shaders(ShaderResult {
            generation: 0,
            diagnostics: BTreeMap::from([(uri.into(), vec![json!({"code":"TL2016"})])]),
            note: None,
        });
        assert_eq!(
            messages[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let messages = server.finish_shaders(ShaderResult {
            generation: 0,
            diagnostics: BTreeMap::new(),
            note: None,
        });
        assert_eq!(
            messages[0]["params"]["diagnostics"],
            json!([{"code":"TL1003"}])
        );
    }
}
