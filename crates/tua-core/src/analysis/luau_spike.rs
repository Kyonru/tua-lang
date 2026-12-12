//! Shared upstream Luau native ABI and explicit M1 feasibility probe.
//!
//! The original whole-snapshot V1 probe stays reproducible. The V2 session
//! module accepts classified, resolved VFS revisions and returns owned typed
//! semantic facts for the opted-in language mode. No legacy type facts enter
//! either native path. Packaging the pinned native library remains gated.

use std::ffi::{c_char, c_void, CStr};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{json, Value};

use super::VfsSnapshot;
use crate::module_path_index::ModulePathIndex;
use crate::vfs::{module_name_for_path, normalize_path, ModulePathSeparator, VfsSourceKind};
use crate::SourcePosition;

mod session;
pub use session::*;

const MAX_SOURCES: usize = 128;
const MAX_BYTES: usize = 1024 * 1024;

unsafe extern "C" {
    fn tua_luau_spike_cancellation_new() -> *mut c_void;
    fn tua_luau_spike_cancel(handle: *mut c_void);
    fn tua_luau_spike_cancellation_free(handle: *mut c_void);
    fn tua_luau_spike_session_new() -> *mut c_void;
    fn tua_luau_spike_session_free(session: *mut c_void);
    fn tua_luau_spike_session_analyze(
        session: *mut c_void,
        input: *const c_char,
        length: usize,
        handle: *mut c_void,
    ) -> *mut c_char;
    fn tua_luau_spike_free(result: *mut c_char);
}

struct Cancellation(NonNull<c_void>);

// The native handle retains a shared_ptr to FrontendCancellationToken. Its
// only concurrent operation is an atomic cancellation flag; the Rust owner
// outlives the scoped polling thread and the native analyze call.
unsafe impl Sync for Cancellation {}
// Ownership may move to the last clone of a request token. Native shared_ptr
// ownership and its atomic cancellation state have no thread affinity.
unsafe impl Send for Cancellation {}

impl Cancellation {
    fn new() -> Result<Self, String> {
        NonNull::new(unsafe { tua_luau_spike_cancellation_new() })
            .map(Self)
            .ok_or_else(|| "failed to allocate Luau spike cancellation handle".into())
    }

    fn cancel(&self) {
        unsafe { tua_luau_spike_cancel(self.0.as_ptr()) }
    }
}

impl Drop for Cancellation {
    fn drop(&mut self) {
        unsafe { tua_luau_spike_cancellation_free(self.0.as_ptr()) }
    }
}

struct OwnedResponse(NonNull<c_char>);

impl Drop for OwnedResponse {
    fn drop(&mut self) {
        unsafe { tua_luau_spike_free(self.0.as_ptr()) }
    }
}

#[derive(Default)]
pub(super) struct NativeSession(Option<NonNull<c_void>>);

impl std::fmt::Debug for NativeSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeSession")
            .field("initialized", &self.0.is_some())
            .finish()
    }
}

// Native Session has no Rust callbacks or borrowed arena pointers. Access and
// destruction are serialized by the host mutex; no native operations on a
// session overlap. Production thread affinity/long-session qualification is
// still a release gate, not established by this M1 exclusive-access proof.
unsafe impl Send for NativeSession {}

impl Drop for NativeSession {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            unsafe { tua_luau_spike_session_free(session.as_ptr()) }
        }
    }
}

impl NativeSession {
    fn handle(&mut self) -> Result<NonNull<c_void>, String> {
        if let Some(session) = self.0 {
            return Ok(session);
        }
        let session = NonNull::new(unsafe { tua_luau_spike_session_new() })
            .ok_or_else(|| "failed to allocate native Luau session".to_owned())?;
        self.0 = Some(session);
        Ok(session)
    }
}

fn invoke(
    session: &mut NativeSession,
    request: &Value,
    cancelled: Option<&AtomicBool>,
) -> Result<Value, String> {
    let request = serde_json::to_vec(request).map_err(|error| error.to_string())?;
    if request.len() > MAX_BYTES {
        return Err("Luau spike request exceeds 1 MiB".into());
    }
    let session = session.handle()?;
    let cancellation = Cancellation::new()?;
    let complete = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        let poller = cancelled.map(|cancelled| {
            // A scoped monitor is sufficient for a feasibility probe. M4 must
            // replace this with request-lifecycle cancellation, not a thread per
            // query, before introducing production analysis scheduling.
            let complete = &complete;
            let cancellation = &cancellation;
            scope.spawn(move || {
                while !complete.load(Ordering::Acquire) {
                    if cancelled.load(Ordering::Acquire) {
                        cancellation.cancel();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
        });
        if cancelled.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            cancellation.cancel();
        }
        let result = unsafe {
            tua_luau_spike_session_analyze(
                session.as_ptr(),
                request.as_ptr().cast(),
                request.len(),
                cancellation.0.as_ptr(),
            )
        };
        complete.store(true, Ordering::Release);
        if let Some(poller) = poller {
            let _ = poller.join();
        }
        result
    });
    let result = OwnedResponse(
        NonNull::new(result)
            .ok_or_else(|| "native Luau spike returned no owned result".to_owned())?,
    );
    // The pinned adapter returns one NUL-terminated UTF-8 JSON allocation.
    let response = unsafe { CStr::from_ptr(result.0.as_ptr()) }.to_bytes();
    let response: Value = serde_json::from_slice(response).map_err(|error| error.to_string())?;
    if response.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("Luau spike response version mismatch".into());
    }
    Ok(response)
}

/// Explicit opt-in even when the development-only feature is compiled.
pub fn enabled() -> bool {
    std::env::var("TUA_LUAU_MIGRATION_SPIKE").as_deref() == Ok("1")
}

/// Limited M1 extension discovery. M2 replaces this with project-wide mode
/// and source classification; this feature never changes normal builds.
pub fn typed_extension_for_spike(extension: &str) -> bool {
    enabled() && matches!(extension, "tua" | "luau")
}

/// Generate the small LÖVE signature subset from the authoritative catalog.
/// The remaining research declarations intentionally cover only the fixture's
/// Vec2, Store and ScenePoint uses, not all supported Tua APIs.
fn host_definitions() -> Result<String, String> {
    let source = include_str!("../../../../scripts/luau-migration/analyzer/fixtures/host.d.luau");
    let mut definitions = source.to_owned();
    for (target, placeholder) in [
        (
            "love.graphics.getDimensions",
            "getDimensions: () -> (number, number)",
        ),
        ("love.timer.getTime", "getTime: () -> number"),
    ] {
        let signature = crate::love_api_signatures::signatures_for_target(target)
            .and_then(|signatures| signatures.first())
            .ok_or_else(|| format!("missing LÖVE catalog signature for {target}"))?;
        let (name, returns) = signature
            .label
            .strip_prefix("function ")
            .and_then(|label| label.split_once("(): "))
            .ok_or_else(|| format!("unsupported research signature: {}", signature.label))?;
        let member = name.rsplit('.').next().ok_or("missing member")?;
        let returns = if returns.contains(',') {
            format!("({returns})")
        } else {
            returns.to_owned()
        };
        if !definitions.contains(placeholder) {
            return Err(format!("missing definition placeholder for {target}"));
        }
        definitions = definitions.replace(placeholder, &format!("{member}: () -> {returns}"));
    }
    Ok(definitions)
}

fn module_id(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| "non-UTF-8 path in spike".into())
}

/// Construct the native request from the exact immutable project inputs.
/// Module keys come from the existing shared ModulePathIndex, not native disk
/// lookups. M2 must extend collision checks and canonical runtime keys rather
/// than treating this bounded direct-child probe as the final resolver.
pub(super) fn analyze_snapshot(
    session: &mut NativeSession,
    revision: u64,
    snapshot: &VfsSnapshot,
    modules: &ModulePathIndex,
    path: &Path,
    position: Option<SourcePosition>,
    cancelled: Option<&AtomicBool>,
) -> Result<Value, String> {
    let path = normalize_path(path);
    if snapshot.file(&path).is_none() {
        return Err("entry is not present in the current VFS revision".into());
    }
    let mut sources = serde_json::Map::new();
    let mut bytes = 0usize;
    for file in snapshot.files() {
        if !matches!(file.kind(), VfsSourceKind::Tua | VfsSourceKind::Lua) {
            continue;
        }
        bytes = bytes.saturating_add(file.source().len());
        if bytes > MAX_BYTES || sources.len() >= MAX_SOURCES {
            return Err("Luau spike project exceeds research input limits".into());
        }
        sources.insert(module_id(file.path())?.into(), json!(file.source()));
    }
    let mut edges = Vec::new();
    for file in snapshot.files() {
        let id = module_id(file.path())?;
        if !sources.contains_key(id) {
            continue;
        }
        let Some(index) = modules.project_modules_for_path(file.path()) else {
            continue;
        };
        for (key, target) in index {
            let target_id = module_id(target)?;
            if !sources.contains_key(target_id) {
                continue;
            }
            edges.push(json!({"from": id, "literal": key, "to": target_id}));
            if let Some(parent) = file.path().parent() {
                if let Some(relative) =
                    module_name_for_path(parent, target, ModulePathSeparator::Slash)
                {
                    edges.push(
                        json!({"from": id, "literal": format!("./{relative}"), "to": target_id}),
                    );
                }
            }
        }
    }
    let queries = if let Some(position) = position {
        let line = position.line.checked_sub(1).ok_or("invalid source line")?;
        let source = snapshot.source(&path).ok_or("missing entry source")?;
        let text = source
            .split('\n')
            .nth(line)
            .ok_or("source line out of range")?
            .trim_end_matches('\r');
        let column = crate::source_text::byte_for_column(text, position.column);
        vec![json!({"id": "probe", "line": line, "column": column, "complete": true})]
    } else {
        Vec::new()
    };
    let mut request = json!({"version": 1, "revision": revision, "entry": module_id(&path)?,
        "sources": sources, "edges": edges, "definitions": host_definitions()?, "queries": queries, "metrics": true});
    if let Ok(domain) = std::env::var("TUA_LUAU_SPIKE_DOMAIN") {
        if !matches!(
            domain.as_str(),
            "native-ecs" | "ecs-context" | "signals-context"
        ) {
            return Err("unknown research domain projection".into());
        }
        request["domainProjection"] = json!(domain);
    }
    let result = invoke(session, &request, cancelled)?;
    if result["status"] == "adapter-error" {
        return Err(result["message"]
            .as_str()
            .unwrap_or("native Luau spike failed")
            .to_owned());
    }
    if result["revision"].as_u64() != Some(revision) {
        return Err("Luau spike response revision mismatch".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnalysisHost, AnalysisSourceKind};
    use std::path::PathBuf;

    #[test]
    fn luau_migration_probe_uses_frozen_sources_and_native_cancellation() {
        let root = PathBuf::from("fixture/src");
        let main = root.join("main.tua");
        let module = root.join("score.luau");
        let mut host = AnalysisHost::new();
        host.set_source_roots([root]);
        host.set_file_with_kind(
            &main,
            "local m = require(\"./score\")\nlocal score: number = m.value\nreturn score\n",
            AnalysisSourceKind::Tua,
        );
        host.set_file_with_kind(&module, "return { value = 5 }\n", AnalysisSourceKind::Tua);
        let original = host.luau_migration_probe(&main, None, None).unwrap();
        assert_eq!(original["status"], "checked");
        assert_eq!(original["diagnostics"], json!([]));
        assert_eq!(original["metrics"]["frontendRebuilt"], true);
        let warm = host.luau_migration_probe(&main, None, None).unwrap();
        assert_eq!(warm["metrics"]["checkedModules"], json!([]));
        assert_eq!(warm["metrics"]["validatedModules"], 0);
        assert_eq!(warm["metrics"]["frontendRebuilt"], false);
        host.open_document_with_kind(
            &module,
            "return { value = \"five\" }\n",
            AnalysisSourceKind::Tua,
        );
        let stale = original["revision"].as_u64().unwrap();
        let next = host.luau_migration_probe(&main, None, None).unwrap();
        assert!(next["revision"].as_u64().unwrap() > stale);
        assert!(!next["diagnostics"].as_array().unwrap().is_empty());
        assert_eq!(next["metrics"]["frontendRebuilt"], false);
        assert_eq!(
            next["metrics"]["dirtyModules"],
            json!([crate::vfs::normalize_path(&module).to_str().unwrap()])
        );
        assert_eq!(next["metrics"]["validatedModules"], 1);
        let cancelled = AtomicBool::new(true);
        let result = host
            .luau_migration_probe(&main, None, Some(&cancelled))
            .unwrap();
        assert_eq!(result["status"], "cancelled");
        host.close_document(&module);
        let recovered = host.luau_migration_probe(&main, None, None).unwrap();
        assert_eq!(recovered["diagnostics"], original["diagnostics"]);
        assert_eq!(recovered["imports"], original["imports"]);
    }

    #[test]
    fn luau_migration_probe_query_converts_unicode_columns_to_upstream_bytes() {
        let root = PathBuf::from("fixture/src");
        let main = root.join("main.tua");
        let source =
            "local v = vec2(0, 0)\r\nlocal text = \"🌳\"; local result = v.x\r\nreturn result\r\n";
        let line = source.lines().nth(1).unwrap();
        let column = line[..line.find("v.x").unwrap()].chars().count() + 1;
        let mut host = AnalysisHost::new();
        host.set_source_roots([root]);
        host.set_file_with_kind(&main, source, AnalysisSourceKind::Tua);
        let result = host
            .luau_migration_probe(&main, Some(SourcePosition { line: 2, column }), None)
            .unwrap();
        assert_eq!(result["queries"][0]["type"], "Vec2", "{result}");
        assert_eq!(
            result["queries"][0]["binding"]["span"]["start"],
            json!([0, 6])
        );
    }
}
