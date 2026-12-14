//! Trusted, analysis-only source overrides and exact authored provenance.
//! Native types still come from one upstream Frontend.

use super::{
    invalid, validate_path, LuauBytePosition, LuauDiagnostic, LuauDiagnosticOrigin,
    LuauDiagnosticSeverity, LuauError, LuauSpan, MAX_SOURCE_BYTES,
};
use crate::vfs::{VfsSnapshot, VfsSourceKind, VfsSourceVersion};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

const MAX_PROJECTION_ORIGINS: usize = 131_072;

/// Generated and authored UTF-8 byte ranges, not scalar/LSP coordinates.
/// Ranges may nest. They are semantic origins, not interpolated source maps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauProjectionOrigin {
    pub authored: Range<usize>,
    pub generated: Range<usize>,
    pub documentation: Option<Arc<str>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LuauProjectedRequire {
    pub(crate) literal: String,
    pub(crate) authored: Range<usize>,
    pub(crate) generated: Range<usize>,
    pub(crate) runtime_in_authored_source: bool,
    pub(crate) authored_namespace: String,
    pub(crate) generated_namespace: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum LuauAnalysisSourceRole {
    #[serde(rename = "authored")]
    Authored,
    #[serde(rename = "luacats-interface")]
    LuaCatsInterface,
    #[serde(rename = "dialogue-interface")]
    DialogueInterface,
    #[serde(rename = "host-interface")]
    HostInterface,
}

/// A Tua-owned interface replacing the native analysis text of one
/// admitted module. The authored Lua/annotation or dialogue source stays unchanged.
/// Source identities are verified against the same frozen VFS revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauAnalysisSourceOverride {
    pub role: LuauAnalysisSourceRole,
    pub module: PathBuf,
    pub authored_path: PathBuf,
    pub authored_version: VfsSourceVersion,
    pub analysis_source: Arc<str>,
    pub origins: Arc<Vec<LuauProjectionOrigin>>,
    pub(crate) requires: Arc<Vec<LuauProjectedRequire>>,
}

impl LuauAnalysisSourceOverride {
    fn restore_authored_namespace(&self, message: &mut String) {
        let Some((namespace, _)) = message
            .strip_prefix("Unknown type '")
            .and_then(|name| name.split_once('.'))
        else {
            return;
        };
        if let Some(site) = self
            .requires
            .iter()
            .find(|site| site.generated_namespace == namespace)
        {
            let start = "Unknown type '".len();
            message.replace_range(start..start + namespace.len(), &site.authored_namespace);
        }
    }

    pub(super) fn map_interface_requires(
        &self,
        snapshot: &VfsSnapshot,
        sites: &mut [super::LuauRequireSite],
    ) -> Result<(), LuauError> {
        let invalid_require =
            || invalid("generated LuaCATS interface has an unqualified require dependency");
        if sites.len() != self.requires.len() {
            return Err(invalid_require());
        }
        if sites.is_empty() {
            return Ok(());
        }
        let authored = LineOffsets::new(
            snapshot
                .source(&self.authored_path)
                .ok_or_else(invalid_require)?,
        );
        let generated = LineOffsets::new(&self.analysis_source);
        for (site, expected) in sites.iter_mut().zip(self.requires.iter()) {
            if site.type_only
                || site.literal != expected.literal
                || generated.range(site.span).as_ref() != Some(&expected.generated)
            {
                return Err(invalid_require());
            }
            site.span = authored
                .span(&expected.authored)
                .ok_or_else(invalid_require)?;
            site.type_only = !expected.runtime_in_authored_source;
        }
        Ok(())
    }

    /// Map a generated span only when one unambiguous smallest enclosing
    /// authored origin exists. Generated type strings need not have the
    /// same length as their LuaCATS spelling: map the whole authored origin,
    /// never interpolate offsets through changed syntax.
    pub fn map_generated_span(&self, snapshot: &VfsSnapshot, span: LuauSpan) -> Option<LuauSpan> {
        ProjectionMapper::new(self, snapshot)?.map(span)
    }

    pub(super) fn generated_documentation(
        &self,
        snapshot: &VfsSnapshot,
        span: LuauSpan,
    ) -> Option<Arc<str>> {
        ProjectionMapper::new(self, snapshot)?
            .origin(span)?
            .documentation
            .clone()
    }

    /// Completion asks for checked property declaration tokens. Match their
    /// exact anchors in one pass, without scanning the interface per item.
    pub(super) fn exact_generated_documentation(
        &self,
        snapshot: &VfsSnapshot,
        spans: impl Iterator<Item = LuauSpan>,
    ) -> Option<BTreeMap<LuauSpan, Option<&str>>> {
        let mapper = ProjectionMapper::new(self, snapshot)?;
        let mut requested = BTreeMap::new();
        for span in spans {
            let range = mapper.generated.range(span)?;
            requested.insert((range.start, range.end), (span, None));
        }
        for candidate in self.origins.iter() {
            let Some((_, origin)) =
                requested.get_mut(&(candidate.generated.start, candidate.generated.end))
            else {
                continue;
            };
            *origin = match *origin {
                None => Some(Ok(candidate)),
                Some(Ok(previous)) if previous == candidate => Some(Ok(previous)),
                _ => Some(Err(())),
            };
        }
        Some(
            requested
                .into_values()
                .map(|(span, origin)| {
                    let documentation = origin
                        .and_then(Result::ok)
                        .and_then(|origin| origin.documentation.as_deref());
                    (span, documentation)
                })
                .collect(),
        )
    }
}

/// A generated diagnostic without a unique authored source origin. Report
/// this explicitly as an interface/projection failure, not a fabricated
/// diagnostic position in the user's Lua source.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauProjectionDiagnostic {
    pub module: PathBuf,
    pub authored_path: PathBuf,
    pub generated_span: LuauSpan,
    pub origin: LuauDiagnosticOrigin,
    pub severity: LuauDiagnosticSeverity,
    pub code: Option<String>,
    pub message: String,
    pub reason: String,
}

pub(super) fn checked_overrides<'a>(
    snapshot: &VfsSnapshot,
    modules: &BTreeMap<PathBuf, VfsSourceVersion>,
    overrides: &'a [LuauAnalysisSourceOverride],
) -> Result<BTreeMap<PathBuf, &'a LuauAnalysisSourceOverride>, LuauError> {
    if overrides.len() > modules.len() {
        return Err(invalid("too many analysis-only source overrides"));
    }
    let mut result = BTreeMap::new();
    let mut origin_count = 0usize;
    for projection in overrides {
        validate_path(&projection.module)?;
        validate_path(&projection.authored_path)?;
        let module_version = modules
            .get(&projection.module)
            .ok_or_else(|| invalid("analysis override names an unclassified module"))?;
        let authored = snapshot
            .file(&projection.authored_path)
            .ok_or_else(|| invalid("analysis override authored source is missing"))?;
        if authored.version() != projection.authored_version
            || authored.version().lineage() != module_version.lineage()
        {
            return Err(invalid(
                "analysis override does not match current VFS source version",
            ));
        }
        let correct_role = match projection.role {
            LuauAnalysisSourceRole::LuaCatsInterface => {
                matches!(authored.kind(), VfsSourceKind::Lua | VfsSourceKind::Tua)
            }
            LuauAnalysisSourceRole::DialogueInterface => {
                authored.kind() == VfsSourceKind::Dialogue
                    && projection.module == projection.authored_path
            }
            _ => false,
        };
        if !correct_role {
            return Err(invalid(
                "analysis override uses a non-language authored source",
            ));
        }
        if projection.analysis_source.len() > MAX_SOURCE_BYTES
            || authored.source().len() > MAX_SOURCE_BYTES
        {
            return Err(invalid("analysis override exceeds per-source limit"));
        }
        origin_count = origin_count.saturating_add(projection.origins.len());
        if origin_count > MAX_PROJECTION_ORIGINS {
            return Err(invalid(
                "analysis override provenance exceeds its resource limit",
            ));
        }
        for origin in projection.origins.iter() {
            if projection
                .analysis_source
                .get(origin.generated.clone())
                .is_none()
                || authored.source().get(origin.authored.clone()).is_none()
            {
                return Err(invalid(
                    "analysis override contains invalid UTF-8 byte ranges",
                ));
            }
        }
        if (!projection.requires.is_empty()
            && (projection.role != LuauAnalysisSourceRole::LuaCatsInterface
                || projection.authored_path != projection.module))
            || projection.requires.len() > super::MAX_EDGES
            || projection.requires.iter().any(|site| {
                super::validate_require_literal(&site.literal).is_err()
                    || projection
                        .analysis_source
                        .get(site.generated.clone())
                        .is_none()
                    || authored.source().get(site.authored.clone()).is_none()
            })
        {
            return Err(invalid(
                "analysis override contains invalid require provenance",
            ));
        }
        if result
            .insert(projection.module.clone(), projection)
            .is_some()
        {
            return Err(invalid("duplicate analysis override module"));
        }
    }
    for module in modules.keys() {
        if snapshot
            .file(module)
            .is_some_and(|file| file.kind() == VfsSourceKind::Dialogue)
            && !result
                .get(module)
                .is_some_and(|source| source.role == LuauAnalysisSourceRole::DialogueInterface)
        {
            return Err(invalid(
                "dialogue source has no qualified analysis projection",
            ));
        }
    }
    Ok(result)
}

/// One complete source's line starts, reused for all diagnostics on it.
struct LineOffsets<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> LineOffsets<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            starts: std::iter::once(0)
                .chain(text.match_indices('\n').map(|(i, _)| i + 1))
                .collect(),
        }
    }

    fn offset(&self, LuauBytePosition(line, byte): LuauBytePosition) -> Option<usize> {
        let start = *self.starts.get(line as usize)?;
        let end = self
            .starts
            .get(line as usize + 1)
            .copied()
            .unwrap_or(self.text.len());
        let line = self.text.get(start..end)?.trim_end_matches(['\r', '\n']);
        // Character-boundary validation protects UTF-8 and CRLF source maps.
        if !line.is_char_boundary(byte as usize) {
            return None;
        }
        Some(start + byte as usize)
    }

    fn position(&self, offset: usize) -> Option<LuauBytePosition> {
        if !self.text.is_char_boundary(offset) {
            return None;
        }
        let line = self
            .starts
            .partition_point(|start| *start <= offset)
            .checked_sub(1)?;
        let position = LuauBytePosition(
            u32::try_from(line).ok()?,
            u32::try_from(offset - self.starts[line]).ok()?,
        );
        (self.offset(position) == Some(offset)).then_some(position)
    }

    fn range(&self, span: LuauSpan) -> Option<Range<usize>> {
        let start = self.offset(span.start)?;
        let end = self.offset(span.end)?;
        (start <= end).then_some(start..end)
    }

    fn span(&self, range: &Range<usize>) -> Option<LuauSpan> {
        (range.start <= range.end).then_some(())?;
        Some(LuauSpan {
            start: self.position(range.start)?,
            end: self.position(range.end)?,
        })
    }
}

struct ProjectionMapper<'a> {
    projection: &'a LuauAnalysisSourceOverride,
    generated: LineOffsets<'a>,
    authored: LineOffsets<'a>,
}

impl<'a> ProjectionMapper<'a> {
    fn new(projection: &'a LuauAnalysisSourceOverride, snapshot: &'a VfsSnapshot) -> Option<Self> {
        if snapshot.source_version(&projection.authored_path) != Some(projection.authored_version) {
            return None;
        }
        Some(Self {
            projection,
            generated: LineOffsets::new(&projection.analysis_source),
            authored: LineOffsets::new(snapshot.source(&projection.authored_path)?),
        })
    }

    fn map(&self, span: LuauSpan) -> Option<LuauSpan> {
        self.authored.span(&self.origin(span)?.authored)
    }

    fn origin(&self, span: LuauSpan) -> Option<&'a LuauProjectionOrigin> {
        let range = self.generated.range(span)?;
        let mut containing = self.projection.origins.iter().filter(|origin| {
            origin.generated.start <= range.start && range.end <= origin.generated.end
        });
        let first = containing.next()?;
        let mut best = first;
        let mut ambiguous = false;
        for origin in containing {
            if origin.generated.len() < best.generated.len() {
                best = origin;
                ambiguous = false;
            } else if origin.generated.len() == best.generated.len()
                && origin.authored != best.authored
            {
                ambiguous = true;
            }
        }
        (!ambiguous).then_some(best)
    }
}

pub(super) fn remap_diagnostics(
    snapshot: &VfsSnapshot,
    overrides: &[LuauAnalysisSourceOverride],
    diagnostics: &mut Vec<LuauDiagnostic>,
) -> Vec<LuauProjectionDiagnostic> {
    if overrides.is_empty() {
        return Vec::new();
    }
    let projections = overrides
        .iter()
        .map(|projection| (&projection.module, projection))
        .collect::<BTreeMap<_, _>>();
    let mut mappers = BTreeMap::new();
    let mut authored = Vec::with_capacity(diagnostics.len());
    let mut generated = Vec::new();
    for mut diagnostic in diagnostics.drain(..) {
        let Some(projection) = projections.get(&diagnostic.module) else {
            authored.push(diagnostic);
            continue;
        };
        let mapper = mappers
            .entry(diagnostic.module.clone())
            .or_insert_with(|| ProjectionMapper::new(projection, snapshot));
        if let Some(span) = mapper
            .as_ref()
            .and_then(|mapper| mapper.map(diagnostic.span))
        {
            diagnostic.module = projection.authored_path.clone();
            diagnostic.span = span;
            if diagnostic.origin == LuauDiagnosticOrigin::Type {
                projection.restore_authored_namespace(&mut diagnostic.message);
            }
            authored.push(diagnostic);
        } else {
            generated.push(LuauProjectionDiagnostic {
                module: diagnostic.module,
                authored_path: projection.authored_path.clone(),
                generated_span: diagnostic.span,
                origin: diagnostic.origin,
                severity: diagnostic.severity,
                code: diagnostic.code,
                message: diagnostic.message,
                reason:
                    "generated analysis interface diagnostic has no unique source-backed origin"
                        .into(),
            });
        }
    }
    *diagnostics = authored;
    generated
}
