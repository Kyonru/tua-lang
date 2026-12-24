//! Versioned native semantic inputs and owned results for Luau projects.
//!
//! Callers supply the shared project's source classification and resolved
//! require edges. The retained frontend checks those exact source revisions.

use super::{Cancellation, NativeSession, OwnedResponse};
use crate::analysis::luau_shader::{
    LuauShaderAssets, LuauShaderLoaderFact, LuauShaderRawLiteral, LuauShaderSendFact,
};
use crate::source_text::{byte_for_column, line_at};
use crate::vfs::{normalize_path, VfsLineageId, VfsSnapshot, VfsSourceKind, VfsSourceVersion};
use crate::{SourcePosition, SourceSpan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{c_char, c_void, CStr};
use std::fmt;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

mod completion_details;
pub use completion_details::*;
mod document_details;
mod inspector_details;
mod vector_fusion_details;
pub use inspector_details::*;
pub use vector_fusion_details::*;
mod member_usage_details;
mod projection;
pub use member_usage_details::*;
mod query_details;
mod require_completion_details;
pub use require_completion_details::*;
mod sprite_details;
mod stock_global_details;
mod stock_string_details;
pub use document_details::*;
pub(crate) use projection::LuauProjectedRequire;
use projection::{checked_overrides, remap_diagnostics};
pub use projection::{
    LuauAnalysisSourceOverride, LuauAnalysisSourceRole, LuauProjectionDiagnostic,
    LuauProjectionOrigin,
};
pub use query_details::*;
pub use sprite_details::*;

const VERSION: u32 = 2;
const MAX_SOURCES: usize = 4096;
const MAX_EDGES: usize = 131_072;
const MAX_QUERIES: usize = 64;
const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_DEFINITION_BYTES: usize = 8 * 1024 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 32 * 1024 * 1024;
const MAX_DELTA_BYTES: usize = 32 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

unsafe extern "C" {
    fn tua_luau_session_apply(
        session: *mut c_void,
        input: *const c_char,
        length: usize,
        cancellation: *mut c_void,
    ) -> *mut c_char;
    fn tua_luau_scan_requires(input: *const c_char, length: usize) -> *mut c_char;
    fn tua_luau_scan_inline_scope(input: *const c_char, length: usize) -> *mut c_char;
    fn tua_luau_parse_config(input: *const c_char, length: usize) -> *mut c_char;
    fn tua_luau_dialogue_playtest(
        input: *const c_char,
        length: usize,
        cancellation: *mut c_void,
    ) -> *mut c_char;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauError {
    InvalidInput(String),
    DomainRejected(Vec<crate::Diagnostic>),
    LuaRuntime {
        diagnostics: Vec<crate::Diagnostic>,
        paired_declaration: bool,
    },
    Transport(String),
    Cancelled,
    Stale {
        revision: u64,
        accepted_revision: u64,
    },
    Conflict {
        revision: u64,
    },
}

impl fmt::Display for LuauError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(message) => write!(f, "invalid Luau input: {message}"),
            Self::DomainRejected(diagnostics) => write!(
                f,
                "domain source rejected ({} diagnostics)",
                diagnostics.len()
            ),
            Self::LuaRuntime {
                paired_declaration, ..
            } => f.write_str(if *paired_declaration {
                "type analysis for this Lua runtime is owned by its paired declaration"
            } else {
                "this Lua runtime has no qualified module interface"
            }),
            Self::Transport(message) => write!(f, "Luau native boundary: {message}"),
            Self::Cancelled => f.write_str("Luau request cancelled"),
            Self::Stale {
                revision,
                accepted_revision,
            } => write!(
                f,
                "Luau revision {revision} is older than accepted revision {accepted_revision}"
            ),
            Self::Conflict { revision } => {
                write!(f, "conflicting Luau inputs for revision {revision}")
            }
        }
    }
}

impl std::error::Error for LuauError {}

fn invalid(message: impl Into<String>) -> LuauError {
    LuauError::InvalidInput(message.into())
}

fn transport(message: impl Into<String>) -> LuauError {
    LuauError::Transport(message.into())
}

/// A single request-lifecycle token. Clones refer to the same atomic upstream
/// cancellation state. Cancellation is sticky; use a new token for a new job.
#[derive(Clone)]
pub struct LuauCancellation(Arc<CancellationState>);

struct CancellationState {
    native: Cancellation,
    requested: AtomicBool,
}

impl fmt::Debug for LuauCancellation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LuauCancellation")
            .field("requested", &self.is_cancelled())
            .finish()
    }
}

impl LuauCancellation {
    pub fn new() -> Result<Self, LuauError> {
        Ok(Self(Arc::new(CancellationState {
            native: Cancellation::new().map_err(transport)?,
            requested: AtomicBool::new(false),
        })))
    }

    pub fn cancel(&self) {
        self.0.requested.store(true, Ordering::Release);
        self.0.native.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.requested.load(Ordering::Acquire)
    }
}

/// Run compiler-generated dialogue data and the trusted playtest harness only.
pub(crate) fn run_dialogue_playtest(
    source: &str,
    cancellation: &LuauCancellation,
) -> Result<serde_json::Value, LuauError> {
    if cancellation.is_cancelled() {
        return Err(LuauError::Cancelled);
    }
    let ptr = unsafe {
        tua_luau_dialogue_playtest(
            source.as_ptr().cast(),
            source.len(),
            cancellation.0.native.0.as_ptr(),
        )
    };
    let response = NonNull::new(ptr)
        .map(OwnedResponse)
        .ok_or_else(|| transport("Dialogue playtest VM returned no response"))?;
    let bytes = unsafe { CStr::from_ptr(response.0.as_ptr()) }.to_bytes();
    if bytes.len() > 4 * 1024 * 1024 {
        return Err(transport("Dialogue playtest response exceeds its limit"));
    }
    if cancellation.is_cancelled() {
        return Err(LuauError::Cancelled);
    }
    let response: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| transport(error.to_string()))?;
    if let Some(error) = response.get("error").and_then(serde_json::Value::as_str) {
        return Err(invalid(error));
    }
    response
        .get("result")
        .cloned()
        .ok_or_else(|| transport("Dialogue playtest VM returned an invalid response"))
}

/// Upstream positions are zero-based line and UTF-8 byte column pairs. Do not
/// send them directly as Tua scalar or LSP UTF-16 positions.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct LuauBytePosition(pub u32, pub u32);

impl LuauBytePosition {
    pub fn to_source_position(self, source: &str) -> Option<SourcePosition> {
        let line = self.0 as usize + 1;
        let text = line_at(source, line)?;
        let prefix = text.get(..self.1 as usize)?;
        Some(SourcePosition {
            line,
            column: prefix.chars().count() + 1,
        })
    }

    pub fn from_source_position(source: &str, position: SourcePosition) -> Option<Self> {
        let line = line_at(source, position.line)?;
        Self::from_source_line(line, position)
    }

    fn from_source_line(line: &str, position: SourcePosition) -> Option<Self> {
        if position.column == 0 || position.column > line.chars().count() + 1 {
            return None;
        }
        Some(Self(
            u32::try_from(position.line.checked_sub(1)?).ok()?,
            u32::try_from(byte_for_column(line, position.column)).ok()?,
        ))
    }
}

// Validate many AST facts in one linear line-index pass. Repeatedly calling
// line_at for every local use would rescan large source files quadratically.
pub(crate) struct AuthoredLines<'a>(Vec<&'a str>);

impl<'a> AuthoredLines<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self(
            source
                .split('\n')
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
                .collect(),
        )
    }

    pub(crate) fn position(&self, position: LuauBytePosition) -> Option<SourcePosition> {
        let line = self.0.get(position.0 as usize)?;
        let prefix = line.get(..position.1 as usize)?;
        Some(SourcePosition {
            line: position.0 as usize + 1,
            column: prefix.chars().count() + 1,
        })
    }

    pub(crate) fn byte_position(&self, position: SourcePosition) -> Option<LuauBytePosition> {
        let line = self.0.get(position.line.checked_sub(1)?)?;
        LuauBytePosition::from_source_line(line, position)
    }

    pub(crate) fn span(&self, span: LuauSpan) -> Option<SourceSpan> {
        if span.end < span.start {
            return None;
        }
        Some(SourceSpan {
            start: self.position(span.start)?,
            end: self.position(span.end)?,
        })
    }

    fn contains(&self, span: LuauSpan) -> bool {
        let valid = |LuauBytePosition(line, byte): LuauBytePosition| {
            self.0
                .get(line as usize)
                .is_some_and(|line| line.is_char_boundary(byte as usize))
        };
        span.start <= span.end && valid(span.start) && valid(span.end)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct LuauSpan {
    pub start: LuauBytePosition,
    pub end: LuauBytePosition,
}

impl LuauSpan {
    pub fn to_source_span(self, source: &str) -> Option<SourceSpan> {
        if self.end < self.start {
            return None;
        }
        Some(SourceSpan {
            start: self.start.to_source_position(source)?,
            end: self.end.to_source_position(source)?,
        })
    }

    pub fn source_slice(self, source: &str) -> Option<&str> {
        let span = self.to_source_span(source)?;
        let start = crate::source_text::byte_for_position(source, span.start)?;
        let end = crate::source_text::byte_for_position(source, span.end)?;
        source.get(start..end)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauDiagnosticOrigin {
    Syntax,
    Compiler,
    Target,
    Definition,
    Type,
    Lint,
    Asset,
    Domain,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LuauDiagnosticSeverity {
    #[default]
    Error,
    Warning,
    Info,
    Hint,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauDiagnostic {
    pub module: PathBuf,
    pub origin: LuauDiagnosticOrigin,
    pub span: LuauSpan,
    pub message: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub severity: LuauDiagnosticSeverity,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<LuauRelatedDiagnostic>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauRelatedDiagnostic {
    pub module: PathBuf,
    pub span: LuauSpan,
    pub message: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauStatus {
    Checked,
    PreflightRejected,
    DefinitionRejected,
    DomainUnqualified,
    Cancelled,
    Timeout,
    Stale,
    Conflict,
    AdapterError,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauBinding {
    #[serde(rename = "type")]
    pub ty: String,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauQueryResult {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: Option<String>,
    pub binding: Option<LuauBinding>,
    /// Exact authored identifier or short string selection for a checked hover.
    #[serde(
        rename = "hoverSelection",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub hover_selection: Option<LuauSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<String>,
    #[serde(
        rename = "authoredHoverDocumentation",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub authored_hover_documentation: Option<String>,
    #[serde(
        rename = "authoredAliasHover",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub authored_alias_hover: Option<LuauEditorLocation>,
    #[serde(
        rename = "authoredMemberHover",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub authored_member_hover: Option<LuauEditorLocation>,
    #[serde(
        rename = "builtinDocumentation",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub builtin_documentation: Option<LuauBuiltinDocumentation>,
    #[serde(
        rename = "loveDocumentationTarget",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    love_documentation_target: Option<String>,
    #[serde(skip)]
    love_catalog_documentation: Option<String>,
    pub completions: BTreeMap<String, Option<String>>,
    #[serde(
        rename = "completionMetadata",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub completion_metadata: BTreeMap<String, LuauCompletionFact>,
    #[serde(
        rename = "requireContext",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub require_context: Option<LuauRequireCompletionContext>,
    #[serde(
        rename = "memberContext",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub member_context: Option<LuauMemberCompletionContext>,
    #[serde(
        rename = "typeImportContext",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub type_import_context: Option<LuauTypeImportCompletionContext>,
    #[serde(
        rename = "valueImportContext",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub value_import_context: Option<LuauValueImportCompletionContext>,
    #[serde(skip)]
    pub usage_ranking_limited: bool,
    // The shared resolver may bound very broad path candidate lists.
    // This is a host-owned completion list fact, not native input data.
    #[serde(skip)]
    pub completion_incomplete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<LuauQueryDetails>,
    #[serde(
        rename = "schemaField",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub schema_field: Option<LuauSchemaField>,
}

impl LuauQueryResult {
    pub fn documentation(&self) -> Option<&str> {
        self.documentation
            .as_deref()
            .or_else(|| self.catalog_documentation())
    }

    pub fn catalog_documentation(&self) -> Option<&str> {
        self.builtin_documentation
            .and_then(LuauBuiltinDocumentation::markdown)
            .or(self.love_catalog_documentation.as_deref())
    }

    pub fn love_catalog_definition(&self) -> Option<(String, String, SourceSpan)> {
        crate::lua::love_catalog_definition(self.love_documentation_target.as_deref()?)
    }

    /// The source spelling and span are presentation provenance attached to
    /// the actual upstream type, never a reconstructed binding identity.
    pub fn authored_hover_label<'a>(&self, source: &'a str) -> Option<(&'a str, SourceSpan)> {
        let span = self.hover_selection?;
        if span.start.0 != span.end.0 || span.start >= span.end {
            return None;
        }
        let text = source
            .split('\n')
            .nth(span.start.0 as usize)?
            .get(span.start.1 as usize..span.end.1 as usize)?;
        let identifier = |name: &str| {
            let mut chars = name.chars();
            chars
                .next()
                .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
                && chars.all(|ch| ch == '_' || ch.is_alphanumeric())
        };
        let qualified = text
            .split_once('.')
            .is_some_and(|(namespace, name)| identifier(namespace) && identifier(name));
        if !identifier(text) && !qualified && !is_short_hover_string(text.as_bytes()) {
            return None;
        }
        Some((text, span.to_source_span(source)?))
    }

    /// Preserve the upstream semantic priority groups, then rank equally
    /// qualified candidates using the shared actual lexical usage score.
    pub fn ordered_completions(&self) -> Vec<(&String, &Option<String>)> {
        let mut items = self.completions.iter().collect::<Vec<_>>();
        items.sort_by_key(|(label, _)| {
            let fact = self.completion_metadata.get(*label);
            (
                fact.map_or(2, LuauCompletionFact::ranking_group),
                std::cmp::Reverse(fact.map_or(0, |fact| fact.usage_score)),
                fact.and_then(|fact| fact.local_binding_distance)
                    .unwrap_or(u32::MAX),
                *label,
            )
        });
        items
    }
}

fn is_short_hover_string(text: &[u8]) -> bool {
    let [quote @ (b'\'' | b'"'), content @ .., end] = text else {
        return false;
    };
    if quote != end {
        return false;
    }
    // This only validates the shape of the native parser's authored span.
    // The upstream AST supplies the actual literal and its checked type.
    let mut escaped = false;
    for &byte in content {
        if matches!(byte, b'\r' | b'\n' | b'\0') || (!escaped && byte == *quote) {
            return false;
        }
        escaped = !escaped && byte == b'\\';
    }
    !escaped
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauValueUse {
    pub name: String,
    #[serde(rename = "use")]
    pub use_span: LuauSpan,
    pub binding: LuauSpan,
    /// Uses inside erased typeof type syntax are not runtime reads.
    #[serde(rename = "typeOnly", default)]
    pub type_only: bool,
}

/// A lexical AST global reference. This is not proof that a dynamically
/// assigned global is the original host definition; lowering must distinguish
/// runtime binding/assignment semantics before injecting helpers.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauGlobalUse {
    pub name: String,
    #[serde(rename = "use")]
    pub use_span: LuauSpan,
    #[serde(rename = "typeOnly", default)]
    pub type_only: bool,
    /// Runtime global written by authored AST assignment syntax.
    #[serde(default)]
    pub write: bool,
}

/// Actual checked property identity of a stock-compatible game math helper.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauMathHelperUse {
    pub namespace: String,
    pub name: String,
    pub span: LuauSpan,
}

/// Upstream result type of a for-in expression pack, with the exact
/// authored expression range. Table/generalized iteration is not approved.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauIteratorUse {
    #[serde(rename = "use")]
    pub use_span: LuauSpan,
    pub qualified: bool,
    pub builtin: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauTypeUse {
    pub namespace: String,
    pub name: String,
    #[serde(rename = "use")]
    pub use_span: LuauSpan,
    /// None means upstream scope identity could not be determined safely.
    /// Consumers must not infer a declaration from namespace spelling alone.
    #[serde(default)]
    pub binding: Option<LuauSpan>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauImportBinding {
    pub name: String,
    pub binding: LuauSpan,
    pub statement: LuauSpan,
    #[serde(rename = "require")]
    pub require_span: LuauSpan,
    pub literal: String,
    pub target: PathBuf,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauMetrics {
    pub validated_modules: usize,
    pub projection_recomputed: bool,
    pub frontend_rebuilt: bool,
    pub dirty_modules: Vec<PathBuf>,
    pub checked_modules: Vec<PathBuf>,
    pub retained_modules: usize,
    /// An unchanged exact input generation reused the validated native
    /// snapshot; all requested upstream cursor operations still ran.
    #[serde(default)]
    pub prepared_snapshot_reused: bool,
    /// Root-free validated input may check a different entry without
    /// preparing the same source snapshot again.
    #[serde(default)]
    pub prepared_entry_changed: bool,
    /// Host resolved-input token reused the validated empty delta envelope.
    #[serde(skip_deserializing, default)]
    pub host_inputs_reused: bool,
    #[serde(default)]
    pub editor_signal_modules: Vec<PathBuf>,
    #[serde(default)]
    pub audio_graph_modules: Vec<PathBuf>,
    #[serde(default)]
    pub audio_graph_captured_modules: Vec<PathBuf>,
    #[serde(default)]
    pub pool_graph_modules: Vec<PathBuf>,
    #[serde(default)]
    pub pool_graph_captured_modules: Vec<PathBuf>,
    #[serde(default)]
    pub ecs_graph_modules: Vec<PathBuf>,
    #[serde(default)]
    pub ecs_graph_captured_modules: Vec<PathBuf>,
    #[serde(default)]
    pub pool_lifecycle_captured: bool,
    #[serde(default)]
    pub i18n_catalog_dirty_modules: Vec<PathBuf>,
    #[serde(default)]
    pub i18n_use_modules: Vec<PathBuf>,
    #[serde(default)]
    pub received_sources: usize,
    #[serde(default)]
    pub removed_sources: usize,
    #[serde(default)]
    pub received_edges: usize,
    #[serde(default)]
    pub received_bytes: usize,
}

/// An actual literal require site identified by the upstream parser. Resolving
/// its string to a canonical project module is exclusively a host responsibility.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauRequireSite {
    pub literal: String,
    pub span: LuauSpan,
    /// A direct require inside erased type expression syntax, not merely a
    /// binding whose later uses happen to reference only a type namespace.
    #[serde(rename = "typeOnly", default)]
    pub type_only: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauRequireScanStatus {
    Checked,
    SyntaxRejected,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauRequireScan {
    version: u32,
    pub status: LuauRequireScanStatus,
    pub requires: Vec<LuauRequireSite>,
    #[serde(default, rename = "recoveredRequires")]
    pub recovered_requires: Vec<LuauRequireSite>,
    #[serde(default, rename = "rawStringLiterals")]
    pub raw_string_literals: Vec<LuauShaderRawLiteral>,
    #[serde(rename = "requireWrite", default)]
    pub require_write: bool,
    #[serde(
        default,
        rename = "memberUses",
        with = "member_usage_details::serde_arc"
    )]
    pub member_uses: LuauMemberUses,
    #[serde(default, rename = "memberUsageLimited")]
    pub member_usage_limited: bool,
    /// Names in the authored module's return expression. These only select
    /// modules for checking in the retained frontend.
    #[serde(default, rename = "valueExportCandidates", with = "export_names_serde")]
    pub value_export_candidates: Arc<Vec<String>>,
    #[serde(default, rename = "valueExportCandidatesIncomplete")]
    pub value_export_candidates_incomplete: bool,
    #[serde(default)]
    pub diagnostics: Vec<LuauDiagnostic>,
    #[serde(default)]
    pub projection_diagnostics: Vec<LuauProjectionDiagnostic>,
    #[serde(default, with = "document_details::serde_symbols_arc")]
    pub symbols: LuauDocumentSymbols,
    #[serde(rename = "symbolsStatus", default)]
    pub symbols_status: Option<LuauSymbolsStatus>,
    #[serde(rename = "symbolsMessage", default)]
    pub symbols_message: Option<String>,
}

mod export_names_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub(super) fn serialize<S: Serializer>(
        names: &Arc<Vec<String>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        names.as_ref().serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Arc<Vec<String>>, D::Error> {
        Vec::<String>::deserialize(deserializer).map(Arc::new)
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LuauModuleEdge {
    pub importer: PathBuf,
    pub literal: String,
    pub target: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauRequireIssueKind {
    Missing,
    OutsideWorkspace,
    InvalidSpecifier,
    UnavailableHostModule,
    HostRuntimeKeyConflict { candidate: PathBuf },
    Ambiguous { candidates: Vec<PathBuf> },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauRequireIssue {
    pub importer: PathBuf,
    pub literal: String,
    pub span: LuauSpan,
    pub(crate) creation_target: Option<PathBuf>,
    pub kind: LuauRequireIssueKind,
}

/// Source identity for an immutable analysis outcome. Version includes VFS
/// lineage, so comparing a path's numeric revision alone is insufficient.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauSnapshotStamp {
    pub revision: u64,
    source_versions: Arc<BTreeMap<PathBuf, VfsSourceVersion>>,
}

impl LuauSnapshotStamp {
    pub fn source_version(&self, path: &Path) -> Option<VfsSourceVersion> {
        self.source_versions.get(path).copied()
    }

    pub fn source_versions(&self) -> &BTreeMap<PathBuf, VfsSourceVersion> {
        &self.source_versions
    }

    pub fn matches(&self, revision: u64, snapshot: &VfsSnapshot) -> bool {
        revision == self.revision
            && self
                .source_versions
                .iter()
                .all(|(path, version)| snapshot.source_version(path) == Some(*version))
    }
}

/// Source-backed evidence for a domain relationship that the qualified
/// implementation cannot yet type. This is an explicit non-success outcome,
/// not an authored-program type error or a permissive inference fallback.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauUnqualifiedDomain {
    pub bus: String,
    pub event: String,
    pub module: PathBuf,
    pub span: LuauSpan,
    pub reason: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireDomainProjectionStats {
    #[serde(default)]
    unqualified_events: Vec<LuauUnqualifiedDomain>,
}

/// This owns only extracted facts, never references into upstream arenas or a
/// general-purpose JSON object. Keeping a prior result is safe across edits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauAnalysis {
    pub stamp: LuauSnapshotStamp,
    pub entry: PathBuf,
    pub entry_role: LuauAnalysisSourceRole,
    pub status: LuauStatus,
    pub accepted_revision: Option<u64>,
    pub diagnostics: Vec<LuauDiagnostic>,
    pub projection_diagnostics: Vec<LuauProjectionDiagnostic>,
    pub queries: Vec<LuauQueryResult>,
    /// False only for an explicitly requested minimal editor result, or
    /// when analysis did not return a checked entry. Never lowering facts.
    pub usage_facts_included: bool,
    pub value_uses: Vec<LuauValueUse>,
    pub global_uses: Vec<LuauGlobalUse>,
    pub math_helpers: Vec<LuauMathHelperUse>,
    /// Exact optional stock Vec2 source-backed optimization recipes.
    pub vector_fusions: LuauVectorFusions,
    /// Actual authored global writes across the admitted source snapshot,
    /// cached by exact source text during native preflight.
    pub project_global_writes: BTreeSet<String>,
    /// Built-in helper names that the project's own sources, not its tests,
    /// define as globals. They are dynamic project values in every file.
    pub project_owned_helpers: BTreeSet<String>,
    /// Lexer-owned authored line comments potentially containing directives.
    pub inline_ignore_comments: BTreeMap<PathBuf, Vec<LuauSpan>>,
    pub asset_loaders: Vec<super::super::luau_assets::LuauAssetLoaderFact>,
    pub asset_project_loaders:
        BTreeMap<PathBuf, Vec<super::super::luau_assets::LuauAssetLoaderFact>>,
    /// All actual asset candidate modules are current in the retained checker.
    pub asset_project_complete: bool,
    /// Full static coverage additionally excludes incomplete/projected bodies.
    pub asset_project_coverage_complete: bool,
    pub shader_sends: Vec<LuauShaderSendFact>,
    pub shader_loaders: Vec<LuauShaderLoaderFact>,
    /// Current facts of clean, retained authored modules on diagnostic
    /// requests. Never triggers a further semantic check.
    pub shader_project_loaders: BTreeMap<PathBuf, Vec<LuauShaderLoaderFact>>,
    pub signal_catalog: super::super::luau_signal::LuauSignalCatalog,
    /// Source-static Workbench facts returned only on explicit graph queries.
    pub audio_graph: crate::AudioGraph,
    pub object_pool_graph: crate::ObjectPoolGraph,
    pub ecs_graph: crate::EcsGraph,
    pub i18n_uses: BTreeMap<PathBuf, Vec<super::super::luau_i18n::LuauI18nUse>>,
    /// Checked, source-ordered Sprite construction sites in this entry.
    pub sprite_constructions: Vec<LuauSpriteConstruction>,
    /// Source-owned static geometry for the checked entry (diagnostic/preview requests).
    pub sprite_previews: Vec<LuauSpritePreviewFact>,
    /// Static native domain previews, captured only on explicit inspect.
    pub game_inspections: LuauGameInspections,
    pub iterator_uses: Vec<LuauIteratorUse>,
    pub type_uses: Vec<LuauTypeUse>,
    pub import_bindings: Vec<LuauImportBinding>,
    pub imports: BTreeMap<String, PathBuf>,
    pub unresolved_requires: Vec<LuauRequireIssue>,
    pub unqualified_domains: Vec<LuauUnqualifiedDomain>,
    pub metrics: Option<LuauMetrics>,
}

impl LuauAnalysis {
    pub fn revision(&self) -> u64 {
        self.stamp.revision
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireAnalysis {
    version: u32,
    revision: u64,
    accepted_revision: Option<u64>,
    status: LuauStatus,
    #[serde(default)]
    diagnostics: Vec<LuauDiagnostic>,
    #[serde(default)]
    stock_string_calls: Vec<stock_string_details::Call>,
    #[serde(default)]
    stock_string_severity: LuauDiagnosticSeverity,
    #[serde(default)]
    stock_global_writes: Vec<stock_global_details::Write>,
    #[serde(default)]
    stock_builtin_write_severity: Option<LuauDiagnosticSeverity>,
    #[serde(default)]
    queries: Vec<LuauQueryResult>,
    #[serde(default = "included_by_default")]
    usage_facts_included: bool,
    #[serde(default)]
    value_uses: Vec<LuauValueUse>,
    #[serde(default)]
    global_uses: Vec<LuauGlobalUse>,
    #[serde(default)]
    math_helpers: Vec<LuauMathHelperUse>,
    #[serde(default)]
    vector_fusions: LuauVectorFusions,
    #[serde(default)]
    project_global_writes: BTreeSet<String>,
    #[serde(default)]
    project_owned_helpers: BTreeSet<String>,
    #[serde(default)]
    inline_ignore_comments: BTreeMap<PathBuf, Vec<LuauSpan>>,
    #[serde(default)]
    asset_loaders: Vec<super::super::luau_assets::LuauAssetLoaderFact>,
    #[serde(default)]
    asset_project_loaders: BTreeMap<PathBuf, Vec<super::super::luau_assets::LuauAssetLoaderFact>>,
    #[serde(default)]
    asset_project_complete: bool,
    #[serde(default)]
    asset_project_coverage_complete: bool,
    #[serde(default)]
    shader_sends: Vec<LuauShaderSendFact>,
    #[serde(default)]
    shader_loaders: Vec<LuauShaderLoaderFact>,
    #[serde(default)]
    shader_project_loaders: BTreeMap<PathBuf, Vec<LuauShaderLoaderFact>>,
    #[serde(default)]
    signal_events: Vec<super::super::luau_signal::LuauSignalEventFact>,
    #[serde(default)]
    signal_slots: Vec<super::super::luau_signal::LuauSignalSlotFact>,
    #[serde(default)]
    audio_graphs: BTreeMap<PathBuf, Vec<super::super::luau_audio::LuauAudioSystemFact>>,
    #[serde(default)]
    pool_graphs: BTreeMap<PathBuf, super::super::luau_game_graph::LuauPoolGraphFacts>,
    #[serde(default)]
    ecs_graphs: BTreeMap<PathBuf, super::super::luau_game_graph::LuauEcsGraphFacts>,
    #[serde(default)]
    i18n_uses: BTreeMap<PathBuf, Vec<super::super::luau_i18n::LuauI18nUse>>,
    #[serde(default)]
    sprite_constructions: Vec<LuauSpriteConstruction>,
    #[serde(default)]
    sprite_previews: Vec<LuauSpritePreviewFact>,
    #[serde(default)]
    game_inspections: LuauGameInspections,
    #[serde(default)]
    iterator_uses: Vec<LuauIteratorUse>,
    #[serde(default)]
    type_uses: Vec<LuauTypeUse>,
    #[serde(default)]
    import_bindings: Vec<LuauImportBinding>,
    #[serde(default)]
    imports: BTreeMap<String, PathBuf>,
    metrics: Option<LuauMetrics>,
    #[serde(default)]
    domain_projection_stats: WireDomainProjectionStats,
    message: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LuauStrictness {
    #[default]
    Strict,
    Nonstrict,
    Nocheck,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauConfigStatus {
    Checked,
    ConfigRejected,
}

/// Pure upstream .luaurc metadata parse. Paths stay relative to the config
/// file; the shared project resolver applies workspace confinement and aliases.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauConfig {
    version: u32,
    pub status: LuauConfigStatus,
    pub aliases: BTreeMap<String, String>,
    pub alias_original_case: BTreeMap<String, String>,
    pub mode: Option<LuauStrictness>,
    #[serde(default)]
    pub errors: Vec<String>,
    pub unsupported_settings: Vec<String>,
    #[serde(default)]
    pub policy: LuauDiagnosticPolicyPatch,
}

/// An explicitly authored .luaurc layer, decoded by the pinned upstream
/// parser rather than by a parallel implementation of Luau lint settings.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LuauDiagnosticPolicyPatch {
    pub enabled_set: u64,
    pub enabled_clear: u64,
    pub fatal_set: u64,
    pub fatal_clear: u64,
    pub lint_errors: Option<bool>,
    pub type_errors: Option<bool>,
    pub globals: Vec<String>,
}

/// Exact inherited checking/lint policy, separate from host definitions.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauDiagnosticPolicy {
    pub enabled: u64,
    pub fatal: u64,
    pub lint_errors: bool,
    pub type_errors: bool,
    pub globals: BTreeSet<String>,
    pub love_callback_order: bool,
    pub document_guidance: bool,
    pub unused_type_aliases: bool,
    pub unscoped_global_writes: bool,
    pub preferred_module_shadows: bool,
    pub self_assignments: bool,
    #[serde(skip)]
    pub duplicate_parameters_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jit_hints: Option<LuauJitHints>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_lints: Option<LuauSourceLintOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignment_lints: Option<LuauAssignmentLintSelection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauJitHints {
    pub table_shape_drift: bool,
    pub hot_loop_hints: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSourceLintOptions {
    pub max_cyclomatic_complexity: usize,
    pub divide_by_zero: bool,
    pub almost_swapped: bool,
    pub mixed_tables: bool,
    pub uncalled_local_functions: bool,
    pub unused_assignments: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauAssignmentLintSelection {
    Assignments,
    Declarations,
}

impl Default for LuauDiagnosticPolicy {
    fn default() -> Self {
        Self {
            enabled: 0,
            fatal: 0,
            lint_errors: false,
            type_errors: true,
            globals: BTreeSet::new(),
            love_callback_order: false,
            document_guidance: false,
            unused_type_aliases: false,
            unscoped_global_writes: false,
            preferred_module_shadows: false,
            self_assignments: false,
            duplicate_parameters_only: false,
            jit_hints: None,
            source_lints: None,
            assignment_lints: None,
        }
    }
}

impl LuauDiagnosticPolicy {
    const LOCAL_SHADOW: u64 = 1 << 4;
    pub(crate) const DUPLICATE_LOCAL: u64 = 1 << 17;

    pub fn apply(&mut self, patch: &LuauDiagnosticPolicyPatch) {
        self.enabled = (self.enabled | patch.enabled_set) & !patch.enabled_clear;
        self.fatal = (self.fatal | patch.fatal_set) & !patch.fatal_clear;
        self.lint_errors = patch.lint_errors.unwrap_or(self.lint_errors);
        self.type_errors = patch.type_errors.unwrap_or(self.type_errors);
        self.globals.extend(patch.globals.iter().cloned());
        if patch.enabled_clear & Self::LOCAL_SHADOW != 0 {
            self.preferred_module_shadows = false;
        } else if patch.enabled_set & Self::LOCAL_SHADOW != 0 {
            self.preferred_module_shadows = true;
        }
        if patch.enabled_set & Self::DUPLICATE_LOCAL != 0 {
            self.duplicate_parameters_only = false;
        }
    }
}

pub fn parse_config(source: &str) -> Result<LuauConfig, LuauError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(invalid("config exceeds 1 MiB"));
    }
    let ptr = unsafe { tua_luau_parse_config(source.as_ptr().cast(), source.len()) };
    let result: LuauConfig = decode_response(ptr)?;
    if result.version != VERSION {
        return Err(transport("config response version mismatch"));
    }
    Ok(result)
}

/// Domain hooks are selected by trusted Tua code, not arbitrary user plug-ins.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LuauNativeDomain {
    Ecs,
    Store,
    Love,
    #[serde(rename = "love-config")]
    LoveConfig,
    Game,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub enum LuauDomainProjection {
    #[default]
    #[serde(rename = "")]
    None,
    #[serde(rename = "signals-index")]
    SignalsIndex,
}

/// A scoped test host environment, not production globals. The caller
/// supplies exact admitted test module identities and trusted catalog text.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauBustedEnvironment {
    pub modules: BTreeSet<PathBuf>,
    pub definitions: String,
}

/// Measured target availability and trusted, generated augmentation aliases.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauHostEnvironment {
    pub globals: BTreeSet<String>,
    pub members: BTreeMap<String, BTreeSet<String>>,
    pub preferred_game_modules: BTreeSet<String>,
    /// Implicit module globals whose runtime is provided by this project.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub runtime_replacements: BTreeMap<String, PathBuf>,
    /// Helper names that a project global of the same name replaces.
    pub builtin_helpers: BTreeSet<String>,
    pub unavailable_globals: BTreeSet<String>,
    pub augmentations: BTreeMap<String, String>,
    pub fresh_table_alias: Option<String>,
    pub test_environment: Option<LuauBustedEnvironment>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuauSettings {
    pub strictness: LuauStrictness,
    pub module_strictness: BTreeMap<PathBuf, LuauStrictness>,
    pub diagnostic_policy: LuauDiagnosticPolicy,
    pub module_diagnostic_policies: BTreeMap<PathBuf, LuauDiagnosticPolicy>,
    pub native_domains: BTreeSet<LuauNativeDomain>,
    pub domain_projection: LuauDomainProjection,
    pub host_environment: Option<LuauHostEnvironment>,
    /// Admitted ordinary Lua authored only in otherwise excluded output
    /// roots. Runtime target capabilities are required when such a module
    /// is the requested entry or is reachable from it.
    #[doc(hidden)]
    pub runtime_output_modules: BTreeSet<PathBuf>,
    /// Statically resolved calls to authored runtime modules. A declaration
    /// interface alone cannot qualify a discarded stock loader result.
    #[doc(hidden)]
    pub runtime_require_edges: Arc<BTreeSet<(PathBuf, String)>>,
    /// Independently revisioned asset metadata; does not rebuild the upstream
    /// Frontend on uniform/include edits.
    pub shader_assets: Option<Arc<LuauShaderAssets>>,
    /// Independently revisioned literal localization contracts.
    pub i18n_catalog: Option<Arc<super::super::luau_i18n::LuauI18nWire>>,
    /// Source-local compatibility annotations, transmitted only with a changed module.
    #[doc(hidden)]
    pub generated_data: Arc<super::super::luau_luacats::GeneratedDataAnnotations>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauQuery {
    pub id: String,
    pub position: SourcePosition,
    pub complete: bool,
    /// More expensive source-aware editor operations run only when requested.
    pub operation: Option<LuauEditorOperation>,
    pub options: Option<LuauEditorOptions>,
}

impl LuauQuery {
    /// These native operations do not consume entry-wide occurrence/erasure
    /// facts. Domain cursor, loader and checked type details still return.
    pub fn supports_minimal_response(&self) -> bool {
        matches!(
            self.operation,
            None | Some(
                LuauEditorOperation::Definition
                    | LuauEditorOperation::TypeDefinition
                    | LuauEditorOperation::Signature
                    | LuauEditorOperation::DocumentSymbols
                    | LuauEditorOperation::FoldingRanges
                    | LuauEditorOperation::SelectionRange
                    | LuauEditorOperation::InlayHints
            )
        )
    }
}

/// Trusted built-in module interface, separate from the authored VFS. No
/// filesystem lookup or user module code is involved in its generation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauHostModuleSource {
    pub module: PathBuf,
    pub analysis_source: Arc<str>,
}

const HOST_MODULE_PREFIX: &str = "@tua-host-modules";

/// Shared core supplies the complete classified/resolved inputs once per
/// revision. Only changed source bytes and changed edges cross the native ABI.
pub struct LuauProjectInput<'a> {
    pub revision: u64,
    pub snapshot: &'a VfsSnapshot,
    pub source_paths: &'a [PathBuf],
    pub source_overrides: &'a [LuauAnalysisSourceOverride],
    pub host_modules: &'a [LuauHostModuleSource],
    pub allow_incomplete: bool,
    pub edges: &'a [LuauModuleEdge],
    pub unresolved_requires: &'a [LuauRequireIssue],
    pub definitions: &'a str,
    pub settings: &'a LuauSettings,
    pub entry: &'a Path,
    pub queries: &'a [LuauQuery],
}

#[derive(Debug)]
struct Committed {
    stamp: LuauSnapshotStamp,
    source_identity: Arc<BTreeMap<PathBuf, VfsSourceVersion>>,
    lineage: VfsLineageId,
    modules: BTreeMap<PathBuf, AnalysisModule>,
    max_analysis_version: u64,
    edges: BTreeMap<(PathBuf, String), PathBuf>,
    definitions: Arc<str>,
    settings: LuauSettings,
}

/// The wire version belongs to exact analysis content, not the raw VFS
/// revision. Projecting the same authored source under a changed declaration
/// context can change native content; a provenance-only move need not.
#[derive(Clone, Debug, Eq, PartialEq)]
struct AnalysisModule {
    source_version: Option<VfsSourceVersion>,
    host_source: Option<Arc<str>>,
    analysis_version: u64,
    projection: Option<LuauAnalysisSourceOverride>,
    associated_lua: bool,
}

impl AnalysisModule {
    fn role(&self) -> LuauAnalysisSourceRole {
        if self.host_source.is_some() {
            LuauAnalysisSourceRole::HostInterface
        } else if let Some(projection) = &self.projection {
            projection.role
        } else {
            LuauAnalysisSourceRole::Authored
        }
    }

    fn text<'a>(&'a self, snapshot: &'a VfsSnapshot, path: &Path) -> Option<&'a str> {
        self.host_source
            .as_deref()
            .or_else(|| {
                self.projection
                    .as_ref()
                    .map(|projection| projection.analysis_source.as_ref())
            })
            .or_else(|| snapshot.source(path))
    }
}

#[derive(Serialize)]
struct WireSource<'a> {
    version: u64,
    role: LuauAnalysisSourceRole,
    text: &'a str,
    #[serde(rename = "associatedLua", skip_serializing_if = "Option::is_none")]
    associated_lua: Option<bool>,
    #[serde(
        rename = "generatedDataInsertions",
        skip_serializing_if = "slice_is_empty"
    )]
    generated_data: &'a [super::super::luau_luacats::LuauGeneratedDataInsertion],
}

fn slice_is_empty<T>(items: &&[T]) -> bool {
    items.is_empty()
}

#[derive(Serialize)]
struct WireEdge<'a> {
    from: &'a Path,
    literal: &'a str,
    to: Option<&'a Path>,
    #[serde(rename = "executesRuntime", skip_serializing_if = "Option::is_none")]
    executes_runtime: Option<bool>,
}

#[derive(Serialize)]
struct WireQuery<'a> {
    id: &'a str,
    line: u32,
    column: u32,
    complete: bool,
    #[serde(rename = "luaDocTypePrefix", skip_serializing_if = "Option::is_none")]
    lua_doc_type_prefix: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operation: Option<LuauEditorOperation>,
    #[serde(rename = "includeDeclaration", skip_serializing_if = "Option::is_none")]
    include_declaration: Option<bool>,
    #[serde(rename = "newName", skip_serializing_if = "Option::is_none")]
    new_name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    range: Option<LuauSpan>,
    #[serde(rename = "importCandidates", skip_serializing_if = "Option::is_none")]
    import_candidates: Option<&'a [LuauImportCandidate]>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireDelta<'a> {
    version: u32,
    revision: u64,
    base_revision: Option<u64>,
    entry: &'a Path,
    allow_incomplete: bool,
    #[serde(skip_serializing_if = "included_by_default_ref")]
    include_usage_facts: bool,
    source_changes: BTreeMap<&'a Path, WireSource<'a>>,
    removed_sources: Vec<&'a Path>,
    edge_changes: Vec<WireEdge<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    definitions: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strictness: Option<LuauStrictness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module_strictness: Option<BTreeMap<&'a Path, &'a LuauStrictness>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic_policy: Option<&'a LuauDiagnosticPolicy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module_diagnostic_policies: Option<BTreeMap<&'a Path, &'a LuauDiagnosticPolicy>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    native_domains: Option<&'a BTreeSet<LuauNativeDomain>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    domain_projection: Option<LuauDomainProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    host_environment: Option<&'a Option<LuauHostEnvironment>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    runtime_output_modules: Option<&'a BTreeSet<PathBuf>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shader_assets: Option<Option<&'a LuauShaderAssets>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    i18n_catalog: Option<Option<&'a super::super::luau_i18n::LuauI18nWire>>,
    queries: Vec<WireQuery<'a>>,
}

#[derive(Debug)]
struct ScanCacheEntry {
    version: VfsSourceVersion,
    projection: Option<LuauAnalysisSourceOverride>,
    scan: LuauRequireScan,
    symbol_cache_weight: usize,
    member_cache_weight: usize,
    // Distinguish native per-source limits from retained cache pressure.
    member_cache_omitted: bool,
}

/// A persistent native frontend for exactly one current VFS lineage. Owners
/// serialize calls; an older retained snapshot cannot overwrite a newer one.
#[derive(Debug, Default)]
pub struct LuauSession {
    native: NativeSession,
    committed: Option<Arc<Committed>>,
    committed_identity: Option<Arc<()>>,
    require_cache: BTreeMap<PathBuf, ScanCacheEntry>,
    authored_syntax: Option<(PathBuf, VfsSourceVersion, LuauRequireScanStatus)>,
}

impl LuauSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn cached_authored_member_uses(
        &self,
        path: &Path,
        version: VfsSourceVersion,
    ) -> Option<LuauMemberUses> {
        let cached = self.require_cache.get(path)?;
        (cached.version == version
            && cached.projection.is_none()
            && cached.scan.status == LuauRequireScanStatus::Checked
            && !cached.scan.member_usage_limited)
            .then(|| Arc::clone(&cached.scan.member_uses))
    }

    /// Drop native arenas and accepted delta baseline. A subsequent call
    /// reconstructs them from the next immutable input snapshot.
    pub fn reset(&mut self) {
        self.native = NativeSession::default();
        self.committed = None;
        self.committed_identity = None;
        self.require_cache.clear();
        self.authored_syntax = None;
    }

    /// Determine whether one authored source can use the upstream AST
    /// without replacing the retained project-wide require inventory.
    pub(crate) fn authored_syntax_status(
        &mut self,
        snapshot: &VfsSnapshot,
        path: &Path,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauRequireScanStatus, LuauError> {
        check_cancelled(cancellation)?;
        let version = snapshot
            .source_version(path)
            .ok_or_else(|| invalid("missing authored syntax source"))?;
        if let Some(cached) = self
            .require_cache
            .get(path)
            .filter(|entry| entry.version == version && entry.projection.is_none())
        {
            return Ok(cached.scan.status);
        }
        if let Some((previous_path, previous_version, status)) = &self.authored_syntax {
            if previous_path == path && *previous_version == version {
                return Ok(*status);
            }
        }
        let source = snapshot
            .source(path)
            .ok_or_else(|| invalid("missing authored syntax source"))?;
        let status = scan_authored_syntax(source)?;
        check_cancelled(cancellation)?;
        self.authored_syntax = Some((path.to_path_buf(), version, status));
        Ok(status)
    }

    /// Parse changed source versions once, using only upstream Luau's AST.
    /// Record unresolved literals even when they are not a recognized require
    /// path. Native scanning never reads disk or invokes runtime code.
    pub fn require_sites(
        &mut self,
        snapshot: &VfsSnapshot,
        paths: &[PathBuf],
        cancellation: Option<&LuauCancellation>,
    ) -> Result<BTreeMap<PathBuf, LuauRequireScan>, LuauError> {
        self.require_sites_with_overrides(snapshot, paths, &[], cancellation)
    }

    pub fn require_sites_with_overrides(
        &mut self,
        snapshot: &VfsSnapshot,
        paths: &[PathBuf],
        overrides: &[LuauAnalysisSourceOverride],
        cancellation: Option<&LuauCancellation>,
    ) -> Result<BTreeMap<PathBuf, LuauRequireScan>, LuauError> {
        check_cancelled(cancellation)?;
        let versions = source_versions(snapshot, paths)?;
        let projections = checked_overrides(snapshot, &versions, overrides)?;
        let mut released_member_bytes = false;
        self.require_cache.retain(|path, entry| {
            let unchanged = versions.get(path) == Some(&entry.version)
                && projections.get(path).copied() == entry.projection.as_ref();
            released_member_bytes |= !unchanged && entry.member_cache_weight > 0;
            unchanged
        });
        if released_member_bytes {
            // Retry only capacity-omitted rows when a formerly retained source
            // changes or leaves the inventory. Warm requests and native
            // per-source limits never repeatedly scan identical input.
            self.require_cache
                .retain(|_, entry| !entry.member_cache_omitted);
        }
        let mut result = BTreeMap::new();
        let mut sites = 0usize;
        // The AST outline shares the incrementally retained lexical scan,
        // but must not turn that cache into an unbounded document database.
        const MAX_SYMBOL_CACHE_BYTES: usize = 16 * 1024 * 1024;
        let mut retained_symbol_bytes = self
            .require_cache
            .values()
            .map(|entry| entry.symbol_cache_weight)
            .sum::<usize>();
        let mut retained_member_bytes = self
            .require_cache
            .values()
            .map(|entry| entry.member_cache_weight)
            .sum::<usize>();
        for (path, version) in versions {
            check_cancelled(cancellation)?;
            if !self.require_cache.contains_key(&path) {
                let projection = projections.get(&path).copied();
                let source = projection
                    .map(|projection| projection.analysis_source.as_ref())
                    .or_else(|| snapshot.source(&path))
                    .ok_or_else(|| invalid("missing source"))?;
                let ptr = unsafe { tua_luau_scan_requires(source.as_ptr().cast(), source.len()) };
                let mut scan: LuauRequireScan = decode_response(ptr)?;
                if scan.version != VERSION {
                    return Err(transport("require scan response version mismatch"));
                }
                document_details::validate_scan_symbols(
                    &scan.symbols,
                    scan.symbols_status,
                    scan.symbols_message.as_deref(),
                    source,
                )?;
                query_details::validate_value_export_candidates(&scan.value_export_candidates)?;
                for diagnostic in &mut scan.diagnostics {
                    diagnostic.module = path.clone();
                }
                let lines = AuthoredLines::new(source);
                member_usage_details::validate_member_uses(
                    &scan.member_uses,
                    scan.member_usage_limited,
                    &lines,
                )?;
                if scan.requires.iter().any(|site| !lines.contains(site.span)) {
                    return Err(transport("require scan returned an invalid analysis span"));
                }
                scan.recovered_requires
                    .retain(|site| lines.contains(site.span));
                if scan.raw_string_literals.len() > MAX_EDGES
                    || scan.raw_string_literals.iter().any(|literal| {
                        literal.literal.len() > MAX_SOURCE_BYTES || !lines.contains(literal.span)
                    })
                {
                    return Err(transport(
                        "raw string scan returned an invalid authored fact",
                    ));
                }
                if let Some(projection) = projection {
                    scan.raw_string_literals.clear();
                    // Interface glue is not authored usage evidence.
                    scan.member_uses = Arc::new(Vec::new());
                    scan.member_usage_limited = false;
                    scan.value_export_candidates = Arc::default();
                    scan.value_export_candidates_incomplete = false;
                    if projection.role == LuauAnalysisSourceRole::LuaCatsInterface {
                        projection.map_interface_requires(snapshot, &mut scan.requires)?;
                        scan.recovered_requires.clear();
                    }
                    if projection.role == LuauAnalysisSourceRole::DialogueInterface {
                        for site in scan.requires.iter_mut().chain(&mut scan.recovered_requires) {
                            site.span = projection
                                .map_generated_span(snapshot, site.span)
                                .ok_or_else(|| invalid("dialogue import has no authored origin"))?;
                        }
                        // The generated local bindings are not authored symbols.
                        scan.symbols = Arc::new(Vec::new());
                        scan.symbols_status = None;
                        scan.symbols_message = None;
                    }
                    scan.projection_diagnostics = remap_diagnostics(
                        snapshot,
                        std::slice::from_ref(projection),
                        &mut scan.diagnostics,
                    );
                }
                let mut symbol_cache_weight = document_details::symbol_cache_weight(&scan.symbols);
                if retained_symbol_bytes.saturating_add(symbol_cache_weight)
                    > MAX_SYMBOL_CACHE_BYTES
                {
                    // Type checking and require discovery remain available.
                    // Workspace symbol requests explicitly report this limit.
                    scan.symbols = Arc::new(Vec::new());
                    scan.symbols_status = Some(LuauSymbolsStatus::Unqualified);
                    scan.symbols_message =
                        Some("Workspace symbol cache exceeds the 16 MiB bound".into());
                    symbol_cache_weight = 0;
                }
                let export_name_bytes = scan
                    .value_export_candidates
                    .iter()
                    .map(|name| std::mem::size_of::<String>() + name.len())
                    .sum::<usize>();
                if retained_symbol_bytes
                    .saturating_add(symbol_cache_weight)
                    .saturating_add(export_name_bytes)
                    > MAX_SYMBOL_CACHE_BYTES
                {
                    scan.value_export_candidates = Arc::default();
                    scan.value_export_candidates_incomplete = true;
                } else {
                    symbol_cache_weight += export_name_bytes;
                }
                retained_symbol_bytes += symbol_cache_weight;
                let mut member_cache_weight =
                    member_usage_details::member_cache_weight(&scan.member_uses);
                let member_cache_omitted = retained_member_bytes
                    .saturating_add(member_cache_weight)
                    > member_usage_details::MAX_MEMBER_CACHE_BYTES;
                if member_cache_omitted {
                    scan.member_uses = Arc::new(Vec::new());
                    scan.member_usage_limited = true;
                    member_cache_weight = 0;
                }
                retained_member_bytes += member_cache_weight;
                self.require_cache.insert(
                    path.clone(),
                    ScanCacheEntry {
                        version,
                        projection: projection.cloned(),
                        scan,
                        symbol_cache_weight,
                        member_cache_weight,
                        member_cache_omitted,
                    },
                );
            }
            let scan = self.require_cache[&path].scan.clone();
            sites = sites.saturating_add(scan.requires.len());
            if sites > MAX_EDGES {
                self.require_cache.clear();
                return Err(invalid("literal require site count exceeds 131072"));
            }
            result.insert(path, scan);
        }
        check_cancelled(cancellation)?;
        Ok(result)
    }

    pub fn analyze(
        &mut self,
        input: LuauProjectInput<'_>,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauAnalysis, LuauError> {
        self.analyze_impl(input, None, true, cancellation)
    }

    /// Only ProjectSession's already qualified revision-owned inputs possess
    /// this identity. The public low-level ABI retains full conflict checks
    /// and callers cannot assert a fast path using a raw revision number.
    pub(crate) fn analyze_resolved(
        &mut self,
        input: LuauProjectInput<'_>,
        identity: &Arc<()>,
        include_usage_facts: bool,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauAnalysis, LuauError> {
        self.analyze_impl(input, Some(identity), include_usage_facts, cancellation)
    }

    fn analyze_impl(
        &mut self,
        input: LuauProjectInput<'_>,
        identity: Option<&Arc<()>>,
        include_usage_facts: bool,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauAnalysis, LuauError> {
        check_cancelled(cancellation)?;
        if !include_usage_facts
            && (!input.allow_incomplete
                || input.queries.is_empty()
                || !input
                    .queries
                    .iter()
                    .all(LuauQuery::supports_minimal_response))
        {
            return Err(invalid(
                "Minimal cursor response is not qualified for this request",
            ));
        }
        if let Some(old) = &self.committed {
            if input
                .snapshot
                .source_version(input.entry)
                .is_some_and(|version| version.lineage() == old.lineage)
                && input.revision < old.stamp.revision
            {
                return Err(LuauError::Stale {
                    revision: input.revision,
                    accepted_revision: old.stamp.revision,
                });
            }
        }
        let reused = identity
            .zip(self.committed_identity.as_ref())
            .is_some_and(|(next, old)| Arc::ptr_eq(next, old))
            && self.committed.as_ref().is_some_and(|old| {
                old.stamp.revision == input.revision
                    && Arc::ptr_eq(&old.source_identity, input.snapshot.source_identity())
            });
        let next = if reused {
            Arc::clone(self.committed.as_ref().expect("qualified retained inputs"))
        } else {
            Arc::new(prepare_inputs(&input, self.committed.as_deref())?)
        };
        let (entry_path, entry_module) = next
            .modules
            .get_key_value(input.entry)
            .filter(|(_, module)| module.role() != LuauAnalysisSourceRole::HostInterface)
            .ok_or_else(|| invalid("unclassified entry"))?;
        // Rust paths accept equivalent separators, while native module IDs
        // compare bytes. Send the same spelling as the snapshot's source key.
        let input = LuauProjectInput {
            entry: entry_path,
            ..input
        };
        validate_query_admission(&input, entry_module.projection.is_some())?;
        if let Some(old) = &self.committed {
            if old.lineage != next.lineage {
                // Independent VFS instances must not share native cached facts
                // even if they happen to use identical paths and versions.
                self.reset();
            } else if input.revision < old.stamp.revision {
                return Err(LuauError::Stale {
                    revision: input.revision,
                    accepted_revision: old.stamp.revision,
                });
            } else if input.revision == old.stamp.revision
                && !reused
                && (old.stamp != next.stamp
                    || old.modules != next.modules
                    || old.edges != next.edges
                    || old.definitions != next.definitions
                    || old.settings != next.settings)
            {
                return Err(LuauError::Conflict {
                    revision: input.revision,
                });
            }
        }
        check_cancelled(cancellation)?;
        let request = make_delta(
            &input,
            self.committed.as_deref(),
            &next,
            reused,
            include_usage_facts,
        )?;
        let request = serde_json::to_vec(&request).map_err(|error| transport(error.to_string()))?;
        if request.len() > MAX_DELTA_BYTES {
            return Err(invalid("serialized source delta exceeds 32 MiB"));
        }
        let local_cancel;
        let cancellation = if let Some(cancellation) = cancellation {
            cancellation
        } else {
            local_cancel = LuauCancellation::new()?;
            &local_cancel
        };
        let handle = self.native.handle().map_err(transport)?;
        let ptr = unsafe {
            tua_luau_session_apply(
                handle.as_ptr(),
                request.as_ptr().cast(),
                request.len(),
                cancellation.0.native.0.as_ptr(),
            )
        };
        let mut result: WireAnalysis = match decode_response(ptr) {
            Ok(result) => result,
            Err(error) => {
                self.reset();
                return Err(error);
            }
        };
        let prior_revision = self.committed.as_ref().map(|old| old.stamp.revision);
        if result.version != VERSION || result.revision != input.revision {
            self.reset();
            return Err(transport("semantic response revision/version mismatch"));
        }
        if result.status == LuauStatus::AdapterError {
            self.reset();
            return Err(transport(
                result
                    .message
                    .unwrap_or_else(|| "adapter failed".to_owned()),
            ));
        }
        if !matches!(
            result.status,
            LuauStatus::Cancelled | LuauStatus::Stale | LuauStatus::Conflict
        ) && result.accepted_revision != Some(input.revision)
        {
            self.reset();
            return Err(transport("native did not accept analyzed source revision"));
        }
        let stamp = next.stamp.clone();
        let entry_role = next.modules[input.entry].role();
        if result.accepted_revision == Some(input.revision) {
            self.committed = Some(Arc::clone(&next));
            self.committed_identity = identity.cloned();
        } else if result.accepted_revision != prior_revision {
            self.reset();
            return Err(transport("native accepted an unexpected base revision"));
        }
        if result.status == LuauStatus::Stale {
            self.reset();
            return Err(transport(
                "native and host disagree on current source revision",
            ));
        }
        if result.status == LuauStatus::Conflict {
            self.reset();
            return Err(transport("native rejected same-revision empty delta"));
        }
        // A user may cancel after the solver returns but before the Rust caller
        // receives its response. Never publish completed facts for that request.
        if cancellation.is_cancelled() || result.status == LuauStatus::Cancelled {
            return Err(LuauError::Cancelled);
        }

        if result.status == LuauStatus::Checked
            && (result.usage_facts_included != include_usage_facts
                || (!include_usage_facts
                    && (!result.value_uses.is_empty()
                        || !result.type_uses.is_empty()
                        || !result.global_uses.is_empty()
                        || !result.import_bindings.is_empty()
                        || !result.iterator_uses.is_empty()
                        || !result.imports.is_empty())))
        {
            self.reset();
            return Err(transport(
                "Native cursor response did not honor requested usage fact shape",
            ));
        }

        // Never publish generated stub uses as authored runtime/erasure facts.
        // M2 qualifies imported interfaces; editor queries inside generated
        // bodies require source-backed query mapping and native navigation.
        if entry_role != LuauAnalysisSourceRole::Authored {
            result.imports.clear();
            result.import_bindings.clear();
            result.value_uses.clear();
            result.global_uses.clear();
            result.math_helpers.clear();
            result.vector_fusions = LuauVectorFusions::default();
            result.iterator_uses.clear();
            result.type_uses.clear();
            result.asset_loaders.clear();
            result.shader_sends.clear();
            result.shader_loaders.clear();
            result.sprite_constructions.clear();
            result.sprite_previews.clear();
            result.game_inspections = LuauGameInspections::default();
        }
        for diagnostic in &mut result.diagnostics {
            if input
                .host_modules
                .iter()
                .any(|host| host.module == diagnostic.module)
            {
                diagnostic.origin = LuauDiagnosticOrigin::Definition;
            }
        }
        let projection_diagnostics = remap_diagnostics(
            input.snapshot,
            input.source_overrides,
            &mut result.diagnostics,
        );
        if let Err(error) =
            query_details::validate_and_remap(&mut result.queries, result.status, &input, &stamp)
        {
            self.reset();
            return Err(error);
        }
        if let Err(error) = validate_result(&result, &input, &stamp) {
            self.reset();
            return Err(error);
        }
        let policy = input
            .settings
            .module_diagnostic_policies
            .get(input.entry)
            .unwrap_or(&input.settings.diagnostic_policy);
        result.diagnostics.extend(stock_global_details::diagnostics(
            input.entry,
            &result.stock_global_writes,
            result.stock_builtin_write_severity,
            policy,
            input
                .snapshot
                .file(input.entry)
                .is_some_and(|file| file.kind() == VfsSourceKind::Tua),
        ));
        result.diagnostics.extend(stock_string_details::diagnostics(
            input.entry,
            &result.stock_string_calls,
            result.stock_string_severity,
        ));
        let protected_writes =
            stock_global_details::protected_write_positions(&result.stock_global_writes);
        result.diagnostics.retain_mut(|diagnostic| {
            if diagnostic.code.as_deref() == Some("FunctionUnused")
                && diagnostic.module == input.entry
                && protected_writes.contains(&diagnostic.span.start)
            {
                // Stock global replacements have a dedicated write lint.
                // An unused local of the same name is a different binding.
                return false;
            }
            if let Some(code @ ("TuaLuaTypeName" | "TuaLoveTypeName")) = diagnostic.code.as_deref()
            {
                let Some(message) = crate::runtime_type::unrecognized_name(
                    &diagnostic.message,
                    code == "TuaLoveTypeName",
                ) else {
                    return false;
                };
                diagnostic.message = message;
                return true;
            }
            if diagnostic.code.as_deref() != Some("DuplicateLocal") {
                return true;
            }
            let policy = input
                .settings
                .module_diagnostic_policies
                .get(&diagnostic.module)
                .unwrap_or(&input.settings.diagnostic_policy);
            // At the pinned revision Luau reports local and parameter
            // repetitions under one lint with distinct message prefixes.
            !policy.duplicate_parameters_only
                || diagnostic.message.starts_with("Function parameter ")
        });
        let audio_graph =
            match super::super::luau_audio::build_luau_audio_graph(&result.audio_graphs, |path| {
                input.snapshot.source(path)
            }) {
                Ok(graph) => graph,
                Err(error) => {
                    self.reset();
                    return Err(transport(error));
                }
            };
        let object_pool_graph =
            match super::super::luau_game_graph::build_pool_graph(&result.pool_graphs, |path| {
                input.snapshot.source(path)
            }) {
                Ok(graph) => graph,
                Err(error) => {
                    self.reset();
                    return Err(transport(error));
                }
            };
        let ecs_graph =
            match super::super::luau_game_graph::build_ecs_graph(&result.ecs_graphs, |path| {
                input.snapshot.source(path)
            }) {
                Ok(graph) => graph,
                Err(error) => {
                    self.reset();
                    return Err(transport(error));
                }
            };
        let signal_catalog = match super::super::luau_signal::LuauSignalCatalog::build(
            &result.signal_events,
            &result.signal_slots,
            |path| input.snapshot.source(path),
        ) {
            Ok(catalog) => catalog,
            Err(error) => {
                self.reset();
                return Err(transport(error));
            }
        };
        check_cancelled(Some(cancellation))?;
        if let Some(metrics) = &mut result.metrics {
            metrics.host_inputs_reused = reused;
        }
        Ok(LuauAnalysis {
            stamp,
            entry: input.entry.to_path_buf(),
            entry_role,
            status: result.status,
            accepted_revision: result.accepted_revision,
            diagnostics: result.diagnostics,
            projection_diagnostics,
            queries: result.queries,
            usage_facts_included: result.status == LuauStatus::Checked
                && result.usage_facts_included,
            value_uses: result.value_uses,
            global_uses: result.global_uses,
            math_helpers: result.math_helpers,
            vector_fusions: result.vector_fusions,
            project_global_writes: result.project_global_writes,
            project_owned_helpers: result.project_owned_helpers,
            inline_ignore_comments: result.inline_ignore_comments,
            asset_loaders: result.asset_loaders,
            asset_project_loaders: result.asset_project_loaders,
            asset_project_complete: result.asset_project_complete,
            asset_project_coverage_complete: result.asset_project_coverage_complete,
            shader_sends: result.shader_sends,
            shader_loaders: result.shader_loaders,
            shader_project_loaders: result.shader_project_loaders,
            signal_catalog,
            audio_graph,
            object_pool_graph,
            ecs_graph,
            i18n_uses: result.i18n_uses,
            sprite_constructions: result.sprite_constructions,
            sprite_previews: result.sprite_previews,
            game_inspections: result.game_inspections,
            iterator_uses: result.iterator_uses,
            type_uses: result.type_uses,
            import_bindings: result.import_bindings,
            imports: result.imports,
            unresolved_requires: input.unresolved_requires.to_vec(),
            unqualified_domains: result.domain_projection_stats.unqualified_events,
            metrics: result.metrics,
        })
    }
}

fn included_by_default() -> bool {
    true
}
fn included_by_default_ref(value: &bool) -> bool {
    *value
}

fn check_cancelled(cancellation: Option<&LuauCancellation>) -> Result<(), LuauError> {
    if cancellation.is_some_and(LuauCancellation::is_cancelled) {
        Err(LuauError::Cancelled)
    } else {
        Ok(())
    }
}

fn decode_response<T: serde::de::DeserializeOwned>(ptr: *mut c_char) -> Result<T, LuauError> {
    let response =
        OwnedResponse(NonNull::new(ptr).ok_or_else(|| transport("no owned native result"))?);
    // Native ABI promises a NUL-terminated owned UTF-8 buffer, capped before
    // export. No native type pointer or borrowed source crosses this boundary.
    let bytes = unsafe { CStr::from_ptr(response.0.as_ptr()) }.to_bytes();
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(transport("owned native result exceeds 64 MiB"));
    }
    serde_json::from_slice(bytes).map_err(|error| transport(error.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InlineLexicalScope {
    pub complete: bool,
    pub valid_through: usize,
    pub locals: Vec<[usize; 2]>,
}

pub(crate) fn scan_authored_syntax(source: &str) -> Result<LuauRequireScanStatus, LuauError> {
    #[derive(Deserialize)]
    struct SyntaxStatus {
        version: u32,
        status: LuauRequireScanStatus,
    }
    if source.len() > MAX_SOURCE_BYTES {
        return Err(invalid("authored syntax source exceeds native bound"));
    }
    let response = unsafe { tua_luau_scan_requires(source.as_ptr().cast(), source.len()) };
    let scan: SyntaxStatus = decode_response(response)?;
    if scan.version != VERSION {
        return Err(transport("authored syntax scan response version mismatch"));
    }
    Ok(scan.status)
}

pub(crate) fn scan_adaptive_member_uses(source: &str) -> Result<Option<LuauMemberUses>, LuauError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Ok(None);
    }
    let response = unsafe { tua_luau_scan_requires(source.as_ptr().cast(), source.len()) };
    let scan: LuauRequireScan = decode_response(response)?;
    if scan.version != VERSION {
        return Err(transport("Adaptive member scan response version mismatch"));
    }
    if scan.status != LuauRequireScanStatus::Checked || scan.member_usage_limited {
        return Ok(None);
    }
    member_usage_details::validate_member_uses(
        &scan.member_uses,
        false,
        &AuthoredLines::new(source),
    )?;
    Ok(Some(scan.member_uses))
}

pub(crate) fn scan_inline_scope(source: &str) -> Option<InlineLexicalScope> {
    let response = unsafe { tua_luau_scan_inline_scope(source.as_ptr().cast(), source.len()) };
    let scope: InlineLexicalScope = decode_response(response).ok()?;
    if !source.is_char_boundary(scope.valid_through)
        || (scope.complete && scope.valid_through != source.len())
        || scope.locals.len() > 8192
        || !scope.locals.windows(2).all(|pair| pair[0] < pair[1])
        || !scope.locals.iter().all(|&[start, end]| {
            start < end
                && end <= scope.valid_through
                && source.is_char_boundary(start)
                && source.is_char_boundary(end)
        })
    {
        return None;
    }
    Some(scope)
}

fn validate_id(value: &str) -> Result<(), LuauError> {
    if !crate::analysis::valid_luau_analysis_id(value) {
        return Err(invalid("invalid module ID, require literal, or query ID"));
    }
    Ok(())
}

pub(crate) fn validate_require_literal(value: &str) -> Result<(), LuauError> {
    validate_id(value)
}

fn validate_path(path: &Path) -> Result<&str, LuauError> {
    if normalize_path(path) != path || path == Path::new("@host") {
        return Err(invalid("module IDs must use canonical VFS paths"));
    }
    let value = path
        .to_str()
        .ok_or_else(|| invalid("non-UTF-8 module ID"))?;
    validate_id(value)?;
    Ok(value)
}

fn source_versions(
    snapshot: &VfsSnapshot,
    source_paths: &[PathBuf],
) -> Result<BTreeMap<PathBuf, VfsSourceVersion>, LuauError> {
    if source_paths.len() > MAX_SOURCES {
        return Err(invalid("source count exceeds 4096"));
    }
    let mut versions = BTreeMap::new();
    let mut bytes = 0usize;
    for path in source_paths {
        let id = validate_path(path)?;
        if path.starts_with(HOST_MODULE_PREFIX) {
            return Err(invalid(
                "authored source uses reserved host interface namespace",
            ));
        }
        let file = snapshot
            .file(path)
            .ok_or_else(|| invalid(format!("missing classified source: {id}")))?;
        if !matches!(
            file.kind(),
            VfsSourceKind::Tua | VfsSourceKind::Lua | VfsSourceKind::Dialogue
        ) {
            return Err(invalid(format!(
                "non-language source classified for Luau: {id}"
            )));
        }
        if file.source().len() > MAX_SOURCE_BYTES {
            return Err(invalid(format!("source exceeds 1 MiB: {id}")));
        }
        bytes = bytes.saturating_add(id.len() + file.source().len());
        if bytes > MAX_SNAPSHOT_BYTES {
            return Err(invalid("source snapshot exceeds 32 MiB"));
        }
        if versions.insert(path.clone(), file.version()).is_some() {
            return Err(invalid(format!("duplicate source ID: {id}")));
        }
    }
    Ok(versions)
}

fn validate_query_admission(
    input: &LuauProjectInput<'_>,
    projected_entry: bool,
) -> Result<(), LuauError> {
    if projected_entry
        && !input.queries.is_empty()
        && input.queries.iter().all(|query| {
            !query.complete
                && matches!(
                    query.operation,
                    Some(LuauEditorOperation::SemanticTokens | LuauEditorOperation::InlayHints)
                )
        })
    {
        // The interface has its own generated coordinates. Highlighting
        // and inlay positions belong to the authored Lua body.
        return Err(LuauError::LuaRuntime {
            diagnostics: Vec::new(),
            paired_declaration: true,
        });
    }
    if projected_entry
        && input.queries.iter().any(|query| {
            query.complete
                || !matches!(
                    query.operation,
                    Some(
                        LuauEditorOperation::ModelFacts
                            | LuauEditorOperation::ModuleExports
                            | LuauEditorOperation::AssetProject
                            | LuauEditorOperation::DialogueRegistry
                            | LuauEditorOperation::I18nUses
                    )
                )
        })
    {
        return Err(invalid(
            "authored queries inside LuaCATS projected interfaces are not yet qualified",
        ));
    }
    if input.queries.len() > MAX_QUERIES {
        return Err(invalid("query count exceeds 64"));
    }
    Ok(())
}

fn prepare_inputs(
    input: &LuauProjectInput<'_>,
    prior: Option<&Committed>,
) -> Result<Committed, LuauError> {
    let module_versions = source_versions(input.snapshot, input.source_paths)?;
    let projections = checked_overrides(input.snapshot, &module_versions, input.source_overrides)?;
    let entry = validate_path(input.entry)?;
    let lineage = module_versions
        .get(input.entry)
        .ok_or_else(|| invalid(format!("unclassified entry: {entry}")))?
        .lineage();
    let prior = prior.filter(|state| state.lineage == lineage);
    let mut versions = module_versions.clone();
    for projection in projections.values() {
        versions.insert(
            projection.authored_path.clone(),
            projection.authored_version,
        );
    }
    if versions
        .values()
        .any(|version| version.lineage() != lineage)
    {
        return Err(invalid("mixed VFS lineages"));
    }
    let mut raw_bytes = 0usize;
    for (path, version) in &versions {
        if prior
            .filter(|state| input.revision > state.stamp.revision)
            .and_then(|state| state.stamp.source_version(path))
            .is_some_and(|old| old.get() > version.get())
        {
            return Err(invalid("source version regressed within one VFS lineage"));
        }
        raw_bytes = raw_bytes.saturating_add(
            path.as_os_str().len() + input.snapshot.source(path).map_or(0, str::len),
        );
    }
    if raw_bytes > MAX_SNAPSHOT_BYTES {
        return Err(invalid("authored override snapshot exceeds 32 MiB"));
    }
    if input.definitions.len() > MAX_DEFINITION_BYTES {
        return Err(invalid("definition input exceeds 8 MiB"));
    }
    if input.edges.len() > MAX_EDGES {
        return Err(invalid("resolution edge count exceeds 131072"));
    }

    let mut max_analysis_version = prior.map_or(0, |state| state.max_analysis_version);
    let mut modules = BTreeMap::new();
    let mut bytes = input.definitions.len();
    for (path, source_version) in module_versions {
        let projection = projections.get(&path).copied();
        let old = prior.and_then(|state| state.modules.get(&path));
        let generated_data = input.settings.generated_data.get(&path);
        let associated_lua = path.extension().is_none_or(|suffix| suffix != "lua")
            && input.snapshot.file(&path).map(|file| file.kind()) == Some(VfsSourceKind::Lua);
        let unchanged = old.is_some_and(|old| {
            associated_lua == old.associated_lua
                && match (&old.projection, projection) {
                    (None, None) => {
                        old.source_version == Some(source_version)
                            && prior.and_then(|state| state.settings.generated_data.get(&path))
                                == generated_data
                    }
                    (Some(old), Some(next)) => old.analysis_source == next.analysis_source,
                    _ => false,
                }
        });
        let analysis_version = if unchanged {
            old.expect("unchanged source has prior identity")
                .analysis_version
        } else {
            max_analysis_version = max_analysis_version
                .checked_add(1)
                .ok_or_else(|| invalid("analysis content version allocator exhausted"))?;
            max_analysis_version
        };
        let module = AnalysisModule {
            source_version: Some(source_version),
            host_source: None,
            analysis_version,
            projection: projection.cloned(),
            associated_lua,
        };
        let text = module
            .text(input.snapshot, &path)
            .ok_or_else(|| invalid("missing analysis module text"))?;
        if let Some(insertions) = generated_data {
            if projection.is_some()
                || input.settings.domain_projection != LuauDomainProjection::SignalsIndex
            {
                return Err(invalid(
                    "generated data requires an authored source projection",
                ));
            }
            for insertion in insertions.iter() {
                if !text.is_char_boundary(insertion.at) {
                    return Err(invalid(
                        "generated data annotation splits a source character",
                    ));
                }
                bytes = bytes.saturating_add(insertion.text.len() + 16);
            }
        }
        bytes = bytes.saturating_add(path.as_os_str().len() + text.len() + 32);
        modules.insert(path, module);
    }

    if modules.len().saturating_add(input.host_modules.len()) > MAX_SOURCES {
        return Err(invalid("authored and host source count exceeds 4096"));
    }
    for host in input.host_modules {
        let id = validate_path(&host.module)?;
        if !host.module.starts_with(HOST_MODULE_PREFIX)
            || host.module.extension().and_then(|ext| ext.to_str()) != Some("luau")
            || input.snapshot.source(&host.module).is_some()
            || modules.contains_key(&host.module)
        {
            return Err(invalid(
                "invalid or conflicting virtual host module identity",
            ));
        }
        if host.analysis_source.len() > MAX_SOURCE_BYTES {
            return Err(invalid("host interface exceeds 1 MiB"));
        }
        let old = prior.and_then(|state| state.modules.get(&host.module));
        let analysis_version = if let Some(old) =
            old.filter(|old| old.host_source.as_deref() == Some(host.analysis_source.as_ref()))
        {
            old.analysis_version
        } else {
            max_analysis_version = max_analysis_version
                .checked_add(1)
                .ok_or_else(|| invalid("analysis content version allocator exhausted"))?;
            max_analysis_version
        };
        bytes = bytes.saturating_add(id.len() + host.analysis_source.len() + 32);
        modules.insert(
            host.module.clone(),
            AnalysisModule {
                source_version: None,
                host_source: Some(Arc::clone(&host.analysis_source)),
                analysis_version,
                projection: None,
                associated_lua: false,
            },
        );
    }

    if let Some(test) = input
        .settings
        .host_environment
        .as_ref()
        .and_then(|environment| environment.test_environment.as_ref())
    {
        if test.definitions.len() > MAX_DEFINITION_BYTES || test.modules.is_empty() {
            return Err(invalid("invalid scoped test environment"));
        }
        bytes = bytes.saturating_add(test.definitions.len());
        for path in &test.modules {
            if !modules
                .get(path)
                .is_some_and(|module| module.role() == LuauAnalysisSourceRole::Authored)
            {
                return Err(invalid(
                    "test environment references unclassified authored source",
                ));
            }
            bytes = bytes.saturating_add(validate_path(path)?.len() + 16);
        }
    }

    if let Some(assets) = &input.settings.shader_assets {
        if assets.len() > 1024 {
            return Err(invalid("too many shader asset contracts"));
        }
        let mut uniforms = 0usize;
        for (literal, asset) in assets.iter() {
            validate_id(literal)?;
            validate_id(&asset.id)?;
            if let Some(site) = &asset.inline_site {
                if !modules
                    .get(&site.module)
                    .is_some_and(|module| module.role() == LuauAnalysisSourceRole::Authored)
                    || site.literal.len() > MAX_SOURCE_BYTES
                    || input
                        .snapshot
                        .source(&site.module)
                        .and_then(|source| site.span.to_source_span(source))
                        .is_none()
                {
                    return Err(invalid("invalid inline shader source identity"));
                }
                bytes = bytes
                    .saturating_add(site.literal.len() + validate_path(&site.module)?.len() + 32);
            }
            if let Some(items) = &asset.uniforms {
                uniforms = uniforms.saturating_add(items.len());
                for uniform in items {
                    bytes = bytes.saturating_add(
                        uniform.name.len()
                            + uniform.glsl_type.len()
                            + uniform.array_suffix.len()
                            + 32,
                    );
                }
            }
            bytes = bytes.saturating_add(literal.len() + asset.id.len() + 32);
        }
        if uniforms > 16_384 {
            return Err(invalid("too many shader uniforms"));
        }
    }
    if let Some(catalog) = &input.settings.i18n_catalog {
        if catalog.keys.len() > 32_768
            || catalog.locales.len() > 64
            || catalog.keys.iter().any(|(key, item)| {
                key.is_empty()
                    || key.len() > 4096
                    || item.placeholders.len() > 128
                    || item
                        .placeholders
                        .iter()
                        .any(|name| name.is_empty() || name.len() > 4096)
            })
            || catalog
                .keys
                .values()
                .map(|item| item.placeholders.len())
                .sum::<usize>()
                > 131_072
        {
            return Err(invalid("invalid I18n catalog bounds"));
        }
        let encoded =
            serde_json::to_vec(catalog.as_ref()).map_err(|error| invalid(error.to_string()))?;
        if encoded.len() > MAX_SNAPSHOT_BYTES / 2 {
            return Err(invalid("I18n catalog metadata exceeds bound"));
        }
        bytes = bytes.saturating_add(encoded.len());
    }
    let policies = std::iter::once(&input.settings.diagnostic_policy)
        .chain(input.settings.module_diagnostic_policies.values());
    for policy in policies {
        if policy.globals.len() > 4096
            || policy
                .globals
                .iter()
                .any(|name| name.is_empty() || name.len() > 4096 || name.contains('\0'))
        {
            return Err(invalid("invalid configured dynamic global names"));
        }
        bytes = bytes.saturating_add(32 + policy.globals.iter().map(String::len).sum::<usize>());
    }
    for path in input.settings.module_diagnostic_policies.keys() {
        if !modules.contains_key(path) {
            return Err(invalid("diagnostic policy references unclassified source"));
        }
        bytes = bytes.saturating_add(validate_path(path)?.len());
    }
    for path in input.settings.module_strictness.keys() {
        if !modules.contains_key(path) {
            return Err(invalid("module strictness references unclassified source"));
        }
        bytes = bytes.saturating_add(validate_path(path)?.len() + 16);
    }
    for path in &input.settings.runtime_output_modules {
        if !input
            .snapshot
            .options()
            .authored_output_paths
            .contains(path)
            || input.snapshot.file(path).map(|file| file.kind()) != Some(VfsSourceKind::Lua)
            || !modules
                .get(path)
                .is_some_and(|module| module.role() == LuauAnalysisSourceRole::Authored)
        {
            return Err(invalid("runtime output scope references ineligible source"));
        }
        bytes = bytes.saturating_add(validate_path(path)?.len() + 8);
    }
    let mut edges = BTreeMap::new();
    let interface_requires = projections
        .iter()
        .filter(|(_, projection)| !projection.requires.is_empty())
        .map(|(path, projection)| {
            (
                path.as_path(),
                projection
                    .requires
                    .iter()
                    .map(|site| site.literal.as_str())
                    .collect::<BTreeSet<_>>(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let interface_import = |path: &Path, literal: &str| {
        interface_requires
            .get(path)
            .is_some_and(|requires| requires.contains(literal))
    };
    for edge in input.edges {
        let importer = validate_path(&edge.importer)?;
        let target = validate_path(&edge.target)?;
        validate_id(&edge.literal)?;
        if !modules.contains_key(&edge.importer) || !modules.contains_key(&edge.target) {
            return Err(invalid("resolution edge has unclassified endpoint"));
        }
        let authored_require = matches!(
            modules[&edge.importer].role(),
            LuauAnalysisSourceRole::Authored | LuauAnalysisSourceRole::DialogueInterface
        );
        let runtime_require = input
            .settings
            .runtime_require_edges
            .contains(&(edge.importer.clone(), edge.literal.clone()));
        if !(authored_require
            || !runtime_require && interface_import(&edge.importer, &edge.literal))
        {
            return Err(invalid(
                "generated interfaces cannot introduce unqualified require edges",
            ));
        }
        bytes = bytes.saturating_add(importer.len() + target.len() + edge.literal.len());
        if edges
            .insert(
                (edge.importer.clone(), edge.literal.clone()),
                edge.target.clone(),
            )
            .is_some()
        {
            return Err(invalid("duplicate or ambiguous resolved require edge"));
        }
    }
    if !input
        .settings
        .runtime_require_edges
        .iter()
        .all(|edge| edges.contains_key(edge))
    {
        return Err(invalid("runtime require references an unresolved edge"));
    }
    if bytes > MAX_SNAPSHOT_BYTES {
        return Err(invalid("resolved analysis snapshot exceeds 32 MiB"));
    }
    for issue in input.unresolved_requires {
        if !modules.get(&issue.importer).is_some_and(|module| {
            matches!(
                module.role(),
                LuauAnalysisSourceRole::Authored | LuauAnalysisSourceRole::DialogueInterface
            )
        }) && !interface_import(&issue.importer, &issue.literal)
        {
            return Err(invalid("unresolved require in unclassified source"));
        }
        if edges.contains_key(&(issue.importer.clone(), issue.literal.clone())) {
            return Err(invalid("same require marked both resolved and unresolved"));
        }
    }
    Ok(Committed {
        stamp: LuauSnapshotStamp {
            revision: input.revision,
            source_versions: Arc::new(versions),
        },
        source_identity: Arc::clone(input.snapshot.source_identity()),
        lineage,
        modules,
        max_analysis_version,
        edges,
        definitions: prior
            .filter(|old| old.definitions.as_ref() == input.definitions)
            .map(|old| Arc::clone(&old.definitions))
            .unwrap_or_else(|| Arc::from(input.definitions)),
        settings: input.settings.clone(),
    })
}

fn native_module_settings<'a, T>(
    modules: &'a BTreeMap<PathBuf, AnalysisModule>,
    settings: &'a BTreeMap<PathBuf, T>,
) -> BTreeMap<&'a Path, &'a T> {
    // Path equality can ignore different separator spellings. Luau compares
    // the serialized module names exactly, so use the admitted source key.
    settings
        .iter()
        .map(|(path, value)| {
            let (source, _) = modules
                .get_key_value(path)
                .expect("module settings refer to an admitted source");
            (source.as_path(), value)
        })
        .collect()
}

fn make_delta<'a>(
    input: &'a LuauProjectInput<'a>,
    prior: Option<&'a Committed>,
    next: &'a Committed,
    reused: bool,
    include_usage_facts: bool,
) -> Result<WireDelta<'a>, LuauError> {
    let entry = next
        .modules
        .get_key_value(input.entry)
        .map(|(path, _)| path.as_path())
        .ok_or_else(|| invalid("entry is outside the admitted sources"))?;
    let source = input
        .snapshot
        .source(input.entry)
        .ok_or_else(|| invalid("missing entry source"))?;
    let mut queries = Vec::new();
    let mut ids = BTreeSet::new();
    for query in input.queries {
        validate_id(&query.id)?;
        LuauEditorOptions::validate(query.operation, query.options.as_ref())?;
        if matches!(
            query.operation,
            Some(LuauEditorOperation::TypeImports | LuauEditorOperation::ValueImports)
        ) && (query.complete
            || query.options.as_ref().is_some_and(|options| {
                options.import_candidates.iter().any(|candidate| {
                    candidate.module == input.entry
                        || !input.source_paths.contains(&candidate.module)
                        || input
                            .source_overrides
                            .iter()
                            .any(|source| source.module == candidate.module)
                })
            }))
        {
            return Err(invalid("import candidate outside authored snapshot"));
        }
        if !ids.insert(query.id.as_str()) {
            return Err(invalid("duplicate query ID"));
        }
        let source_line = line_at(source, query.position.line)
            .ok_or_else(|| invalid("query position outside authored source"))?;
        let LuauBytePosition(line, column) =
            LuauBytePosition::from_source_line(source_line, query.position)
                .ok_or_else(|| invalid("query position outside authored source"))?;
        let lua_doc_type_prefix = query
            .complete
            .then(|| {
                crate::completion::context::lua_doc_type_prefix(&source_line[..column as usize])
            })
            .flatten();
        queries.push(WireQuery {
            id: &query.id,
            line,
            column,
            complete: query.complete,
            lua_doc_type_prefix,
            operation: query.operation,
            include_declaration: query
                .options
                .as_ref()
                .and_then(|options| options.include_declaration),
            new_name: query
                .options
                .as_ref()
                .and_then(|options| options.new_name.as_deref()),
            range: query_details::editor_query_range(source, query.options.as_ref())?,
            import_candidates: query
                .options
                .as_ref()
                .filter(|options| !options.import_candidates.is_empty())
                .map(|options| options.import_candidates.as_slice()),
        });
    }
    if reused {
        return Ok(WireDelta {
            version: VERSION,
            revision: input.revision,
            base_revision: Some(input.revision),
            entry,
            allow_incomplete: input.allow_incomplete,
            include_usage_facts,
            source_changes: BTreeMap::new(),
            removed_sources: Vec::new(),
            edge_changes: Vec::new(),
            definitions: None,
            strictness: None,
            module_strictness: None,
            diagnostic_policy: None,
            module_diagnostic_policies: None,
            native_domains: None,
            domain_projection: None,
            host_environment: None,
            runtime_output_modules: None,
            shader_assets: None,
            i18n_catalog: None,
            queries,
        });
    }
    let mut source_changes = BTreeMap::new();
    let mut removed_sources = Vec::new();
    let mut edge_changes = Vec::new();
    for (path, module) in &next.modules {
        let old = prior.and_then(|prior| prior.modules.get(path));
        if old.is_some_and(|old| old.analysis_version == module.analysis_version) {
            continue;
        }
        source_changes.insert(
            path.as_path(),
            WireSource {
                version: module.analysis_version,
                role: module.role(),
                associated_lua: module.associated_lua.then_some(true),
                text: module
                    .text(input.snapshot, path)
                    .ok_or_else(|| invalid("missing source text for changed analysis version"))?,
                generated_data: next
                    .settings
                    .generated_data
                    .get(path)
                    .map_or(&[], |edits| edits.as_slice()),
            },
        );
    }
    if let Some(prior) = prior {
        for path in prior.modules.keys() {
            if !next.modules.contains_key(path) {
                removed_sources.push(path.as_path());
            }
        }
        for (importer, literal) in prior.edges.keys() {
            if !next
                .edges
                .contains_key(&(importer.clone(), literal.clone()))
            {
                edge_changes.push(WireEdge {
                    from: importer,
                    literal,
                    to: None,
                    executes_runtime: None,
                });
            }
        }
    }
    for (key, target) in &next.edges {
        let (importer, literal) = key;
        let executes_runtime = next.settings.runtime_require_edges.contains(key);
        if prior.is_none_or(|prior| {
            prior.edges.get(key) != Some(target)
                || prior.settings.runtime_require_edges.contains(key) != executes_runtime
        }) {
            edge_changes.push(WireEdge {
                from: importer,
                literal,
                to: Some(target),
                executes_runtime: executes_runtime.then_some(true),
            });
        }
    }
    Ok(WireDelta {
        version: VERSION,
        revision: input.revision,
        base_revision: prior.map(|state| state.stamp.revision),
        entry,
        allow_incomplete: input.allow_incomplete,
        include_usage_facts,
        source_changes,
        removed_sources,
        edge_changes,
        definitions: prior
            .is_none_or(|old| old.definitions.as_ref() != input.definitions)
            .then_some(input.definitions),
        strictness: prior
            .is_none_or(|old| old.settings.strictness != input.settings.strictness)
            .then_some(input.settings.strictness),
        module_strictness: prior
            .is_none_or(|old| old.settings.module_strictness != input.settings.module_strictness)
            .then(|| native_module_settings(&next.modules, &input.settings.module_strictness)),
        diagnostic_policy: prior
            .is_none_or(|old| old.settings.diagnostic_policy != input.settings.diagnostic_policy)
            .then_some(&input.settings.diagnostic_policy),
        module_diagnostic_policies: prior
            .is_none_or(|old| {
                old.settings.module_diagnostic_policies != input.settings.module_diagnostic_policies
            })
            .then(|| {
                native_module_settings(&next.modules, &input.settings.module_diagnostic_policies)
            }),
        native_domains: prior
            .is_none_or(|old| old.settings.native_domains != input.settings.native_domains)
            .then_some(&input.settings.native_domains),
        domain_projection: prior
            .is_none_or(|old| old.settings.domain_projection != input.settings.domain_projection)
            .then_some(input.settings.domain_projection),
        host_environment: prior
            .is_none_or(|old| old.settings.host_environment != input.settings.host_environment)
            .then_some(&input.settings.host_environment),
        runtime_output_modules: prior
            .map_or_else(
                || !input.settings.runtime_output_modules.is_empty(),
                |old| old.settings.runtime_output_modules != input.settings.runtime_output_modules,
            )
            .then_some(&input.settings.runtime_output_modules),
        shader_assets: prior
            .is_none_or(|old| old.settings.shader_assets != input.settings.shader_assets)
            .then_some(input.settings.shader_assets.as_deref()),
        i18n_catalog: prior
            .is_none_or(|old| old.settings.i18n_catalog != input.settings.i18n_catalog)
            .then_some(input.settings.i18n_catalog.as_deref()),
        queries,
    })
}

fn validate_result(
    result: &WireAnalysis,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    let hosts = input
        .host_modules
        .iter()
        .map(|host| (&host.module, host.analysis_source.as_ref()))
        .collect::<BTreeMap<_, _>>();
    let classified = input
        .source_paths
        .iter()
        .chain(hosts.keys().copied())
        .collect::<BTreeSet<_>>();
    for path in result
        .imports
        .values()
        .chain(result.import_bindings.iter().map(|binding| &binding.target))
    {
        if !classified.contains(path) {
            return Err(transport(
                "native result named a module outside the classified inputs",
            ));
        }
    }
    let mut comment_count = 0usize;
    for (path, comments) in &result.inline_ignore_comments {
        let source = input
            .snapshot
            .source(path)
            .ok_or_else(|| transport("inline ignore comment named an absent source"))?;
        if !classified.contains(path)
            || input
                .source_overrides
                .iter()
                .any(|item| &item.module == path)
        {
            return Err(transport(
                "inline ignore comment has no authored source identity",
            ));
        }
        let lines = AuthoredLines::new(source);
        comment_count = comment_count.saturating_add(comments.len());
        if comment_count > 131_072
            || comments.iter().any(|span| {
                span.start.0 != span.end.0
                    || !lines.contains(*span)
                    || lines
                        .0
                        .get(span.start.0 as usize)
                        .and_then(|line| line.get(span.start.1 as usize..span.end.1 as usize))
                        .is_none_or(|text| !text.starts_with("--"))
            })
        {
            return Err(transport("invalid authored inline ignore comment span"));
        }
    }
    let source = input
        .snapshot
        .source(input.entry)
        .ok_or_else(|| transport("analyzed entry source disappeared"))?;
    let lines = AuthoredLines::new(source);
    if !result.stock_global_writes.is_empty()
        && (result.status != LuauStatus::Checked
            || input
                .source_overrides
                .iter()
                .any(|item| item.module == input.entry)
            || !stock_global_details::validate(&result.stock_global_writes, &lines))
    {
        return Err(transport("invalid authored stock global writes"));
    }
    if !result.stock_string_calls.is_empty()
        && (result.status != LuauStatus::Checked
            || input
                .source_overrides
                .iter()
                .any(|item| item.module == input.entry)
            || !stock_string_details::validate(&result.stock_string_calls, &lines, source.len()))
    {
        return Err(transport("invalid authored stock string facts"));
    }
    if (!input.queries.is_empty() && !result.vector_fusions.operations.is_empty())
        || !vector_fusion_details::validate_vector_fusions(&result.vector_fusions, &lines, source)
    {
        return Err(transport("invalid authored Vec2 fusion recipes"));
    }
    if result.math_helpers.len() > MAX_EDGES
        || result.math_helpers.iter().any(|helper| {
            !matches!(helper.namespace.as_str(), "math" | "love.math")
                || crate::game_math::qualified_helper(&helper.name).is_none()
                || !lines.contains(helper.span)
        })
    {
        return Err(transport("invalid authored game math helper facts"));
    }
    if !sprite_details::validate_sprite_constructions(
        &result.sprite_constructions,
        &lines,
        MAX_EDGES,
    ) {
        return Err(transport("invalid authored Sprite construction facts"));
    }
    if !sprite_details::validate_sprite_previews(&result.sprite_previews, &lines, MAX_EDGES) {
        return Err(transport("invalid authored Sprite preview facts"));
    }
    let inspect_requested = input
        .queries
        .iter()
        .any(|query| query.operation == Some(LuauEditorOperation::Inspect));
    if (!inspect_requested && result.game_inspections != LuauGameInspections::default())
        || !inspector_details::validate_game_inspections(
            &result.game_inspections,
            &lines,
            MAX_EDGES,
        )
    {
        return Err(transport("invalid authored game inspector facts"));
    }
    let validate_span = |span: LuauSpan| {
        if lines.contains(span) {
            Ok(())
        } else {
            Err(transport(
                "native usage fact has no valid authored source span",
            ))
        }
    };
    let valid_asset = |fact: &super::super::luau_assets::LuauAssetLoaderFact,
                       lines: &AuthoredLines| {
        fact.kind.has_asset_path()
            && fact.kind != crate::AssetLoaderKind::Shader
            && (!fact.invalid_utf8 || fact.literal.is_none())
            && fact.resource_member.as_ref().is_none_or(|member| {
                fact.literal.is_none()
                    && !fact.invalid_utf8
                    && member.directory.starts_with("TuaAssetDirectory_")
                    && member.directory.len() <= 8192
                    && !member.key.is_empty()
                    && member.key.len() <= 4096
            })
            && fact
                .literal
                .as_ref()
                .is_none_or(|literal| literal.len() <= 1024 * 1024)
            && lines.contains(fact.span)
            && lines.contains(fact.call_span)
    };
    if result.asset_loaders.len() > MAX_EDGES
        || result
            .asset_loaders
            .iter()
            .any(|fact| !valid_asset(fact, &lines))
    {
        return Err(transport("invalid authored asset loader fact"));
    }
    let asset_project_requested = input
        .queries
        .iter()
        .any(|query| query.operation == Some(LuauEditorOperation::AssetProject));
    let asset_project_allowed = input.queries.is_empty() || asset_project_requested;
    let invalid_project = result.asset_project_complete && !asset_project_allowed;
    let invalid_coverage = result.asset_project_coverage_complete && !result.asset_project_complete;
    if invalid_project || invalid_coverage {
        return Err(transport("inconsistent asset project coverage facts"));
    }
    let mut asset_count = 0usize;
    for (path, loaders) in &result.asset_project_loaders {
        if !asset_project_allowed
            || !input.source_paths.contains(path)
            || input
                .source_overrides
                .iter()
                .any(|item| &item.module == path)
        {
            return Err(transport(
                "asset project facts lack authored module identity",
            ));
        }
        let source = input
            .snapshot
            .source(path)
            .ok_or_else(|| transport("asset project facts named absent source"))?;
        let lines = AuthoredLines::new(source);
        asset_count = asset_count.saturating_add(loaders.len());
        if asset_count > MAX_EDGES || loaders.iter().any(|fact| !valid_asset(fact, &lines)) {
            return Err(transport("invalid retained asset project loader fact"));
        }
    }
    // Signal event facts are authored domain sites, not generated LuaCATS or
    // host definitions. Source ownership and all bounds are validated before
    // the shared presentation model sees any result.
    let signal_overrides = input
        .source_overrides
        .iter()
        .map(|item| &item.module)
        .collect::<BTreeSet<_>>();
    let valid_signal_path = |path: &PathBuf| {
        classified.contains(path)
            && stamp.source_version(path).is_some()
            && !signal_overrides.contains(path)
    };
    let params_valid =
        |payload: &Option<Vec<super::super::luau_signal::LuauSignalParameterFact>>| {
            payload.as_ref().is_none_or(|params| {
                params.len() <= 65
                    && params.iter().all(|param| {
                        !param.name.is_empty()
                            && param.name.len() <= 1024
                            && !param.type_label.is_empty()
                            && param.type_label.len() <= 8192
                            && param.insert_type.as_ref().is_none_or(|label| {
                                !label.is_empty()
                                    && label.len() <= 8192
                                    && !label.contains("__TuaM1Domain")
                                    && !label.contains("__TuaBuiltin")
                            })
                    })
            })
        };
    if !result.audio_graphs.is_empty()
        && (result.status != LuauStatus::Checked
            || !input
                .queries
                .iter()
                .any(|query| query.operation == Some(LuauEditorOperation::AudioGraph))
            || result
                .audio_graphs
                .keys()
                .any(|path| !valid_signal_path(path)))
    {
        return Err(transport("invalid or unowned Audio graph fact"));
    }
    let valid_graph = |operation| {
        result.status == LuauStatus::Checked
            && input
                .queries
                .iter()
                .any(|query| query.operation == Some(operation))
    };
    if (!result.pool_graphs.is_empty()
        && (!valid_graph(LuauEditorOperation::ObjectPoolGraph)
            || result
                .pool_graphs
                .keys()
                .any(|path| !valid_signal_path(path))))
        || (!result.ecs_graphs.is_empty()
            && (!valid_graph(LuauEditorOperation::EcsGraph)
                || result
                    .ecs_graphs
                    .keys()
                    .any(|path| !valid_signal_path(path))))
    {
        return Err(transport("Invalid or unowned game graph facts"));
    }
    if !result.i18n_uses.is_empty() {
        let project_uses = input
            .queries
            .iter()
            .any(|query| query.operation == Some(LuauEditorOperation::I18nUses));
        if result.status != LuauStatus::Checked
            || input.settings.i18n_catalog.is_none()
            || result.i18n_uses.values().map(Vec::len).sum::<usize>() > MAX_EDGES
            || result.i18n_uses.iter().any(|(path, uses)| {
                (!project_uses && path != input.entry)
                    || !valid_signal_path(path)
                    || input.snapshot.source(path).is_none_or(|source| {
                        uses.iter().any(|usage| usage.authored(source).is_none())
                    })
            })
        {
            return Err(transport("invalid or unowned I18n literal use fact"));
        }
    }
    let mut signal_calls = 0usize;
    if result.signal_events.len() > 4096
        || result.signal_slots.len() > 8192
        || (!result.signal_events.is_empty() || !result.signal_slots.is_empty())
            && (input.queries.is_empty() || result.status != LuauStatus::Checked)
    {
        return Err(transport("invalid Signal editor fact count/status"));
    }
    for event in &result.signal_events {
        signal_calls = signal_calls.saturating_add(event.calls.len());
        if signal_calls > 8192
            || event.calls.is_empty()
            || !valid_signal_path(&event.bus_module)
            || event.bus_id.is_empty()
            || event.bus_id.len() > 8192
            || event.event_key.is_empty()
            || event.event_key.len() > 32768
            || !event.event_key.starts_with('"')
            || !event.event_key.ends_with('"')
            || event
                .event_key
                .bytes()
                .any(|byte| !(0x20..0x7f).contains(&byte))
            || event.name.is_empty()
            || event.name.len() > 8192
            || event.bus.is_empty()
            || event.bus.len() > 8192
            || !params_valid(&event.resolved_payload)
            || event.calls.iter().any(|call| {
                !valid_signal_path(&call.module)
                    || call.receiver.is_empty()
                    || call.receiver.len() > 8192
                    || !params_valid(&call.payload)
                    || !params_valid(&call.inferred_payload)
            })
        {
            return Err(transport("invalid or unowned Signal editor event"));
        }
    }
    for slot in &result.signal_slots {
        if slot.module != input.entry
            || !valid_signal_path(&slot.module)
            || slot.bus_id.is_empty()
            || slot.bus_id.len() > 8192
            || slot.prefix.len() > 8192
            || !lines.contains(slot.span)
        {
            return Err(transport("invalid or unowned Signal editor slot"));
        }
    }
    let shader_ids = input
        .settings
        .shader_assets
        .iter()
        .flat_map(|assets| assets.values().map(|asset| &asset.id))
        .collect::<BTreeSet<_>>();
    if result.shader_sends.len() > MAX_EDGES {
        return Err(transport("too many shader send facts"));
    }
    if result.shader_loaders.len() > MAX_EDGES {
        return Err(transport("too many shader loader facts"));
    }
    for loader in &result.shader_loaders {
        validate_span(loader.span)?;
        if loader.assets.iter().any(|id| !shader_ids.contains(id)) {
            return Err(transport(
                "shader loader references an unqualified asset identity",
            ));
        }
        for literal in &loader.literals {
            validate_span(literal.span)?;
        }
    }
    let mut project_loader_count = 0usize;
    for (path, loaders) in &result.shader_project_loaders {
        if !asset_project_allowed
            || !input.source_paths.contains(path)
            || input
                .source_overrides
                .iter()
                .any(|item| &item.module == path)
        {
            return Err(transport(
                "shader project facts lack authored module identity",
            ));
        }
        let source = input
            .snapshot
            .source(path)
            .ok_or_else(|| transport("shader project facts named an absent source"))?;
        let lines = AuthoredLines::new(source);
        project_loader_count = project_loader_count.saturating_add(loaders.len());
        if project_loader_count > MAX_EDGES {
            return Err(transport("too many retained shader loader facts"));
        }
        for loader in loaders {
            if !lines.contains(loader.span)
                || loader.assets.iter().any(|id| !shader_ids.contains(id))
                || loader
                    .literals
                    .iter()
                    .any(|literal| !lines.contains(literal.span))
            {
                return Err(transport("invalid retained authored shader loader fact"));
            }
        }
    }
    for send in &result.shader_sends {
        validate_span(send.span)?;
        if send.assets.is_empty() || send.assets.iter().any(|id| !shader_ids.contains(id)) {
            return Err(transport(
                "shader send references an unqualified asset identity",
            ));
        }
    }
    for value in &result.value_uses {
        validate_span(value.use_span)?;
        validate_span(value.binding)?;
    }
    for value in &result.global_uses {
        validate_span(value.use_span)?;
    }
    for usage in &result.iterator_uses {
        validate_span(usage.use_span)?;
    }
    for usage in &result.type_uses {
        validate_span(usage.use_span)?;
        if let Some(binding) = usage.binding {
            validate_span(binding)?;
        }
    }
    for binding in &result.import_bindings {
        validate_span(binding.binding)?;
        validate_span(binding.require_span)?;
        validate_span(binding.statement)?;
    }
    for diagnostic in &result.diagnostics {
        if diagnostic.related.len() > 64
            || diagnostic.related.iter().any(|related| {
                related.message.is_empty()
                    || related.message.len() > 1024
                    || related.span.start >= related.span.end
                    || stamp.source_version(&related.module).is_none()
                    || input
                        .snapshot
                        .source(&related.module)
                        .is_none_or(|source| related.span.to_source_span(source).is_none())
            })
        {
            return Err(transport("invalid native diagnostic requirement origin"));
        }
        // Generated definition diagnostics have a reserved synthetic identity.
        if let Some(source) = hosts.get(&diagnostic.module) {
            if diagnostic.span.to_source_span(source).is_none() {
                return Err(transport(
                    "invalid diagnostic span in virtual host interface",
                ));
            }
        } else if diagnostic.module != Path::new("@host")
            && stamp.source_version(&diagnostic.module).is_none()
        {
            return Err(transport(format!(
                "diagnostic named module {:?} outside the input snapshot ({:?}): {}",
                diagnostic.module, diagnostic.origin, diagnostic.message,
            )));
        }
    }
    for blocker in &result.domain_projection_stats.unqualified_events {
        let source = input
            .snapshot
            .source(&blocker.module)
            .ok_or_else(|| transport("domain blocker named a module outside the input snapshot"))?;
        if stamp.source_version(&blocker.module).is_none()
            || blocker.span.to_source_span(source).is_none()
            || blocker.reason.is_empty()
        {
            return Err(transport("invalid source-backed domain blocker"));
        }
    }
    if result.status == LuauStatus::DomainUnqualified
        && result.domain_projection_stats.unqualified_events.is_empty()
    {
        return Err(transport("unqualified domain result omitted its blocker"));
    }
    if result.status == LuauStatus::Checked {
        let expected = input
            .queries
            .iter()
            .map(|query| query.id.as_str())
            .collect::<BTreeSet<_>>();
        let actual = result
            .queries
            .iter()
            .map(|query| query.id.as_str())
            .collect::<BTreeSet<_>>();
        if result.queries.len() != expected.len() || actual != expected {
            return Err(transport("query results do not match requested IDs"));
        }
    } else if !result.queries.is_empty() {
        return Err(transport("failed analysis published query results"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfs::VirtualFileSystem;

    #[test]
    fn luau_hover_accepts_one_exact_short_string() {
        assert!(is_short_hover_string(br#""paused""#));
        assert!(is_short_hover_string(br"'it\'s ready'"));
        assert!(!is_short_hover_string(br#""paused" .. "score""#));
        assert!(!is_short_hover_string(br#""unfinished\""#));
        assert!(!is_short_hover_string(b"\"two\nlines\""));
    }

    const MAIN: &str = "src/main.tua";
    const DEP: &str = "src/stats.luau";
    const SOURCE: &str = "--!strict\nlocal Types = require(\"./stats\")\nlocal record: Types.Record = { score = 7 }\nlocal Runtime = require(\"stats\")\nlocal observed = math.floor(Runtime.value.score)\nlocal function shadow(require: (string) -> number): number\n  return require(\"not-an-import\")\nend\nreturn observed\n";
    const NUMBER: &str = "--!strict\nexport type Record = { score: number }\nlocal value: Record = { score = 5 }\nreturn { value = value }\n";
    const STRING: &str = "--!strict\nexport type Record = { score: string }\nlocal value: Record = { score = \"five\" }\nreturn { value = value }\n";

    fn fixture() -> VirtualFileSystem {
        let mut vfs = VirtualFileSystem::default();
        vfs.set_disk_file(MAIN, SOURCE, VfsSourceKind::Tua);
        vfs.set_disk_file(DEP, NUMBER, VfsSourceKind::Tua);
        vfs
    }

    fn paths(dep: &str) -> Vec<PathBuf> {
        vec![MAIN.into(), dep.into()]
    }

    fn edges(dep: &str) -> Vec<LuauModuleEdge> {
        ["./stats", "stats"]
            .into_iter()
            .map(|literal| LuauModuleEdge {
                importer: MAIN.into(),
                literal: literal.into(),
                target: dep.into(),
            })
            .collect()
    }

    fn queries() -> Vec<LuauQuery> {
        let text = SOURCE.lines().nth(4).unwrap();
        let column = text.find("score").unwrap() + 2;
        vec![LuauQuery {
            id: "score".into(),
            position: SourcePosition { line: 5, column },
            operation: None,
            options: None,
            complete: true,
        }]
    }

    fn run(
        session: &mut LuauSession,
        revision: u64,
        vfs: &VfsSnapshot,
        dep: &str,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauAnalysis, LuauError> {
        session.analyze(
            LuauProjectInput {
                revision,
                snapshot: vfs,
                source_paths: &paths(dep),
                source_overrides: &[],
                host_modules: &[],
                allow_incomplete: false,
                edges: &edges(dep),
                unresolved_requires: &[],
                definitions: "",
                settings: &LuauSettings::default(),
                // Exercise an equivalent spelling of the stored source key.
                entry: Path::new("src//main.tua"),
                queries: &queries(),
            },
            cancellation,
        )
    }

    #[test]
    fn luau_session_delta_owned_facts_and_overlay_invalidation() {
        let mut vfs = fixture();
        let first_snapshot = vfs.snapshot();
        let mut session = LuauSession::new();
        let first = run(&mut session, 1, &first_snapshot, DEP, None).unwrap();
        assert_eq!(first.status, LuauStatus::Checked, "{first:?}");
        assert!(first.diagnostics.is_empty(), "{first:?}");
        assert_eq!(first.queries[0].ty.as_deref(), Some("number"));
        assert!(first.stamp.matches(1, &first_snapshot));
        assert_eq!(first.metrics.as_ref().unwrap().received_sources, 2);
        assert_eq!(first.metrics.as_ref().unwrap().received_edges, 2);
        assert_eq!(first.imports.get("Types"), Some(&PathBuf::from(DEP)));
        assert_eq!(first.imports.get("Runtime"), Some(&PathBuf::from(DEP)));
        let type_import = first
            .import_bindings
            .iter()
            .find(|binding| binding.name == "Types")
            .expect("precise type-only require binding");
        let runtime_import = first
            .import_bindings
            .iter()
            .find(|binding| binding.name == "Runtime")
            .expect("precise runtime require binding");
        assert_ne!(type_import.binding, runtime_import.binding);
        assert!(first.type_uses.iter().any(|use_fact| {
            use_fact.namespace == "Types"
                && use_fact.name == "Record"
                && use_fact.binding == Some(type_import.binding)
        }));
        assert!(first.value_uses.iter().any(|use_fact| {
            use_fact.name == "Runtime" && use_fact.binding == runtime_import.binding
        }));
        assert!(!first
            .value_uses
            .iter()
            .any(|use_fact| use_fact.binding == type_import.binding));
        assert!(first
            .global_uses
            .iter()
            .any(|use_fact| use_fact.name == "math"));
        assert_eq!(
            first
                .global_uses
                .iter()
                .filter(|use_fact| use_fact.name == "require")
                .count(),
            2
        );

        let warm = run(&mut session, 1, &first_snapshot, DEP, None).unwrap();
        assert_eq!(warm.queries, first.queries);
        assert_eq!(warm.import_bindings, first.import_bindings);
        let metrics = warm.metrics.unwrap();
        assert_eq!(metrics.received_sources, 0);
        assert_eq!(metrics.received_edges, 0);
        assert_eq!(metrics.validated_modules, 0);
        assert!(metrics.checked_modules.is_empty());
        assert!(!metrics.frontend_rebuilt);

        vfs.open_file(DEP, STRING, VfsSourceKind::Tua);
        let second_snapshot = vfs.snapshot();
        let second = run(&mut session, 2, &second_snapshot, DEP, None).unwrap();
        assert_eq!(second.status, LuauStatus::Checked, "{second:?}");
        assert!(!second.diagnostics.is_empty(), "{second:?}");
        assert_eq!(second.queries[0].ty.as_deref(), Some("string"));
        assert_eq!(
            second.stamp.source_version(Path::new(MAIN)),
            first.stamp.source_version(Path::new(MAIN))
        );
        assert_ne!(
            second.stamp.source_version(Path::new(DEP)),
            first.stamp.source_version(Path::new(DEP))
        );
        assert!(!first.stamp.matches(2, &second_snapshot));
        assert_eq!(first.queries[0].ty.as_deref(), Some("number"));
        let metrics = second.metrics.unwrap();
        assert_eq!(metrics.received_sources, 1);
        assert_eq!(metrics.received_edges, 0);
        assert_eq!(metrics.validated_modules, 1);
        assert!(!metrics.frontend_rebuilt);
        assert_eq!(metrics.dirty_modules, vec![PathBuf::from(DEP)]);
        assert!(matches!(
            run(&mut session, 1, &first_snapshot, DEP, None),
            Err(LuauError::Stale { .. })
        ));
        assert!(matches!(
            run(&mut session, 2, &first_snapshot, DEP, None),
            Err(LuauError::Conflict { .. })
        ));

        let cancelled = LuauCancellation::new().unwrap();
        let other = cancelled.clone();
        std::thread::spawn(move || other.cancel()).join().unwrap();
        assert!(matches!(
            run(&mut session, 3, &second_snapshot, DEP, Some(&cancelled)),
            Err(LuauError::Cancelled)
        ));
        vfs.close_file(DEP);
        let restored = run(&mut session, 4, &vfs.snapshot(), DEP, None).unwrap();
        assert!(restored.diagnostics.is_empty());
        assert_eq!(restored.queries, first.queries);
        assert_eq!(restored.import_bindings, first.import_bindings);
    }

    #[test]
    fn luau_session_require_scan_uses_source_versions_and_lexical_identity() {
        let mut vfs = fixture();
        let mut session = LuauSession::new();
        let snapshot = vfs.snapshot();
        let scans = session.require_sites(&snapshot, &paths(DEP), None).unwrap();
        let main = &scans[Path::new(MAIN)];
        assert_eq!(main.status, LuauRequireScanStatus::Checked);
        assert_eq!(
            main.requires
                .iter()
                .map(|site| site.literal.as_str())
                .collect::<Vec<_>>(),
            vec!["./stats", "stats"]
        );
        assert!(main
            .requires
            .iter()
            .all(|site| site.span.to_source_span(SOURCE).is_some()));
        let versions = session
            .require_cache
            .iter()
            .map(|(path, entry)| (path.clone(), entry.version))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(
            scans,
            session.require_sites(&snapshot, &paths(DEP), None).unwrap()
        );

        vfs.open_file(MAIN, "local incomplete = (\n", VfsSourceKind::Tua);
        let invalid = session
            .require_sites(&vfs.snapshot(), &paths(DEP), None)
            .unwrap();
        let main = &invalid[Path::new(MAIN)];
        assert_eq!(main.status, LuauRequireScanStatus::SyntaxRejected);
        assert!(main.requires.is_empty());
        assert!(main
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.module == Path::new(MAIN)));
        assert!(!main.diagnostics.is_empty());
        assert_eq!(
            session.require_cache[Path::new(DEP)].version,
            versions[Path::new(DEP)]
        );
        assert_ne!(
            session.require_cache[Path::new(MAIN)].version,
            versions[Path::new(MAIN)]
        );
        vfs.close_file(MAIN);
        assert_eq!(
            session
                .require_sites(&vfs.snapshot(), &paths(DEP), None)
                .unwrap(),
            scans
        );
    }

    #[test]
    fn luau_session_authored_syntax_lookup_preserves_other_require_scans() {
        let mut vfs = fixture();
        let mut session = LuauSession::new();
        let stock = Path::new("runtime.lua");
        vfs.set_disk_file(stock, "return 1ULL\n", VfsSourceKind::Lua);
        let captured = vfs.snapshot();
        session.require_sites(&captured, &paths(DEP), None).unwrap();
        let symbols = Arc::clone(&session.require_cache[Path::new(MAIN)].scan.symbols);
        for _ in 0..2 {
            assert_eq!(
                session
                    .authored_syntax_status(&captured, stock, None)
                    .unwrap(),
                LuauRequireScanStatus::SyntaxRejected,
            );
        }

        vfs.open_file(stock, "return 1\n", VfsSourceKind::Lua);
        assert_eq!(
            session
                .authored_syntax_status(&vfs.snapshot(), stock, None)
                .unwrap(),
            LuauRequireScanStatus::Checked,
        );
        assert_eq!(session.require_cache.len(), 2);
        assert!(Arc::ptr_eq(
            &session.require_cache[Path::new(MAIN)].scan.symbols,
            &symbols
        ));
    }

    #[test]
    fn luau_session_member_cache_omission_retries_after_releasing_capacity_only() {
        let mut vfs = fixture();
        let mut session = LuauSession::new();
        let snapshot = vfs.snapshot();
        let dep_only = vec![PathBuf::from(DEP)];
        session.require_sites(&snapshot, &dep_only, None).unwrap();
        // Simulate an exhausted accounting budget without constructing
        // megabytes of unrelated syntax purely to trigger this cache policy.
        session
            .require_cache
            .get_mut(Path::new(DEP))
            .unwrap()
            .member_cache_weight = member_usage_details::MAX_MEMBER_CACHE_BYTES;
        let names = paths(DEP);
        let first = session.require_sites(&snapshot, &names, None).unwrap();
        assert!(first[Path::new(MAIN)].member_usage_limited);
        assert!(session.require_cache[Path::new(MAIN)].member_cache_omitted);
        let again = session.require_sites(&snapshot, &names, None).unwrap();
        assert!(Arc::ptr_eq(
            &first[Path::new(MAIN)].member_uses,
            &again[Path::new(MAIN)].member_uses
        ));

        // Release the weighted entry by inventory change. MAIN's immutable
        // version is unchanged, but its omitted actual AST facts must return.
        let restored = session
            .require_sites(&snapshot, &[PathBuf::from(MAIN)], None)
            .unwrap();
        assert!(!restored[Path::new(MAIN)].member_usage_limited);
        assert!(!restored[Path::new(MAIN)].member_uses.is_empty());
        assert!(!session.require_cache[Path::new(MAIN)].member_cache_omitted);
        assert_eq!(
            session.require_cache[Path::new(MAIN)].version,
            snapshot.source_version(Path::new(MAIN)).unwrap()
        );
        vfs.open_file(MAIN, "local x = {}\n", VfsSourceKind::Tua);
        let edited = session
            .require_sites(&vfs.snapshot(), &[PathBuf::from(MAIN)], None)
            .unwrap();
        assert!(edited[Path::new(MAIN)].member_uses.is_empty());
    }

    #[test]
    fn luau_session_delta_recovers_invalid_input_and_replaces_module_identity() {
        let mut vfs = fixture();
        let mut session = LuauSession::new();
        let original = run(&mut session, 1, &vfs.snapshot(), DEP, None).unwrap();
        vfs.open_file(DEP, "local incomplete = (\n", VfsSourceKind::Tua);
        let rejected = run(&mut session, 2, &vfs.snapshot(), DEP, None).unwrap();
        assert_eq!(
            rejected.status,
            LuauStatus::PreflightRejected,
            "{rejected:?}"
        );
        assert_eq!(rejected.accepted_revision, Some(2));
        assert!(rejected.queries.is_empty());
        assert!(!rejected.diagnostics.is_empty());
        vfs.close_file(DEP);
        let recovered = run(&mut session, 3, &vfs.snapshot(), DEP, None).unwrap();
        assert_eq!(recovered.queries, original.queries);
        assert_eq!(recovered.metrics.unwrap().received_sources, 1);

        let new_dep = "src/renamed.luau";
        vfs.remove_file(DEP);
        vfs.set_disk_file(new_dep, NUMBER, VfsSourceKind::Tua);
        let renamed = run(&mut session, 4, &vfs.snapshot(), new_dep, None).unwrap();
        assert_eq!(renamed.queries, original.queries);
        assert_eq!(renamed.imports["Runtime"], PathBuf::from(new_dep));
        assert!(renamed.stamp.source_version(Path::new(DEP)).is_none());
        let metrics = renamed.metrics.unwrap();
        assert_eq!(metrics.received_sources, 1);
        assert_eq!(metrics.removed_sources, 1);
        assert_eq!(metrics.received_edges, 2);
        assert!(metrics.frontend_rebuilt);
        assert!(!metrics.checked_modules.contains(&PathBuf::from(DEP)));
        assert!(metrics.retained_modules <= 2);
    }

    #[test]
    fn luau_session_type_only_runtime_use_and_invalid_require_literal() {
        let mut vfs = fixture();
        let mut session = LuauSession::new();
        vfs.open_file(
            MAIN,
            "--!strict\nlocal Types = require(\"./stats\")\ntype Record = typeof(Types.value)\nreturn 7\n",
            VfsSourceKind::Tua,
        );
        let snapshot = vfs.snapshot();
        let result = session
            .analyze(
                LuauProjectInput {
                    revision: 1,
                    snapshot: &snapshot,
                    source_paths: &paths(DEP),
                    source_overrides: &[],
                    host_modules: &[],
                    allow_incomplete: false,
                    edges: &edges(DEP)[..1],
                    unresolved_requires: &[],
                    definitions: "",
                    settings: &LuauSettings::default(),
                    entry: Path::new(MAIN),
                    queries: &[],
                },
                None,
            )
            .unwrap();
        assert!(result.diagnostics.is_empty(), "{result:?}");
        assert_eq!(result.import_bindings.len(), 1);
        let binding = result.import_bindings[0].binding;
        assert!(result
            .value_uses
            .iter()
            .any(|use_fact| { use_fact.binding == binding && use_fact.type_only }));
        assert!(!result
            .value_uses
            .iter()
            .any(|use_fact| { use_fact.binding == binding && !use_fact.type_only }));

        vfs.open_file(
            MAIN,
            "local invalid = require(\"\\255\")\n",
            VfsSourceKind::Tua,
        );
        let snapshot = vfs.snapshot();
        let scan = session.require_sites(&snapshot, &paths(DEP), None).unwrap();
        let main = &scan[Path::new(MAIN)];
        assert_eq!(main.status, LuauRequireScanStatus::Checked);
        assert!(main.requires.is_empty());
        assert_eq!(main.diagnostics[0].origin, LuauDiagnosticOrigin::Target);
        let result = session
            .analyze(
                LuauProjectInput {
                    revision: 2,
                    snapshot: &snapshot,
                    source_paths: &paths(DEP),
                    source_overrides: &[],
                    host_modules: &[],
                    allow_incomplete: false,
                    edges: &[],
                    unresolved_requires: &[],
                    definitions: "",
                    settings: &LuauSettings::default(),
                    entry: Path::new(MAIN),
                    queries: &[],
                },
                None,
            )
            .unwrap();
        assert_eq!(result.status, LuauStatus::PreflightRejected);
        assert!(result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.origin == LuauDiagnosticOrigin::Target));
    }

    const PROJECTED_MAIN: &str = "src/consumer.tua";
    const PROJECTED_MODULE: &str = "src/legacy.lua";
    const PROJECTED_DECL: &str = "types/legacy.lua";
    const PROJECTED_CONSUMER: &str =
        "--!strict\nlocal Legacy = require(\"legacy\")\nlocal n: number = Legacy.score\nreturn n\n";
    const PROJECTED_LUA: &str = "local marker = 1LL\nreturn {score = 5}\n";

    fn projected_fixture() -> VirtualFileSystem {
        let mut vfs = VirtualFileSystem::default();
        vfs.set_disk_file(PROJECTED_MAIN, PROJECTED_CONSUMER, VfsSourceKind::Tua);
        vfs.set_disk_file(PROJECTED_MODULE, PROJECTED_LUA, VfsSourceKind::Lua);
        vfs.set_disk_file(
            PROJECTED_DECL,
            "-- 🌳\r\n---@field score number\r\nlocal Api = {}\r\nreturn Api\r\n",
            VfsSourceKind::Lua,
        );
        vfs
    }

    fn projection(
        snapshot: &VfsSnapshot,
        authored_type: &str,
        generated_type: &str,
        prefix: &str,
        body: &str,
    ) -> LuauAnalysisSourceOverride {
        let source = snapshot.source(PROJECTED_DECL).unwrap();
        let authored_start = source.find(&format!("score {authored_type}")).unwrap();
        let authored_type_start = authored_start + "score ".len();
        let generated = format!(
            "{prefix}--!strict\nlocal function interface(): {{score: {generated_type}}}\n  {body}\nend\nreturn interface()\n"
        );
        let generated_start = generated.find(&format!("score: {generated_type}")).unwrap();
        let generated_type_start = generated_start + "score: ".len();
        LuauAnalysisSourceOverride {
            role: LuauAnalysisSourceRole::LuaCatsInterface,
            module: PROJECTED_MODULE.into(),
            authored_path: PROJECTED_DECL.into(),
            authored_version: snapshot.source_version(PROJECTED_DECL).unwrap(),
            analysis_source: Arc::from(generated),
            origins: Arc::new(vec![
                LuauProjectionOrigin {
                    authored: authored_start..authored_type_start + authored_type.len(),
                    generated: generated_start..generated_type_start + generated_type.len(),
                    documentation: None,
                },
                LuauProjectionOrigin {
                    authored: authored_type_start..authored_type_start + authored_type.len(),
                    generated: generated_type_start..generated_type_start + generated_type.len(),
                    documentation: None,
                },
            ]),
            requires: Arc::default(),
        }
    }

    fn projected_run(
        session: &mut LuauSession,
        revision: u64,
        snapshot: &VfsSnapshot,
        projection: &LuauAnalysisSourceOverride,
        entry: &str,
        queries: &[LuauQuery],
    ) -> Result<LuauAnalysis, LuauError> {
        session.analyze(
            LuauProjectInput {
                revision,
                snapshot,
                source_paths: &[PROJECTED_MAIN.into(), PROJECTED_MODULE.into()],
                source_overrides: std::slice::from_ref(projection),
                host_modules: &[],
                allow_incomplete: false,
                edges: &[LuauModuleEdge {
                    importer: PROJECTED_MAIN.into(),
                    literal: "legacy".into(),
                    target: PROJECTED_MODULE.into(),
                }],
                unresolved_requires: &[],
                definitions: "",
                settings: &LuauSettings::default(),
                entry: Path::new(entry),
                queries,
            },
            None,
        )
    }

    fn projected_query() -> Vec<LuauQuery> {
        let column = PROJECTED_CONSUMER
            .lines()
            .nth(2)
            .unwrap()
            .find("score")
            .unwrap()
            + 2;
        vec![LuauQuery {
            id: "score".into(),
            position: SourcePosition { line: 3, column },
            operation: None,
            options: None,
            complete: true,
        }]
    }

    #[test]
    fn luau_session_projected_interface_keeps_raw_vfs_and_incremental_native_types() {
        let mut vfs = projected_fixture();
        let snapshot = vfs.snapshot();
        let mut session = LuauSession::new();
        let original = projection(
            &snapshot,
            "number",
            "number",
            "",
            "error(\"analysis-only\")",
        );
        let scans = session
            .require_sites_with_overrides(
                &snapshot,
                &[PROJECTED_MAIN.into(), PROJECTED_MODULE.into()],
                std::slice::from_ref(&original),
                None,
            )
            .unwrap();
        assert_eq!(
            scans[Path::new(PROJECTED_MODULE)].status,
            LuauRequireScanStatus::Checked
        );
        assert!(scans[Path::new(PROJECTED_MODULE)].requires.is_empty());
        assert_eq!(
            scans[Path::new(PROJECTED_MAIN)].requires[0].literal,
            "legacy"
        );
        let result = projected_run(
            &mut session,
            1,
            &snapshot,
            &original,
            PROJECTED_MAIN,
            &projected_query(),
        )
        .unwrap();
        assert_eq!(result.status, LuauStatus::Checked, "{result:?}");
        assert!(result.diagnostics.is_empty());
        assert!(result.projection_diagnostics.is_empty());
        assert_eq!(result.queries[0].ty.as_deref(), Some("number"));
        assert_eq!(
            result.queries[0].completions["score"].as_deref(),
            Some("number")
        );
        assert_eq!(result.entry_role, LuauAnalysisSourceRole::Authored);
        assert_eq!(result.imports["Legacy"], PathBuf::from(PROJECTED_MODULE));
        assert_eq!(
            result.stamp.source_version(Path::new(PROJECTED_DECL)),
            Some(original.authored_version)
        );
        assert_eq!(result.metrics.as_ref().unwrap().received_sources, 2);
        assert_eq!(snapshot.source(PROJECTED_MODULE), Some(PROJECTED_LUA));

        let warm = projected_run(
            &mut session,
            1,
            &snapshot,
            &original,
            PROJECTED_MAIN,
            &projected_query(),
        )
        .unwrap();
        assert_eq!(warm.queries, result.queries);
        assert_eq!(warm.metrics.as_ref().unwrap().received_sources, 0);
        assert!(warm.metrics.unwrap().checked_modules.is_empty());

        // Generated analysis content can change from trusted declaration
        // context without changing the raw VFS identity. Wire version must
        // remain monotonic, while authored stamps remain exact.
        let regenerated = projection(
            &snapshot,
            "number",
            "number",
            "-- regenerated\n",
            "error(\"analysis-only\")",
        );
        assert!(matches!(
            projected_run(
                &mut session,
                1,
                &snapshot,
                &regenerated,
                PROJECTED_MAIN,
                &projected_query()
            ),
            Err(LuauError::Conflict { .. })
        ));
        let changed = projected_run(
            &mut session,
            2,
            &snapshot,
            &regenerated,
            PROJECTED_MAIN,
            &projected_query(),
        )
        .unwrap();
        assert_eq!(changed.queries, result.queries);
        assert_eq!(
            changed.stamp.source_versions(),
            result.stamp.source_versions()
        );
        assert_eq!(changed.metrics.as_ref().unwrap().received_sources, 1);

        // Annotation edit changes the actual exported checker type across
        // the original module identity, not a completion-only approximation.
        vfs.open_file(
            PROJECTED_DECL,
            "-- 🌳\r\n---@field score string\r\nlocal Api = {}\r\nreturn Api\r\n",
            VfsSourceKind::Lua,
        );
        let edited_snapshot = vfs.snapshot();
        let edited = projection(
            &edited_snapshot,
            "string",
            "string",
            "",
            "error(\"analysis-only\")",
        );
        let result_after = projected_run(
            &mut session,
            3,
            &edited_snapshot,
            &edited,
            PROJECTED_MAIN,
            &projected_query(),
        )
        .unwrap();
        assert_eq!(result_after.queries[0].ty.as_deref(), Some("string"));
        assert!(result_after
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.module == Path::new(PROJECTED_MAIN)));
        assert_eq!(result_after.metrics.as_ref().unwrap().received_sources, 1);
        assert!(!result_after.metrics.as_ref().unwrap().frontend_rebuilt);
        assert_eq!(result.queries[0].ty.as_deref(), Some("number"));
        assert!(matches!(
            projected_run(
                &mut session,
                4,
                &edited_snapshot,
                &original,
                PROJECTED_MAIN,
                &[]
            ),
            Err(LuauError::InvalidInput(_))
        ));

        // Interface bodies are generated and may not publish authored query
        // or usage facts. Entry checking without an authored query is valid.
        assert!(matches!(
            projected_run(
                &mut session,
                3,
                &edited_snapshot,
                &edited,
                PROJECTED_MODULE,
                &projected_query()
            ),
            Err(LuauError::InvalidInput(_))
        ));
        let checked_interface = projected_run(
            &mut session,
            3,
            &edited_snapshot,
            &edited,
            PROJECTED_MODULE,
            &[],
        )
        .unwrap();
        assert_eq!(
            checked_interface.entry_role,
            LuauAnalysisSourceRole::LuaCatsInterface
        );
        assert!(checked_interface.value_uses.is_empty());
        assert!(checked_interface.global_uses.is_empty());
        assert!(checked_interface.type_uses.is_empty());
        assert!(checked_interface.import_bindings.is_empty());
    }

    #[test]
    fn luau_session_projection_diagnostics_remap_only_source_backed_origins() {
        let mut vfs = projected_fixture();
        let mut session = LuauSession::new();
        vfs.open_file(
            PROJECTED_DECL,
            "-- 🌳\r\n---@field score Missing\r\nlocal Api = {}\r\nreturn Api\r\n",
            VfsSourceKind::Lua,
        );
        let snapshot = vfs.snapshot();
        let projected = projection(
            &snapshot,
            "Missing",
            "MissingType",
            "",
            "error(\"analysis-only\")",
        );
        let result =
            projected_run(&mut session, 1, &snapshot, &projected, PROJECTED_MAIN, &[]).unwrap();
        let mapped = result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.module == Path::new(PROJECTED_DECL))
            .expect("source-backed declaration diagnostic");
        assert!(mapped.message.contains("MissingType"), "{result:?}");
        let authored_source = snapshot.source(PROJECTED_DECL).unwrap();
        let span = mapped.span.to_source_span(authored_source).unwrap();
        assert_eq!(span.start.line, 2);
        assert_eq!(
            &authored_source.lines().nth(1).unwrap()[span.start.column - 1..span.end.column - 1],
            "Missing"
        );
        assert!(result.projection_diagnostics.is_empty(), "{result:?}");

        // Move the original source without changing its generated semantic
        // content. The cached upstream error must use the new origin, with
        // zero source transfers/checks and an updated VFS stamp.
        vfs.open_file(
            PROJECTED_DECL,
            "-- moved\r\n-- 🌳\r\n---@field score Missing\r\nlocal Api = {}\r\nreturn Api\r\n",
            VfsSourceKind::Lua,
        );
        let moved_snapshot = vfs.snapshot();
        let moved = projection(
            &moved_snapshot,
            "Missing",
            "MissingType",
            "",
            "error(\"analysis-only\")",
        );
        assert_eq!(moved.analysis_source, projected.analysis_source);
        let moved_result = projected_run(
            &mut session,
            2,
            &moved_snapshot,
            &moved,
            PROJECTED_MAIN,
            &[],
        )
        .unwrap();
        let error = moved_result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.module == Path::new(PROJECTED_DECL))
            .unwrap();
        assert_eq!(
            error
                .span
                .to_source_span(moved_snapshot.source(PROJECTED_DECL).unwrap())
                .unwrap()
                .start
                .line,
            3
        );
        assert_eq!(moved_result.metrics.as_ref().unwrap().received_sources, 0);
        assert!(moved_result
            .metrics
            .as_ref()
            .unwrap()
            .checked_modules
            .is_empty());
        assert_ne!(
            moved_result.stamp.source_version(Path::new(PROJECTED_DECL)),
            result.stamp.source_version(Path::new(PROJECTED_DECL))
        );

        let glue = projection(
            &moved_snapshot,
            "Missing",
            "number",
            "",
            "return missing_generated_global",
        );
        let glue_result =
            projected_run(&mut session, 3, &moved_snapshot, &glue, PROJECTED_MAIN, &[]).unwrap();
        let generated = glue_result
            .projection_diagnostics
            .iter()
            .find(|diagnostic| diagnostic.message.contains("missing_generated_global"))
            .expect("explicit generated glue failure");
        assert_eq!(generated.module, PathBuf::from(PROJECTED_MODULE));
        assert_eq!(generated.authored_path, PathBuf::from(PROJECTED_DECL));
        assert!(!glue_result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("missing_generated_global")));

        let mut invalid_edge = glue;
        invalid_edge.analysis_source = Arc::from("return require(\"unqualified\")\n");
        invalid_edge.origins = Arc::new(Vec::new());
        assert!(matches!(
            session.require_sites_with_overrides(
                &moved_snapshot,
                &[PROJECTED_MAIN.into(), PROJECTED_MODULE.into()],
                std::slice::from_ref(&invalid_edge),
                None,
            ),
            Err(LuauError::InvalidInput(_))
        ));
    }

    #[test]
    fn luau_session_require_scan_marks_erased_type_expressions_only() {
        let mut vfs = fixture();
        let mut session = LuauSession::new();
        vfs.open_file(
            MAIN,
            "local Runtime = require(\"stats\")\ntype Schema = typeof(require(\"./stats\"))\nreturn Runtime\n",
            VfsSourceKind::Tua,
        );
        let scans = session
            .require_sites(&vfs.snapshot(), &paths(DEP), None)
            .unwrap();
        let requires = &scans[Path::new(MAIN)].requires;
        assert_eq!(requires.len(), 2);
        assert_eq!(requires[0].literal, "stats");
        assert!(!requires[0].type_only);
        assert_eq!(requires[1].literal, "./stats");
        assert!(requires[1].type_only);
    }

    #[test]
    fn luau_session_preserves_unqualified_domain_reasons_and_diagnostic_codes() {
        let result: WireAnalysis = serde_json::from_str(
            r#"{
            "version":2,"revision":7,"acceptedRevision":7,"status":"domain-unqualified",
            "domainProjectionStats":{"unqualifiedEvents":[{
                "bus":"bus","event":"changed","module":"src/main.tua",
                "span":{"start":[1,2],"end":[1,9]},"reason":"synthetic SCC"
            }]},
            "diagnostics":[{
                "module":"src/main.tua","origin":"domain","code":"TL5005",
                "span":{"start":[1,2],"end":[1,9]},"message":"conflict"
            }]
        }"#,
        )
        .unwrap();
        assert_eq!(result.status, LuauStatus::DomainUnqualified);
        assert_eq!(
            result.domain_projection_stats.unqualified_events[0].reason,
            "synthetic SCC"
        );
        assert_eq!(result.diagnostics[0].code.as_deref(), Some("TL5005"));
        assert!(result.queries.is_empty());
    }

    #[test]
    fn luau_session_config_metadata_and_byte_positions() {
        let config =
            parse_config(r#"{"languageMode":"strict","aliases":{"Utils":"./utils"}}"#).unwrap();
        assert_eq!(config.status, LuauConfigStatus::Checked, "{config:?}");
        assert_eq!(config.mode, Some(LuauStrictness::Strict));
        assert_eq!(config.aliases["utils"], "./utils");
        assert_eq!(config.alias_original_case["utils"], "Utils");
        assert!(config.unsupported_settings.is_empty());
        let inherited = parse_config(r#"{"aliases":{"Utils":"./utils"}}"#).unwrap();
        assert_eq!(inherited.mode, None);
        assert_eq!(
            parse_config("{").unwrap().status,
            LuauConfigStatus::ConfigRejected
        );
        let source = "local s = \"🌳\"\r\nreturn s\r\n";
        let pos = SourcePosition {
            line: 1,
            column: 13,
        };
        let byte_pos = LuauBytePosition::from_source_position(source, pos).unwrap();
        assert_eq!(byte_pos.to_source_position(source), Some(pos));
        assert!(LuauBytePosition(0, 12).to_source_position(source).is_none());
        assert_eq!(
            LuauBytePosition(2, 0).to_source_position(source),
            Some(SourcePosition { line: 3, column: 1 })
        );
    }

    #[test]
    fn luau_session_settings_delta_preserves_explicit_source_directives() {
        let mut vfs = VirtualFileSystem::default();
        let main = PathBuf::from(MAIN);
        vfs.set_disk_file(&main, "return missing_global\n", VfsSourceKind::Tua);
        let mut session = LuauSession::new();
        let mut settings = LuauSettings::default();
        let snapshot = vfs.snapshot();
        let mut analyze = |revision, settings: &LuauSettings, snapshot: &VfsSnapshot| {
            session
                .analyze(
                    LuauProjectInput {
                        revision,
                        snapshot,
                        source_paths: std::slice::from_ref(&main),
                        source_overrides: &[],
                        host_modules: &[],
                        allow_incomplete: false,
                        edges: &[],
                        unresolved_requires: &[],
                        definitions: "",
                        settings,
                        entry: &main,
                        queries: &[],
                    },
                    None,
                )
                .unwrap()
        };
        let strict = analyze(1, &settings, &snapshot);
        assert!(!strict.diagnostics.is_empty(), "{strict:?}");
        settings
            .module_strictness
            .insert(main.clone(), LuauStrictness::Nocheck);
        let relaxed = analyze(2, &settings, &snapshot);
        assert!(relaxed.diagnostics.is_empty(), "{relaxed:?}");
        assert_eq!(relaxed.metrics.as_ref().unwrap().received_sources, 0);
        assert!(relaxed.metrics.unwrap().frontend_rebuilt);
        vfs.open_file(
            &main,
            "--!strict\nreturn missing_global\n",
            VfsSourceKind::Tua,
        );
        let strict_directive = analyze(3, &settings, &vfs.snapshot());
        assert!(
            !strict_directive.diagnostics.is_empty(),
            "{strict_directive:?}"
        );
    }
    #[test]
    fn luau_session_virtual_host_module_uses_real_types_and_owned_delta() {
        let mut vfs = VirtualFileSystem::default();
        let source = "--!strict\nlocal bit = require(\"bit\")\nlocal result: number = bit.bor(1, 2)\nreturn result\n";
        vfs.set_disk_file(MAIN, source, VfsSourceKind::Tua);
        let snapshot = vfs.snapshot();
        let host_path = PathBuf::from("@tua-host-modules/bit.luau");
        let paths = [PathBuf::from(MAIN)];
        let edges = [LuauModuleEdge {
            importer: MAIN.into(),
            literal: "bit".into(),
            target: host_path.clone(),
        }];
        let mut session = LuauSession::new();
        let analyze = |session: &mut LuauSession, revision, host: &LuauHostModuleSource| {
            session.analyze(
                LuauProjectInput {
                    revision,
                    snapshot: &snapshot,
                    source_paths: &paths,
                    source_overrides: &[],
                    host_modules: std::slice::from_ref(host),
                    allow_incomplete: false,
                    edges: &edges,
                    unresolved_requires: &[],
                    definitions: "",
                    settings: &LuauSettings::default(),
                    entry: Path::new(MAIN),
                    queries: &[],
                },
                None,
            )
        };
        let mut host = LuauHostModuleSource {
            module: host_path.clone(),
            analysis_source: Arc::from(
                "--!strict\nreturn { bor = function(a: number, b: number): number return 0 end }",
            ),
        };
        let first = analyze(&mut session, 1, &host).unwrap();
        assert_eq!(first.status, LuauStatus::Checked, "{first:?}");
        assert!(first.diagnostics.is_empty(), "{first:?}");
        assert_eq!(first.imports.get("bit"), Some(&host_path));
        assert!(first.stamp.source_version(&host_path).is_none());
        assert_eq!(first.metrics.as_ref().unwrap().received_sources, 2);
        let warm = analyze(&mut session, 1, &host).unwrap();
        assert_eq!(warm.metrics.as_ref().unwrap().received_sources, 0);

        host.analysis_source = Arc::from(
            "--!strict\nreturn { bor = function(a: number, b: number): string return \"wrong\" end }",
        );
        assert!(matches!(
            analyze(&mut session, 1, &host),
            Err(LuauError::Conflict { .. })
        ));
        let changed = analyze(&mut session, 2, &host).unwrap();
        assert_eq!(changed.metrics.as_ref().unwrap().received_sources, 1);
        assert!(
            changed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.module == Path::new(MAIN)
                    && diagnostic.origin == LuauDiagnosticOrigin::Type),
            "{changed:?}"
        );
        assert_eq!(
            changed.stamp.source_versions(),
            first.stamp.source_versions()
        );
    }
    #[test]
    fn luau_session_editor_recovery_retains_real_upstream_completion_and_blocks_type_functions() {
        let mut vfs = VirtualFileSystem::default();
        let source = "--!strict\nlocal dep = require(\"stats\")\nlocal value = dep.\n";
        vfs.set_disk_file(MAIN, source, VfsSourceKind::Tua);
        vfs.set_disk_file(DEP, NUMBER, VfsSourceKind::Tua);
        let mut session = LuauSession::new();
        let analyze = |session: &mut LuauSession,
                       revision,
                       snapshot: &VfsSnapshot,
                       allow_incomplete,
                       queries: &[LuauQuery]| {
            session
                .analyze(
                    LuauProjectInput {
                        revision,
                        snapshot,
                        source_paths: &paths(DEP),
                        source_overrides: &[],
                        host_modules: &[],
                        allow_incomplete,
                        edges: &[LuauModuleEdge {
                            importer: MAIN.into(),
                            literal: "stats".into(),
                            target: DEP.into(),
                        }],
                        unresolved_requires: &[],
                        definitions: "",
                        settings: &LuauSettings {
                            domain_projection: LuauDomainProjection::SignalsIndex,
                            ..LuauSettings::default()
                        },
                        entry: Path::new(MAIN),
                        queries,
                    },
                    None,
                )
                .unwrap()
        };
        let snapshot = vfs.snapshot();
        let query = LuauQuery {
            id: "partial".into(),
            position: SourcePosition {
                line: 3,
                column: source.lines().nth(2).unwrap().chars().count() + 1,
            },
            operation: None,
            options: None,
            complete: true,
        };
        let recovered = analyze(
            &mut session,
            1,
            &snapshot,
            true,
            std::slice::from_ref(&query),
        );
        assert_eq!(recovered.status, LuauStatus::Checked, "{recovered:?}");
        assert!(recovered
            .diagnostics
            .iter()
            .any(|error| error.origin == LuauDiagnosticOrigin::Syntax));
        assert!(
            recovered.queries[0].completions.contains_key("Record")
                || recovered.queries[0].completions.contains_key("value"),
            "{recovered:?}"
        );
        let strict = analyze(&mut session, 1, &snapshot, false, &[]);
        assert_eq!(strict.status, LuauStatus::PreflightRejected, "{strict:?}");

        vfs.set_disk_file(
            MAIN,
            "type function NeverRun() return types.number end\nlocal incomplete = .\n",
            VfsSourceKind::Tua,
        );
        let blocked = analyze(&mut session, 2, &vfs.snapshot(), true, &[]);
        assert_eq!(blocked.status, LuauStatus::PreflightRejected, "{blocked:?}");
        assert!(
            blocked
                .diagnostics
                .iter()
                .any(|error| error.origin == LuauDiagnosticOrigin::Target
                    && error.message.contains("type functions")),
            "{blocked:?}"
        );
    }
}
