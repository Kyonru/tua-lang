//! Source-backed rendering of pinned Luau AST/CST lowering operations.
//!
//! The upstream extractor owns syntax recipes; the shared semantic/target
//! host owns their qualification. This module only validates and applies
//! ordered, disjoint edits to the exact original UTF-8 source, retaining
//! exact copied bytes and explicit generated anchors. No diff matching,
//! secondary type inference, runtime execution or filesystem operations.

use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::source_text::SourcePositionIndex;
use crate::SourceSpan;

use super::{LoweringKind, LuaEmission, LuaLineProvenance};

mod compose;
pub use compose::compose_luau_operations;

const PLAN_VERSION: u32 = 1;
const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_PLAN_BYTES: usize = 32 * 1024 * 1024;
const MAX_EMITTED_BYTES: usize = 16 * 1024 * 1024;
const MAX_EMITTED_LINES: usize = 1024 * 1024;
const MAX_OPERATIONS: usize = 131_072;
const MAX_SEGMENTS: usize = 262_144;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauOperationKind {
    EraseType,
    Cast,
    CompoundAssignment,
    IfExpression,
    Continue,
    ContinueLocal,
    ContinueHoist,
    Interpolation,
    NumberLiteral,
    StringEscape,
    FloorDivision,
    RuntimePrelude,
    VectorFusion,
    // Tua host operations share the same authored-range renderer.
    HostImport,
    DomainArgument,
    CanonicalRequire,
    TypeOnlyImport,
    LuacatsAnnotation,
}

impl LuauOperationKind {
    fn lowering(self) -> LoweringKind {
        match self {
            Self::EraseType => LoweringKind::TypeErasure,
            Self::Cast => LoweringKind::TypeCast,
            Self::CompoundAssignment => LoweringKind::CompoundAssignment,
            Self::IfExpression => LoweringKind::IfExpression,
            Self::Continue => LoweringKind::Continue,
            Self::ContinueLocal => LoweringKind::ContinueLocal,
            Self::ContinueHoist => LoweringKind::ContinueHoist,
            Self::Interpolation => LoweringKind::Interpolation,
            Self::NumberLiteral => LoweringKind::NumberLiteral,
            Self::StringEscape => LoweringKind::StringEscape,
            Self::FloorDivision => LoweringKind::FloorDivision,
            Self::RuntimePrelude => LoweringKind::RuntimePrelude,
            Self::VectorFusion => LoweringKind::VectorFusion,
            Self::HostImport | Self::DomainArgument => LoweringKind::BuiltinCall,
            Self::CanonicalRequire | Self::TypeOnlyImport => LoweringKind::Import,
            Self::LuacatsAnnotation => LoweringKind::Annotation,
        }
    }
}

/// Replacement segments refer directly to the original authored bytes. The
/// extractor may reorder or duplicate a source fragment within its consumed
/// operation (e.g. a simple compound assignment's identifier).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauEmissionPart {
    SourceCopy(Range<usize>),
    Generated {
        text: String,
        anchor: Option<Range<usize>>,
        kind: LuauOperationKind,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauLoweringOperation {
    pub kind: LuauOperationKind,
    /// Consumed original byte range. Zero-width ranges are insertions.
    pub range: Range<usize>,
    pub segments: Vec<LuauEmissionPart>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum LuauPlanStatus {
    Checked,
    SyntaxRejected,
    TargetRejected,
    CompilerRejected,
    ExtractorError,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum LuauLoweringDiagnosticOrigin {
    Syntax,
    Compiler,
    Target,
}

/// Pinned native coordinates: zero-based line and UTF-8 byte columns.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub struct LuauOperationSpan {
    pub start: [usize; 2],
    pub end: [usize; 2],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauLoweringDiagnostic {
    pub origin: LuauLoweringDiagnosticOrigin,
    pub message: String,
    pub range: Option<Range<usize>>,
    pub source_span: Option<SourceSpan>,
    pub native_span: LuauOperationSpan,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum LuauRequirementKind {
    GenericForIterator,
    StandardRuntimeHelper,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
pub enum LuauStandardRuntimeHelper {
    #[serde(rename = "tostring")]
    ToString,
    #[serde(rename = "math.floor")]
    MathFloor,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauLoweringRequirement {
    pub kind: LuauRequirementKind,
    /// Exact standard runtime binding requested by the syntax-backed plan.
    pub helper: Option<LuauStandardRuntimeHelper>,
    pub range: Range<usize>,
    pub source_span: SourceSpan,
}

impl LuauLoweringRequirement {
    fn identity(
        &self,
    ) -> (
        LuauRequirementKind,
        Option<LuauStandardRuntimeHelper>,
        usize,
        usize,
    ) {
        (self.kind, self.helper, self.range.start, self.range.end)
    }
}

/// Owned operation plan bound to the exact authored text that was parsed.
/// Applying it to another revision, even one with identical length, fails.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauOperationPlan {
    source: Arc<str>,
    pub status: LuauPlanStatus,
    pub diagnostics: Vec<LuauLoweringDiagnostic>,
    pub requirements: Vec<LuauLoweringRequirement>,
    pub operations: Vec<LuauLoweringOperation>,
    /// Optional exact source-derived LuaCATS/documentation insertions.
    pub annotations: Vec<LuauLoweringOperation>,
    pub message: Option<String>,
}

impl LuauOperationPlan {
    pub fn source(&self) -> &str {
        &self.source
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauLoweringError {
    NativeExtraction(String),
    PlanDecode(String),
    PlanVersion(u32),
    PlanRejected(LuauPlanStatus),
    SnapshotMismatch,
    MissingRequirement(LuauLoweringRequirement),
    UnexpectedQualification(LuauLoweringRequirement),
    ResourceLimit(&'static str),
    InvalidRange {
        range: Range<usize>,
        source_len: usize,
    },
    InvalidUtf8Boundary {
        offset: usize,
    },
    InvalidCrLfBoundary {
        offset: usize,
    },
    SpanMismatch {
        range: Range<usize>,
    },
    Overlap {
        previous: Range<usize>,
        next: Range<usize>,
    },
    OutOfOrder {
        previous: Range<usize>,
        next: Range<usize>,
    },
    CopyOutsideOperation {
        operation: Range<usize>,
        copy: Range<usize>,
    },
    AnchorOutsideOperation {
        operation: Range<usize>,
        anchor: Range<usize>,
    },
    MissingAnchor {
        kind: LuauOperationKind,
    },
    InvalidPrelude,
    NestedOperationSplit {
        parent: Range<usize>,
        child: Range<usize>,
        copy: Range<usize>,
    },
    NestedOperationLost {
        parent: Range<usize>,
        child: Range<usize>,
    },
    NestedOperationDuplicated {
        parent: Range<usize>,
        child: Range<usize>,
    },
    NestedErasureConflict {
        parent: Range<usize>,
        child: Range<usize>,
    },
}

impl fmt::Display for LuauLoweringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NativeExtraction(message) => {
                write!(f, "native Luau lowering extraction failed: {message}")
            }
            Self::PlanDecode(message) => write!(f, "invalid Luau lowering plan: {message}"),
            Self::PlanVersion(version) => {
                write!(f, "unsupported Luau lowering plan version {version}")
            }
            Self::PlanRejected(status) => write!(f, "Luau lowering plan did not pass: {status:?}"),
            Self::SnapshotMismatch => {
                f.write_str("Luau lowering plan is for a different authored source")
            }
            Self::MissingRequirement(requirement) => write!(
                f,
                "unqualified Luau target requirement {:?} at {:?}",
                requirement.kind, requirement.range
            ),
            Self::UnexpectedQualification(requirement) => write!(
                f,
                "qualification for an unknown Luau target requirement {:?} at {:?}",
                requirement.kind, requirement.range
            ),
            Self::ResourceLimit(limit) => write!(f, "Luau lowering exceeds {limit}"),
            Self::InvalidRange { range, source_len } => write!(
                f,
                "Luau lowering range {range:?} is outside source length {source_len}"
            ),
            Self::InvalidUtf8Boundary { offset } => {
                write!(f, "Luau lowering offset {offset} splits UTF-8")
            }
            Self::InvalidCrLfBoundary { offset } => {
                write!(f, "Luau lowering offset {offset} splits CRLF")
            }
            Self::SpanMismatch { range } => {
                write!(f, "native Luau span disagrees with source range {range:?}")
            }
            Self::Overlap { previous, next } => write!(
                f,
                "Luau lowering operations overlap: {previous:?}, {next:?}"
            ),
            Self::OutOfOrder { previous, next } => write!(
                f,
                "Luau lowering operations out of source order: {previous:?}, {next:?}"
            ),
            Self::CopyOutsideOperation { operation, copy } => write!(
                f,
                "Luau source copy {copy:?} escapes operation {operation:?}"
            ),
            Self::AnchorOutsideOperation { operation, anchor } => write!(
                f,
                "Luau generated anchor {anchor:?} escapes operation {operation:?}"
            ),
            Self::MissingAnchor { kind } => write!(
                f,
                "Luau generated {kind:?} segment requires an authored anchor"
            ),
            Self::InvalidPrelude => {
                f.write_str("unmapped runtime prelude must be an insertion at module start")
            }
            Self::NestedOperationSplit { parent, child, copy } => write!(
                f, "nested lowering {child:?} is split by source copy {copy:?} in {parent:?}"
            ),
            Self::NestedOperationLost { parent, child } => write!(
                f, "nested lowering {child:?} has no unique source-copy location in {parent:?}"
            ),
            Self::NestedOperationDuplicated { parent, child } => write!(
                f, "nested lowering {child:?} would be duplicated by {parent:?}"
            ),
            Self::NestedErasureConflict { parent, child } => write!(
                f, "type-only import erasure {parent:?} cannot consume unqualified operation {child:?}"
            ),
        }
    }
}

impl std::error::Error for LuauLoweringError {}

#[derive(Deserialize)]
struct WirePlan {
    version: u32,
    status: LuauPlanStatus,
    diagnostics: Vec<WireDiagnostic>,
    requirements: Vec<WireRequirement>,
    operations: Vec<WireOperation>,
    #[serde(default)]
    annotations: Vec<WireOperation>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct WireDiagnostic {
    origin: LuauLoweringDiagnosticOrigin,
    message: String,
    range: Option<[usize; 2]>,
    span: LuauOperationSpan,
}

#[derive(Deserialize)]
struct WireRequirement {
    kind: LuauRequirementKind,
    helper: Option<LuauStandardRuntimeHelper>,
    range: [usize; 2],
    span: LuauOperationSpan,
}

#[derive(Deserialize)]
struct WireOperation {
    kind: LuauOperationKind,
    range: [usize; 2],
    span: LuauOperationSpan,
    segments: Vec<WirePart>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WirePart {
    SourceCopy(WireCopy),
    Generated(WireGenerated),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCopy {
    copy: [usize; 2],
    span: LuauOperationSpan,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireGenerated {
    text: String,
    kind: LuauOperationKind,
    anchor: Option<[usize; 2]>,
    span: Option<LuauOperationSpan>,
}

fn range([start, end]: [usize; 2]) -> Range<usize> {
    start..end
}

fn within(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn validate_boundary(source: &str, offset: usize) -> Result<(), LuauLoweringError> {
    if !source.is_char_boundary(offset) {
        return Err(LuauLoweringError::InvalidUtf8Boundary { offset });
    }
    let bytes = source.as_bytes();
    if offset > 0 && bytes.get(offset - 1) == Some(&b'\r') && bytes.get(offset) == Some(&b'\n') {
        return Err(LuauLoweringError::InvalidCrLfBoundary { offset });
    }
    Ok(())
}

fn validate_range(source: &str, range: &Range<usize>) -> Result<(), LuauLoweringError> {
    if range.start > range.end || range.end > source.len() {
        return Err(LuauLoweringError::InvalidRange {
            range: range.clone(),
            source_len: source.len(),
        });
    }
    validate_boundary(source, range.start)?;
    validate_boundary(source, range.end)
}

struct ByteLines<'a> {
    source: &'a str,
    starts: Vec<usize>,
}

impl<'a> ByteLines<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            starts: std::iter::once(0)
                .chain(source.match_indices('\n').map(|(index, _)| index + 1))
                .collect(),
        }
    }

    fn position(&self, offset: usize) -> [usize; 2] {
        let line = self.starts.partition_point(|start| *start <= offset) - 1;
        [line, offset - self.starts[line]]
    }

    fn offset(&self, [line, column]: [usize; 2]) -> Option<usize> {
        let start = *self.starts.get(line)?;
        let offset = start.checked_add(column)?;
        let next = self
            .starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.source.len());
        if offset > next || self.position(offset) != [line, column] {
            return None;
        }
        validate_boundary(self.source, offset).ok()?;
        Some(offset)
    }

    fn span(&self, range: &Range<usize>) -> LuauOperationSpan {
        LuauOperationSpan {
            start: self.position(range.start),
            end: self.position(range.end),
        }
    }

    fn verify(
        &self,
        range: &Range<usize>,
        span: LuauOperationSpan,
    ) -> Result<(), LuauLoweringError> {
        validate_range(self.source, range)?;
        if self.span(range) != span {
            return Err(LuauLoweringError::SpanMismatch {
                range: range.clone(),
            });
        }
        Ok(())
    }

    fn range(&self, span: LuauOperationSpan) -> Option<Range<usize>> {
        let start = self.offset(span.start)?;
        let end = self.offset(span.end)?;
        (start <= end).then_some(start..end)
    }
}

fn scalar_span(index: &SourcePositionIndex, range: &Range<usize>) -> SourceSpan {
    SourceSpan {
        start: index.position(range.start),
        end: index.position(range.end),
    }
}

/// Pure pinned native AST/CST extraction. The native allocation owns its
/// complete UTF-8 plan and is released before any semantic qualification or
/// rendering. This bounded parse/compile-legality call never executes source.
pub fn extract_luau_operation_plan(source: &str) -> Result<LuauOperationPlan, LuauLoweringError> {
    extract_luau_operation_plan_with_annotations(source, false)
}

pub fn extract_luau_operation_plan_with_annotations(
    source: &str,
    annotations: bool,
) -> Result<LuauOperationPlan, LuauLoweringError> {
    extract_luau_operation_plan_with_fusions(source, annotations, None)
}

/// Parse-only target syntax composition with optional trusted checked Vec2
/// recipes. The ordinary upstream semantic session remains their sole source.
pub(super) fn extract_luau_operation_plan_with_fusions(
    source: &str,
    annotations: bool,
    fusions: Option<&crate::analysis::luau_spike::LuauVectorFusions>,
) -> Result<LuauOperationPlan, LuauLoweringError> {
    use std::ffi::{c_char, CStr};
    use std::ptr::NonNull;

    unsafe extern "C" {
        fn tua_luau_lowering_plan(input: *const c_char, length: usize) -> *mut c_char;
        fn tua_luau_lowering_plan_luacats(input: *const c_char, length: usize) -> *mut c_char;
        fn tua_luau_lowering_plan_with_fusions(
            input: *const c_char,
            length: usize,
            facts: *const c_char,
            facts_length: usize,
            annotations: bool,
        ) -> *mut c_char;
        fn tua_luau_spike_free(result: *mut c_char);
    }

    struct OwnedPlan(NonNull<c_char>);
    impl Drop for OwnedPlan {
        fn drop(&mut self) {
            // SAFETY: the pinned native ABI allocated this complete owned
            // response; this guard releases it exactly once.
            unsafe { tua_luau_spike_free(self.0.as_ptr()) }
        }
    }

    if source.len() > MAX_SOURCE_BYTES {
        return Err(LuauLoweringError::ResourceLimit(
            "1 MiB authored source limit",
        ));
    }
    let facts = fusions
        .filter(|facts| !facts.operations.is_empty())
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|error| LuauLoweringError::NativeExtraction(error.to_string()))?;
    if facts
        .as_ref()
        .is_some_and(|facts| facts.len() > MAX_PLAN_BYTES)
    {
        return Err(LuauLoweringError::ResourceLimit("32 MiB Vec2 recipe limit"));
    }
    let response = OwnedPlan(
        NonNull::new(unsafe {
            if let Some(facts) = facts.as_ref() {
                tua_luau_lowering_plan_with_fusions(
                    source.as_ptr().cast(),
                    source.len(),
                    facts.as_ptr().cast(),
                    facts.len(),
                    annotations,
                )
            } else if annotations {
                tua_luau_lowering_plan_luacats(source.as_ptr().cast(), source.len())
            } else {
                tua_luau_lowering_plan(source.as_ptr().cast(), source.len())
            }
        })
        .ok_or_else(|| LuauLoweringError::NativeExtraction("no owned plan returned".into()))?,
    );
    // SAFETY: the pinned response is a NUL-terminated allocation with a
    // native 32 MiB bound. Decode while its owner is still alive.
    let bytes = unsafe { CStr::from_ptr(response.0.as_ptr()) }.to_bytes();
    decode_luau_operation_plan(source, bytes)
}

/// Decode and validate the pinned extractor response. Native spans must agree
/// exactly with their absolute source byte ranges; malformed syntax reports
/// without a valid range remain explicit diagnostics, never guessed locations.
pub fn decode_luau_operation_plan(
    source: &str,
    json: &[u8],
) -> Result<LuauOperationPlan, LuauLoweringError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(LuauLoweringError::ResourceLimit(
            "1 MiB authored source limit",
        ));
    }
    if json.len() > MAX_PLAN_BYTES {
        return Err(LuauLoweringError::ResourceLimit(
            "32 MiB operation plan limit",
        ));
    }
    let wire: WirePlan = serde_json::from_slice(json)
        .map_err(|error| LuauLoweringError::PlanDecode(error.to_string()))?;
    if wire.version != PLAN_VERSION {
        return Err(LuauLoweringError::PlanVersion(wire.version));
    }
    if wire.operations.len().saturating_add(wire.annotations.len()) > MAX_OPERATIONS
        || wire.requirements.len() > MAX_OPERATIONS
        || wire.diagnostics.len() > MAX_OPERATIONS
    {
        return Err(LuauLoweringError::ResourceLimit(
            "operation/requirement/diagnostic count limit",
        ));
    }
    let lines = ByteLines::new(source);
    let positions = SourcePositionIndex::new(source);
    let mut diagnostics = Vec::new();
    for item in wire.diagnostics {
        let authored = if let Some(value) = item.range {
            let range = range(value);
            lines.verify(&range, item.span)?;
            Some(range)
        } else {
            lines.range(item.span)
        };
        diagnostics.push(LuauLoweringDiagnostic {
            origin: item.origin,
            message: item.message,
            source_span: authored
                .as_ref()
                .map(|range| scalar_span(&positions, range)),
            range: authored,
            native_span: item.span,
        });
    }
    let mut requirements = Vec::new();
    for item in wire.requirements {
        let range = range(item.range);
        lines.verify(&range, item.span)?;
        if (item.kind == LuauRequirementKind::StandardRuntimeHelper) != item.helper.is_some() {
            return Err(LuauLoweringError::PlanDecode(
                "standard-runtime-helper requirement must identify its exact standard binding"
                    .into(),
            ));
        }
        requirements.push(LuauLoweringRequirement {
            kind: item.kind,
            helper: item.helper,
            source_span: scalar_span(&positions, &range),
            range,
        });
    }
    let mut pieces = 0usize;
    let mut decode_operations =
        |items: Vec<WireOperation>| -> Result<Vec<LuauLoweringOperation>, LuauLoweringError> {
            let mut operations = Vec::new();
            for item in items {
                let operation_range = range(item.range);
                lines.verify(&operation_range, item.span)?;
                pieces = pieces.saturating_add(item.segments.len());
                if pieces > MAX_SEGMENTS {
                    return Err(LuauLoweringError::ResourceLimit(
                        "operation segment count limit",
                    ));
                }
                let mut segments = Vec::new();
                for part in item.segments {
                    segments.push(match part {
                        WirePart::SourceCopy(WireCopy { copy, span }) => {
                            let copy = range(copy);
                            lines.verify(&copy, span)?;
                            LuauEmissionPart::SourceCopy(copy)
                        }
                        WirePart::Generated(WireGenerated {
                            text,
                            kind,
                            anchor,
                            span,
                        }) => {
                            let anchor = match (anchor, span) {
                                (Some(anchor), Some(span)) => {
                                    let anchor = range(anchor);
                                    lines.verify(&anchor, span)?;
                                    Some(anchor)
                                }
                                (None, None) => None,
                                _ => {
                                    return Err(LuauLoweringError::PlanDecode(
                                        "generated anchor/span presence mismatch".into(),
                                    ))
                                }
                            };
                            LuauEmissionPart::Generated { text, kind, anchor }
                        }
                    });
                }
                operations.push(LuauLoweringOperation {
                    kind: item.kind,
                    range: operation_range,
                    segments,
                });
            }
            validate_operations(source, &operations)?;
            Ok(operations)
        };
    let operations = decode_operations(wire.operations)?;
    let annotations = decode_operations(wire.annotations)?;
    if annotations.iter().any(|operation| {
        operation.kind != LuauOperationKind::LuacatsAnnotation
            || !operation.range.is_empty()
            || operation.segments.iter().any(|segment| {
                !matches!(
                    segment,
                    LuauEmissionPart::Generated {
                        anchor: Some(_),
                        kind: LuauOperationKind::LuacatsAnnotation,
                        ..
                    }
                )
            })
    }) {
        return Err(LuauLoweringError::PlanDecode(
            "Invalid LuaCATS annotation operation".into(),
        ));
    }
    Ok(LuauOperationPlan {
        source: Arc::from(source),
        status: wire.status,
        diagnostics,
        requirements,
        operations,
        annotations,
        message: wire.message,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LuauMappingOrigin {
    Copied,
    Generated,
}

/// Half-open absolute byte ranges. A copied segment has equal source and
/// generated lengths; a generated segment has an optional semantic anchor
/// (not an interpolatable range). Unmapped runtime prelude has no source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauSourceMapping {
    pub generated: Range<usize>,
    pub source: Option<Range<usize>>,
    pub origin: LuauMappingOrigin,
    pub lowering: LoweringKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauOriginAt {
    Copied {
        source_byte: usize,
    },
    Generated {
        anchor: Option<Range<usize>>,
        lowering: LoweringKind,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauGeneratedAtSource {
    Copied {
        generated_byte: usize,
    },
    Anchored {
        generated: Range<usize>,
        lowering: LoweringKind,
    },
}

/// Existing artifact plus exact byte origins. The line provenance preserves
/// current traceback consumers; generated-only unmapped lines are omitted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauEmission {
    pub lua: LuaEmission,
    pub mappings: Vec<LuauSourceMapping>,
    source: Arc<str>,
}

impl LuauEmission {
    pub fn authored_source(&self) -> &str {
        &self.source
    }

    /// Exact half-open output-byte query. Copied text maps one-to-one,
    /// generated text maps to its whole anchor, and EOF is not a segment.
    pub fn origin_at_generated_byte(&self, byte: usize) -> Option<LuauOriginAt> {
        let index = self
            .mappings
            .partition_point(|mapping| mapping.generated.end <= byte);
        let mapping = self.mappings.get(index)?;
        if !mapping.generated.contains(&byte) {
            return None;
        }
        Some(match mapping.origin {
            LuauMappingOrigin::Copied => LuauOriginAt::Copied {
                source_byte: mapping.source.as_ref()?.start + byte - mapping.generated.start,
            },
            LuauMappingOrigin::Generated => LuauOriginAt::Generated {
                anchor: mapping.source.clone(),
                lowering: mapping.lowering,
            },
        })
    }

    /// One source byte can map to multiple copied occurrences and generated
    /// anchors; erased source has no origin unless explicitly anchored.
    pub fn generated_at_source_byte(&self, byte: usize) -> Vec<LuauGeneratedAtSource> {
        self.mappings
            .iter()
            .filter_map(|mapping| {
                let source = mapping.source.as_ref()?;
                if !source.contains(&byte) && !(source.is_empty() && source.start == byte) {
                    return None;
                }
                Some(match mapping.origin {
                    LuauMappingOrigin::Copied => LuauGeneratedAtSource::Copied {
                        generated_byte: mapping.generated.start + byte - source.start,
                    },
                    LuauMappingOrigin::Generated => LuauGeneratedAtSource::Anchored {
                        generated: mapping.generated.clone(),
                        lowering: mapping.lowering,
                    },
                })
            })
            .collect()
    }

    /// Standard v3 source-map points at exact segment and generated line
    /// starts. Columns are zero-based UTF-16, lines one-based. A generated
    /// runtime prelude point has no source (one-field unmapped v3 segment).
    /// Full intra-segment byte precision remains available above.
    pub fn debugger_points(&self) -> Vec<LuauDebuggerMappingPoint> {
        let positions = Utf16SourceIndex::new(&self.source);
        let mut points = Vec::new();
        let mut line = 1;
        let mut column = 0;
        for mapping in &self.mappings {
            let text = &self.lua.code[mapping.generated.clone()];
            let make_point = |offset: usize, line: usize, column: usize| {
                let source = mapping.source.as_ref().map(|range| {
                    let byte = if mapping.origin == LuauMappingOrigin::Copied {
                        range.start + offset
                    } else {
                        range.start
                    };
                    positions.position(byte)
                });
                LuauDebuggerMappingPoint {
                    generated_line: line,
                    generated_column: column,
                    source,
                }
            };
            points.push(make_point(0, line, column));
            for (offset, character) in text.char_indices() {
                if character == '\n' {
                    line += 1;
                    column = 0;
                    if offset + 1 < text.len() {
                        points.push(make_point(offset + 1, line, column));
                    }
                } else {
                    column += character.len_utf16();
                }
            }
        }
        points
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LuauDebuggerSourcePoint {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LuauDebuggerMappingPoint {
    pub generated_line: usize,
    pub generated_column: usize,
    pub source: Option<LuauDebuggerSourcePoint>,
}

struct Utf16SourceIndex {
    bytes: Vec<usize>,
    units: Vec<usize>,
    line_chars: Vec<usize>,
}

impl Utf16SourceIndex {
    fn new(source: &str) -> Self {
        let mut bytes = Vec::new();
        let mut units = Vec::new();
        let mut line_chars = vec![0];
        let mut unit = 0;
        for (index, (byte, character)) in source.char_indices().enumerate() {
            bytes.push(byte);
            units.push(unit);
            unit += character.len_utf16();
            if character == '\n' {
                line_chars.push(index + 1);
            }
        }
        bytes.push(source.len());
        units.push(unit);
        Self {
            bytes,
            units,
            line_chars,
        }
    }

    fn position(&self, byte: usize) -> LuauDebuggerSourcePoint {
        let index = self
            .bytes
            .binary_search(&byte)
            .expect("validated mapping byte boundary");
        let line = self.line_chars.partition_point(|start| *start <= index) - 1;
        LuauDebuggerSourcePoint {
            line: line + 1,
            column: self.units[index] - self.units[self.line_chars[line]],
        }
    }
}

fn validate_operations(
    source: &str,
    operations: &[LuauLoweringOperation],
) -> Result<(), LuauLoweringError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(LuauLoweringError::ResourceLimit(
            "1 MiB authored source limit",
        ));
    }
    if operations.len() > MAX_OPERATIONS {
        return Err(LuauLoweringError::ResourceLimit("operation count limit"));
    }
    let mut previous: Option<&Range<usize>> = None;
    let mut consumed: Option<&Range<usize>> = None;
    let mut pieces = 0usize;
    let mut output = source.len();
    for operation in operations {
        let range = &operation.range;
        validate_range(source, range)?;
        if let Some(previous) = previous {
            if range.start < previous.start {
                return Err(LuauLoweringError::OutOfOrder {
                    previous: previous.clone(),
                    next: range.clone(),
                });
            }
        }
        if let Some(prior) = consumed {
            if range.start < prior.end {
                return Err(LuauLoweringError::Overlap {
                    previous: prior.clone(),
                    next: range.clone(),
                });
            }
        }
        if !range.is_empty() {
            consumed = Some(range);
        }
        previous = Some(range);
        pieces = pieces.saturating_add(operation.segments.len());
        if pieces > MAX_SEGMENTS {
            return Err(LuauLoweringError::ResourceLimit(
                "operation segment count limit",
            ));
        }
        output = output.saturating_sub(range.len());
        for part in &operation.segments {
            let length = match part {
                LuauEmissionPart::SourceCopy(copy) => {
                    validate_range(source, copy)?;
                    if !within(range, copy) {
                        return Err(LuauLoweringError::CopyOutsideOperation {
                            operation: range.clone(),
                            copy: copy.clone(),
                        });
                    }
                    copy.len()
                }
                LuauEmissionPart::Generated { text, anchor, kind } => {
                    if let Some(anchor) = anchor {
                        validate_range(source, anchor)?;
                        // Host helper/annotation insertions may refer to a
                        // real authored token elsewhere in the file.
                        let anchored_insertion = range.is_empty()
                            && matches!(
                                kind,
                                LuauOperationKind::HostImport
                                    | LuauOperationKind::LuacatsAnnotation
                            );
                        if !within(range, anchor) && !anchored_insertion {
                            return Err(LuauLoweringError::AnchorOutsideOperation {
                                operation: range.clone(),
                                anchor: anchor.clone(),
                            });
                        }
                    } else if !matches!(
                        kind,
                        LuauOperationKind::RuntimePrelude | LuauOperationKind::VectorFusion
                    ) {
                        return Err(LuauLoweringError::MissingAnchor { kind: *kind });
                    } else if operation.kind != LuauOperationKind::RuntimePrelude
                        || *range != (0..0)
                    {
                        return Err(LuauLoweringError::InvalidPrelude);
                    }
                    text.len()
                }
            };
            output = output
                .checked_add(length)
                .filter(|size| *size <= MAX_EMITTED_BYTES)
                .ok_or(LuauLoweringError::ResourceLimit("16 MiB emitted Lua limit"))?;
        }
    }
    Ok(())
}

/// Apply checked native operations with exact semantic target qualifications.
/// A requirement is approved by the shared upstream facts owner, never by
/// this text renderer. Additional Tua host operations are composed through
/// exact original-range source copies; ambiguous overlap remains an error.
pub fn apply_luau_plan(
    source: &str,
    plan: &LuauOperationPlan,
    qualified: &[LuauLoweringRequirement],
) -> Result<LuauEmission, LuauLoweringError> {
    apply_luau_plan_with_host_operations(source, plan, qualified, &[])
}

pub fn apply_luau_plan_with_host_operations(
    source: &str,
    plan: &LuauOperationPlan,
    qualified: &[LuauLoweringRequirement],
    host: &[LuauLoweringOperation],
) -> Result<LuauEmission, LuauLoweringError> {
    if plan.source.as_ref() != source {
        return Err(LuauLoweringError::SnapshotMismatch);
    }
    if plan.status != LuauPlanStatus::Checked || !plan.diagnostics.is_empty() {
        return Err(LuauLoweringError::PlanRejected(plan.status));
    }
    let requirements = plan
        .requirements
        .iter()
        .map(LuauLoweringRequirement::identity)
        .collect::<BTreeSet<_>>();
    let approved = qualified
        .iter()
        .map(LuauLoweringRequirement::identity)
        .collect::<BTreeSet<_>>();
    for requirement in &plan.requirements {
        if !approved.contains(&requirement.identity()) {
            return Err(LuauLoweringError::MissingRequirement(requirement.clone()));
        }
    }
    for requirement in qualified {
        if !requirements.contains(&requirement.identity()) {
            return Err(LuauLoweringError::UnexpectedQualification(
                requirement.clone(),
            ));
        }
    }
    if host.is_empty() && plan.annotations.is_empty() {
        return apply_luau_operations(source, &plan.operations);
    }
    let all_host = host
        .iter()
        .chain(&plan.annotations)
        .cloned()
        .collect::<Vec<_>>();
    let operations = compose_luau_operations(source, &plan.operations, &all_host)?;
    apply_luau_operations(source, &operations)
}

/// Low-level shared source operation renderer. Callers of production plans
/// should use apply_luau_plan to enforce target requirements first.
pub fn apply_luau_operations(
    source: &str,
    operations: &[LuauLoweringOperation],
) -> Result<LuauEmission, LuauLoweringError> {
    validate_operations(source, operations)?;
    let mut code = String::new();
    let mut mappings = Vec::new();
    let mut cursor = 0;
    for operation in operations {
        append_copy(
            source,
            cursor..operation.range.start,
            &mut code,
            &mut mappings,
        );
        for part in &operation.segments {
            match part {
                LuauEmissionPart::SourceCopy(range) => {
                    append_copy(source, range.clone(), &mut code, &mut mappings)
                }
                LuauEmissionPart::Generated { text, anchor, kind } => append_mapping(
                    text,
                    anchor.clone(),
                    LuauMappingOrigin::Generated,
                    kind.lowering(),
                    &mut code,
                    &mut mappings,
                ),
            }
        }
        cursor = operation.range.end;
    }
    append_copy(source, cursor..source.len(), &mut code, &mut mappings);
    // Never split a generated CRLF across different origins either.
    for mapping in &mappings {
        validate_boundary(&code, mapping.generated.start)?;
        validate_boundary(&code, mapping.generated.end)?;
    }
    let line_count = code.bytes().filter(|byte| *byte == b'\n').count()
        + usize::from(!code.is_empty() && !code.ends_with('\n'));
    if line_count > MAX_EMITTED_LINES {
        return Err(LuauLoweringError::ResourceLimit(
            "emitted line/provenance limit",
        ));
    }
    let provenance = line_provenance(source, &code, &mappings);
    Ok(LuauEmission {
        lua: LuaEmission { code, provenance },
        mappings,
        source: Arc::from(source),
    })
}

fn append_copy(
    source: &str,
    range: Range<usize>,
    code: &mut String,
    mappings: &mut Vec<LuauSourceMapping>,
) {
    append_mapping(
        &source[range.clone()],
        Some(range),
        LuauMappingOrigin::Copied,
        LoweringKind::Source,
        code,
        mappings,
    );
}

fn append_mapping(
    text: &str,
    source: Option<Range<usize>>,
    origin: LuauMappingOrigin,
    lowering: LoweringKind,
    code: &mut String,
    mappings: &mut Vec<LuauSourceMapping>,
) {
    if text.is_empty() {
        return;
    }
    let start = code.len();
    code.push_str(text);
    // Adjacent segments with identical semantics can be coalesced without
    // inspecting/guessing source text. Duplicate/reordered copies stay distinct.
    if let Some(previous) = mappings.last_mut() {
        if previous.origin == origin && previous.lowering == lowering {
            if origin == LuauMappingOrigin::Copied {
                if let (Some(old), Some(new)) = (&mut previous.source, &source) {
                    if old.end == new.start {
                        old.end = new.end;
                        previous.generated.end = code.len();
                        return;
                    }
                }
            } else if previous.source == source {
                previous.generated.end = code.len();
                return;
            }
        }
    }
    mappings.push(LuauSourceMapping {
        generated: start..code.len(),
        source,
        origin,
        lowering,
    });
}

fn line_provenance(
    source: &str,
    code: &str,
    mappings: &[LuauSourceMapping],
) -> Vec<LuaLineProvenance> {
    let positions = SourcePositionIndex::new(source);
    let mut output = Vec::new();
    let mut start = 0;
    let mut mapping_index = 0;
    for (line_index, text) in code.split_inclusive('\n').enumerate() {
        let end = start + text.len();
        let content_end = start + text.trim_end_matches(['\r', '\n']).len();
        while mappings
            .get(mapping_index)
            .is_some_and(|mapping| mapping.generated.end <= start)
        {
            mapping_index += 1;
        }
        // A Lua runtime frame names one line, not one expression. Select
        // the first non-whitespace segment on that line; blank lines use
        // their first surviving origin. Never attribute an unmapped prelude
        // segment to a fabricated authored line.
        let mut fallback = None;
        let mut selected = None;
        let mut index = mapping_index;
        while let Some(mapping) = mappings
            .get(index)
            .filter(|mapping| mapping.generated.start < end)
        {
            let piece_start = start.max(mapping.generated.start);
            let piece_end = content_end.min(mapping.generated.end).max(piece_start);
            let candidate = (mapping, piece_start..piece_end);
            if fallback.is_none() {
                fallback = Some(candidate.clone());
            }
            if !code[piece_start..piece_end].trim().is_empty() {
                selected = Some(candidate);
                break;
            }
            index += 1;
        }
        if let Some((mapping, intersection)) = selected.or(fallback) {
            if let Some(anchor) = &mapping.source {
                let authored = if mapping.origin == LuauMappingOrigin::Copied {
                    let first = anchor.start + intersection.start - mapping.generated.start;
                    let last = anchor.start + intersection.end - mapping.generated.start;
                    first..last
                } else {
                    anchor.clone()
                };
                output.push(LuaLineProvenance {
                    generated_line: line_index + 1,
                    source_span: scalar_span(&positions, &authored),
                    lowering: mapping.lowering,
                });
            }
        }
        start = end;
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn copy(range: Range<usize>) -> LuauEmissionPart {
        LuauEmissionPart::SourceCopy(range)
    }

    fn generated(
        text: &str,
        anchor: Option<Range<usize>>,
        kind: LuauOperationKind,
    ) -> LuauEmissionPart {
        LuauEmissionPart::Generated {
            text: text.into(),
            anchor,
            kind,
        }
    }

    fn op(
        kind: LuauOperationKind,
        range: Range<usize>,
        segments: Vec<LuauEmissionPart>,
    ) -> LuauLoweringOperation {
        LuauLoweringOperation {
            kind,
            range,
            segments,
        }
    }

    fn locate(source: &str, needle: &str) -> Range<usize> {
        let start = source.find(needle).unwrap();
        start..start + needle.len()
    }

    #[test]
    fn luau_emission_actual_pinned_nested_plan_keeps_comments_and_exact_byte_origins() {
        // Captured from the pinned native AST/CST extractor; JSON encodes
        // CRLF explicitly, independent of working-tree newline conversion.
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../scripts/luau-migration/lowering/fixtures/native-provenance-plan.json"
        ))
        .unwrap();
        let source = fixture["source"].as_str().unwrap();
        let plan =
            decode_luau_operation_plan(source, &serde_json::to_vec(&fixture["plan"]).unwrap())
                .unwrap();
        assert_eq!(plan.status, LuauPlanStatus::Checked);
        assert!(plan.requirements.is_empty());
        assert_eq!(plan.operations.len(), 2);
        let emission = apply_luau_plan(source, &plan, &[]).unwrap();
        assert_eq!(emission.lua.code, fixture["expected"].as_str().unwrap());
        full_moon::parse_fallible(&emission.lua.code, full_moon::ast::LuaVersion::lua51())
            .into_result()
            .expect("qualified fixture should parse as Lua 5.1");

        let comment = "-- 🐸 kept comment\r\n";
        assert!(emission.lua.code.starts_with(comment));
        for offset in 0..comment.len() {
            assert_eq!(
                emission.origin_at_generated_byte(offset),
                Some(LuauOriginAt::Copied {
                    source_byte: offset
                })
            );
        }

        let continued = locate(source, "continue");
        let lowered_continue = locate(&emission.lua.code, "do break end");
        assert_eq!(
            emission.origin_at_generated_byte(lowered_continue.start + 3),
            Some(LuauOriginAt::Generated {
                anchor: Some(continued.clone()),
                lowering: LoweringKind::Continue,
            })
        );
        let anchors = emission.generated_at_source_byte(continued.start);
        assert!(anchors.len() >= 3, "{anchors:?}");
        assert!(anchors.iter().all(|anchor| matches!(
            anchor,
            LuauGeneratedAtSource::Anchored {
                lowering: LoweringKind::Continue,
                ..
            }
        )));
        assert!(emission.lua.provenance.iter().any(|origin| {
            origin.lowering == LoweringKind::Continue && origin.source_span.start.line == 4
        }));

        // The exact authored lvalue occurs twice in the compound lowering.
        // The declaration and later return have the same spelling but are
        // different source identities (no text-based matching).
        let lhs = locate(source, "result +=").start;
        let duplicates = emission.generated_at_source_byte(lhs);
        let copied = duplicates
            .iter()
            .filter_map(|part| {
                if let LuauGeneratedAtSource::Copied { generated_byte } = part {
                    Some(*generated_byte)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(copied.len(), 2);
        for byte in copied {
            assert_eq!(&emission.lua.code[byte..byte + "result".len()], "result");
            assert_eq!(
                emission.origin_at_generated_byte(byte),
                Some(LuauOriginAt::Copied { source_byte: lhs })
            );
        }
        let erased = locate(source, "number");
        assert!(emission.generated_at_source_byte(erased.start).is_empty());
        let returned = emission.lua.provenance.last().unwrap();
        assert_eq!(returned.source_span.start.line, 7);
        assert_eq!(returned.lowering, LoweringKind::Source);
        assert!(emission
            .origin_at_generated_byte(emission.lua.code.len())
            .is_none());
    }

    #[test]
    fn luau_emission_native_ffi_matches_source_backed_plan_and_helper_identities() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../scripts/luau-migration/lowering/fixtures/native-provenance-plan.json"
        ))
        .unwrap();
        let source = fixture["source"].as_str().unwrap();
        let extracted = extract_luau_operation_plan(source).unwrap();
        let expected =
            decode_luau_operation_plan(source, &serde_json::to_vec(&fixture["plan"]).unwrap())
                .unwrap();
        assert_eq!(extracted, expected);
        assert_eq!(
            apply_luau_plan(source, &extracted, &[]).unwrap().lua.code,
            fixture["expected"].as_str().unwrap()
        );

        let source = "local n: number = 7 // 2\nreturn `answer {n}`\n";
        let plan = extract_luau_operation_plan(source).unwrap();
        assert_eq!(plan.status, LuauPlanStatus::Checked, "{plan:?}");
        assert!(plan
            .requirements
            .iter()
            .any(|requirement| requirement.helper == Some(LuauStandardRuntimeHelper::MathFloor)));
        assert!(plan
            .requirements
            .iter()
            .any(|requirement| requirement.helper == Some(LuauStandardRuntimeHelper::ToString)));
        assert!(matches!(
            apply_luau_plan(source, &plan, &[]),
            Err(LuauLoweringError::MissingRequirement(_))
        ));
        // This fixture's literal numeric operands and standard globals are
        // known controls, not a production semantic qualification fallback.
        let emission = apply_luau_plan(source, &plan, &plan.requirements).unwrap();
        assert_eq!(
            emission.origin_at_generated_byte(0),
            Some(LuauOriginAt::Generated {
                anchor: None,
                lowering: LoweringKind::RuntimePrelude
            })
        );
        full_moon::parse_fallible(&emission.lua.code, full_moon::ast::LuaVersion::lua51())
            .into_result()
            .expect("qualified native fixture should parse as Lua 5.1");
    }

    #[test]
    fn luau_emission_exact_unicode_utf16_debugger_points_and_unmapped_prelude() {
        let source = "local text = \"🌳\"; value += 2\r\nreturn value";
        let operator = locate(source, "+=");
        let prelude_text = "local __tua_capture = math.floor\n";
        let operations = [
            op(
                LuauOperationKind::RuntimePrelude,
                0..0,
                vec![generated(
                    prelude_text,
                    None,
                    LuauOperationKind::RuntimePrelude,
                )],
            ),
            op(
                LuauOperationKind::CompoundAssignment,
                operator.clone(),
                vec![generated(
                    "= value +",
                    Some(operator.clone()),
                    LuauOperationKind::CompoundAssignment,
                )],
            ),
        ];
        let emission = apply_luau_operations(source, &operations).unwrap();
        assert_eq!(
            emission.lua.code,
            format!("{prelude_text}local text = \"🌳\"; value = value + 2\r\nreturn value")
        );
        assert_eq!(
            emission.origin_at_generated_byte(0),
            Some(LuauOriginAt::Generated {
                anchor: None,
                lowering: LoweringKind::RuntimePrelude
            })
        );
        assert_eq!(emission.lua.provenance[0].generated_line, 2);
        assert_eq!(emission.lua.provenance[0].source_span.start.line, 1);
        assert_eq!(
            emission
                .lua
                .provenance
                .last()
                .unwrap()
                .source_span
                .start
                .line,
            2
        );

        let points = emission.debugger_points();
        assert_eq!(
            points[0],
            LuauDebuggerMappingPoint {
                generated_line: 1,
                generated_column: 0,
                source: None
            }
        );
        let utf16_column = source[..operator.start].encode_utf16().count();
        assert_ne!(utf16_column, operator.start);
        assert!(points.contains(&LuauDebuggerMappingPoint {
            generated_line: 2,
            generated_column: utf16_column,
            source: Some(LuauDebuggerSourcePoint {
                line: 1,
                column: utf16_column
            }),
        }));
        assert!(points.contains(&LuauDebuggerMappingPoint {
            generated_line: 2,
            generated_column: utf16_column + "= value +".len(),
            source: Some(LuauDebuggerSourcePoint {
                line: 1,
                column: utf16_column + 2
            }),
        }));
        assert!(points.contains(&LuauDebuggerMappingPoint {
            generated_line: 3,
            generated_column: 0,
            source: Some(LuauDebuggerSourcePoint { line: 2, column: 0 }),
        }));
        let emoji = locate(source, "🌳");
        for byte in emoji {
            assert_eq!(
                emission.origin_at_generated_byte(prelude_text.len() + byte),
                Some(LuauOriginAt::Copied { source_byte: byte })
            );
        }
    }

    #[test]
    fn luau_emission_host_insertions_preserve_order_and_real_anchor() {
        let source = "return ECS.world()\n";
        let anchor = locate(source, "ECS");
        let operations = [
            op(
                LuauOperationKind::RuntimePrelude,
                0..0,
                vec![generated(
                    "-- native\n",
                    None,
                    LuauOperationKind::RuntimePrelude,
                )],
            ),
            op(
                LuauOperationKind::HostImport,
                0..0,
                vec![generated(
                    "local ECS = require(\"tuaecs\")\n",
                    Some(anchor.clone()),
                    LuauOperationKind::HostImport,
                )],
            ),
        ];
        let emission = apply_luau_operations(source, &operations).unwrap();
        assert_eq!(
            emission.lua.code,
            "-- native\nlocal ECS = require(\"tuaecs\")\nreturn ECS.world()\n"
        );
        assert_eq!(emission.lua.provenance[0].generated_line, 2);
        assert_eq!(
            emission.lua.provenance[0].lowering,
            LoweringKind::BuiltinCall
        );
        assert_eq!(
            emission.origin_at_generated_byte("-- native\nlocal ".len()),
            Some(LuauOriginAt::Generated {
                anchor: Some(anchor.clone()),
                lowering: LoweringKind::BuiltinCall
            })
        );
        assert!(emission
            .generated_at_source_byte(anchor.start)
            .iter()
            .any(|origin| {
                matches!(
                    origin,
                    LuauGeneratedAtSource::Anchored {
                        lowering: LoweringKind::BuiltinCall,
                        ..
                    }
                )
            }));
    }

    #[test]
    fn luau_emission_rejects_overlaps_and_invalid_source_or_generated_boundaries() {
        let source = "abc🌳def\r\nlast";
        let plain = |range| op(LuauOperationKind::EraseType, range, Vec::new());
        assert!(matches!(
            apply_luau_operations(source, &[plain(0..2), plain(1..3)]),
            Err(LuauLoweringError::Overlap { .. })
        ));
        assert!(matches!(
            apply_luau_operations(source, &[plain(1..2), plain(0..1)]),
            Err(LuauLoweringError::OutOfOrder { .. })
        ));
        assert!(matches!(
            apply_luau_operations(source, &[plain(0..source.len() + 1)]),
            Err(LuauLoweringError::InvalidRange { .. })
        ));
        let emoji = locate(source, "🌳");
        assert_eq!(
            apply_luau_operations(source, &[plain(emoji.start + 1..emoji.end)]).unwrap_err(),
            LuauLoweringError::InvalidUtf8Boundary {
                offset: emoji.start + 1
            }
        );
        let ending = locate(source, "\r\n");
        assert_eq!(
            apply_luau_operations(source, &[plain(ending.start + 1..ending.end)]).unwrap_err(),
            LuauLoweringError::InvalidCrLfBoundary {
                offset: ending.start + 1
            }
        );
        assert!(matches!(
            apply_luau_operations(
                source,
                &[op(LuauOperationKind::Cast, 0..1, vec![copy(1..2)])]
            ),
            Err(LuauLoweringError::CopyOutsideOperation { .. })
        ));
        assert!(matches!(
            apply_luau_operations(
                source,
                &[op(
                    LuauOperationKind::Cast,
                    0..1,
                    vec![generated("(", Some(1..2), LuauOperationKind::Cast)]
                )]
            ),
            Err(LuauLoweringError::AnchorOutsideOperation { .. })
        ));
        assert!(matches!(
            apply_luau_operations(
                source,
                &[op(
                    LuauOperationKind::Cast,
                    0..1,
                    vec![generated("(", None, LuauOperationKind::Cast)]
                )]
            ),
            Err(LuauLoweringError::MissingAnchor { .. })
        ));
        assert_eq!(
            apply_luau_operations(
                source,
                &[op(
                    LuauOperationKind::RuntimePrelude,
                    1..1,
                    vec![generated(
                        "-- bad\n",
                        None,
                        LuauOperationKind::RuntimePrelude
                    )]
                )]
            )
            .unwrap_err(),
            LuauLoweringError::InvalidPrelude
        );
        // Never splice a CRLF across two different provenance origins.
        assert!(matches!(
            apply_luau_operations(
                source,
                &[op(
                    LuauOperationKind::Cast,
                    0..2,
                    vec![
                        generated("\r", Some(0..1), LuauOperationKind::Cast),
                        generated("\n", Some(1..2), LuauOperationKind::Cast),
                    ]
                )]
            ),
            Err(LuauLoweringError::InvalidCrLfBoundary { .. })
        ));
    }

    #[test]
    fn luau_emission_plan_requires_exact_bound_snapshot_and_semantic_qualification() {
        let source = "for x in iter do end\n";
        let iterator = locate(source, "iter");
        let wire = json!({
            "version":1,"status":"checked","diagnostics":[],
            "requirements":[{
                "kind":"generic-for-iterator","range":[iterator.start,iterator.end],
                "span":{"start":[0,iterator.start],"end":[0,iterator.end]}
            }],
            "operations":[]
        });
        let plan = decode_luau_operation_plan(source, &serde_json::to_vec(&wire).unwrap()).unwrap();
        assert_eq!(
            plan.requirements[0].kind,
            LuauRequirementKind::GenericForIterator
        );
        assert!(matches!(
            apply_luau_plan(source, &plan, &[]),
            Err(LuauLoweringError::MissingRequirement(_))
        ));
        let emission = apply_luau_plan(source, &plan, &plan.requirements).unwrap();
        assert_eq!(emission.lua.code, source);
        assert!(matches!(
            apply_luau_plan("for x in next do end\n", &plan, &plan.requirements),
            Err(LuauLoweringError::SnapshotMismatch)
        ));

        let mut approved = plan.requirements.clone();
        approved.push(LuauLoweringRequirement {
            kind: LuauRequirementKind::StandardRuntimeHelper,
            helper: Some(LuauStandardRuntimeHelper::MathFloor),
            range: iterator.clone(),
            source_span: plan.requirements[0].source_span,
        });
        assert!(matches!(
            apply_luau_plan(source, &plan, &approved),
            Err(LuauLoweringError::UnexpectedQualification(_))
        ));

        let mut incorrect = wire.clone();
        incorrect["requirements"][0]["span"]["end"] = json!([0, iterator.end + 1]);
        assert!(matches!(
            decode_luau_operation_plan(source, &serde_json::to_vec(&incorrect).unwrap()),
            Err(LuauLoweringError::SpanMismatch { .. })
        ));
        let malformed = json!({
            "version":1,"status":"syntax-rejected",
            "diagnostics":[{"origin":"syntax","message":"incomplete","span":{"start":[8,0],"end":[8,1]}}],
            "requirements":[],"operations":[]
        });
        let rejected =
            decode_luau_operation_plan(source, &serde_json::to_vec(&malformed).unwrap()).unwrap();
        assert_eq!(rejected.diagnostics[0].source_span, None);
        assert!(matches!(
            apply_luau_plan(source, &rejected, &[]),
            Err(LuauLoweringError::PlanRejected(
                LuauPlanStatus::SyntaxRejected
            ))
        ));
    }

    #[test]
    fn luau_emission_runtime_helper_qualification_is_exact_not_generated_text_matching() {
        let source = "return 7 // 2\n";
        let anchor = locate(source, "7 // 2");
        let wire = json!({
            "version":1,"status":"checked","diagnostics":[],
            "requirements":[{
                "kind":"standard-runtime-helper","helper":"math.floor",
                "range":[anchor.start,anchor.end],
                "span":{"start":[0,anchor.start],"end":[0,anchor.end]}
            }],
            "operations":[]
        });
        let plan = decode_luau_operation_plan(source, &serde_json::to_vec(&wire).unwrap()).unwrap();
        assert_eq!(
            plan.requirements[0].helper,
            Some(LuauStandardRuntimeHelper::MathFloor)
        );
        let mut wrong = plan.requirements.clone();
        wrong[0].helper = Some(LuauStandardRuntimeHelper::ToString);
        assert!(matches!(
            apply_luau_plan(source, &plan, &wrong),
            Err(LuauLoweringError::MissingRequirement(_))
        ));
        let mut missing = wire.clone();
        missing["requirements"][0]
            .as_object_mut()
            .unwrap()
            .remove("helper");
        assert!(matches!(
            decode_luau_operation_plan(source, &serde_json::to_vec(&missing).unwrap()),
            Err(LuauLoweringError::PlanDecode(_))
        ));
        let mut unknown = wire;
        unknown["requirements"][0]["helper"] = json!("os.execute");
        assert!(matches!(
            decode_luau_operation_plan(source, &serde_json::to_vec(&unknown).unwrap()),
            Err(LuauLoweringError::PlanDecode(_))
        ));
    }

    #[test]
    fn luau_emission_identity_and_erasure_do_not_trim_or_invent_source() {
        for source in [
            "",
            "\n",
            "  -- comment\r\n",
            "return 7",
            "-- 🌳\r\n\r\nreturn 8\r\n",
        ] {
            let emission = apply_luau_operations(source, &[]).unwrap();
            assert_eq!(emission.lua.code, source);
            if source.is_empty() {
                assert!(emission.mappings.is_empty());
                assert!(emission.lua.provenance.is_empty());
            } else {
                assert_eq!(emission.mappings.len(), 1);
                assert_eq!(emission.mappings[0].source, Some(0..source.len()));
            }
        }
        let source = "type X = number";
        let emission = apply_luau_operations(
            source,
            &[op(
                LuauOperationKind::EraseType,
                0..source.len(),
                Vec::new(),
            )],
        )
        .unwrap();
        assert!(emission.lua.code.is_empty());
        assert!(emission.mappings.is_empty());
        assert!(emission.lua.provenance.is_empty());
        assert!(emission.generated_at_source_byte(0).is_empty());
    }
    #[test]
    fn luau_emission_preserves_comparisons_and_ordinary_identifiers() {
        for comparison in ["x < 40", "x <= 40", "x < other", "x < math.huge"] {
            let source = format!(
                r#"type Label = string
local protocol: Label = "value"
local implements = protocol
local function less(x: number, other: number): boolean
  return {comparison}
end
local function valid(depth: number): boolean
  return depth >= 40 and depth < math.huge
end
return implements, less, valid
"#
            );
            let plan = extract_luau_operation_plan(&source).unwrap();
            let lua = apply_luau_plan(&source, &plan, &[]).unwrap().lua.code;
            let normalized = lua.split_whitespace().collect::<Vec<_>>().join(" ");
            for expected in [
                "local protocol = \"value\"",
                "local implements = protocol",
                comparison,
                "depth >= 40 and depth < math.huge",
            ] {
                assert!(normalized.contains(expected), "{lua}");
            }
            full_moon::parse_fallible(&lua, full_moon::ast::LuaVersion::lua51())
                .into_result()
                .expect("comparisons and identifiers should parse as Lua 5.1");
        }
    }

    #[test]
    fn luau_emission_optional_luacats_comes_from_the_pinned_ast() {
        let source = r#"--!strict
export type Record = { score: number }
type Exact = typeof({ score = 7 })
local value: number = 7
local function id<T>(item: T): T
  return item
end
local function pair(x: number): (number, string)
  return x, "ok"
end
local score, name = pair(id(value))
print(score, name)
"#;
        let plain = extract_luau_operation_plan(source).unwrap();
        let annotated = extract_luau_operation_plan_with_annotations(source, true).unwrap();
        assert_eq!(plain.operations, annotated.operations);
        assert_eq!(plain.requirements, annotated.requirements);
        assert!(plain.annotations.is_empty());
        assert_eq!(annotated.annotations.len(), 5);
        let emission = apply_luau_plan(source, &annotated, &[]).unwrap();
        let lua = &emission.lua.code;
        for expected in [
            "---@alias Record { score: number }",
            "-- Luau type alias: type Exact = typeof({ score = 7 })",
            "---@type number",
            "---@generic T",
            "---@param item T",
            "---@return T",
            "---@param x number",
            "---@return number, string",
        ] {
            assert!(lua.contains(expected), "{lua}");
        }
        full_moon::parse_fallible(lua, full_moon::ast::LuaVersion::lua51())
            .into_result()
            .unwrap();
        assert!(emission
            .lua
            .provenance
            .iter()
            .any(|origin| origin.lowering == LoweringKind::Annotation));
    }
}
