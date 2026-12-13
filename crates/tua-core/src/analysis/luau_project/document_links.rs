//! Source-backed require links. Luau uses retained checker facts. Stock Lua
//! uses its authored AST with the same captured module resolution inputs.

use super::{
    file_rename::stock_require_sites_from_parsed, LuauProjectAnalysis, LuauRequireOrigin,
    LuauResolvedRequire, ProjectSession,
};
use crate::analysis::luau_definitions::qualified_game_runtime_modules;
use crate::analysis::luau_project_config::EffectiveLuauConfig;
use crate::analysis::luau_spike::{LuauBytePosition, LuauCancellation, LuauError, LuauSpan};
use crate::module_path_index::ModulePathIndex;
use crate::source_text::SourcePositionIndex;
use crate::{ModuleLink, ParsedSource, ProjectWorkspace, SourcePosition, SourceSpan, VfsSnapshot};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

pub(super) fn literal_interior(source: &str) -> Option<Range<usize>> {
    let bytes = source.as_bytes();
    let first = *bytes.first()?;
    if matches!(first, b'\'' | b'"') && bytes.len() >= 2 && bytes.last() == Some(&first) {
        return Some(1..bytes.len() - 1);
    }
    if first == b'[' {
        let equals = bytes[1..].iter().take_while(|byte| **byte == b'=').count();
        let delimiter = equals + 2;
        if bytes.len() >= delimiter * 2
            && bytes[equals + 1] == b'['
            && bytes[bytes.len() - delimiter] == b']'
            && bytes.last() == Some(&b']')
            && bytes[bytes.len() - delimiter + 1..bytes.len() - 1]
                .iter()
                .all(|byte| *byte == b'=')
        {
            return Some(delimiter..bytes.len() - delimiter);
        }
    }
    None
}

fn authored_link(
    index: &SourcePositionIndex,
    source: &str,
    literal: LuauSpan,
    target: &Path,
) -> Option<ModuleLink> {
    let span = literal.to_source_span(source)?;
    let start = index.byte(source, span.start)?;
    let end = index.byte(source, span.end)?;
    let interior = literal_interior(source.get(start..end)?)?;
    if interior.is_empty() {
        return None;
    }
    Some(ModuleLink {
        span: SourceSpan {
            start: index.position(start + interior.start),
            end: index.position(start + interior.end),
        },
        target: target.to_path_buf(),
    })
}

pub(super) fn links_for_module(
    analysis: &LuauProjectAnalysis,
    path: &Path,
    source: &str,
) -> Vec<ModuleLink> {
    if !supports_authored_require_links(analysis, path) {
        return Vec::new();
    }
    let index = SourcePositionIndex::new(source);
    authored_requirements(analysis, path)
        .filter_map(|require| require_link(&index, source, require))
        .collect()
}

pub(super) fn link_at_position<'a>(
    analysis: &'a LuauProjectAnalysis,
    path: &Path,
    source: &str,
    position: SourcePosition,
) -> Option<(&'a str, ModuleLink)> {
    if !supports_authored_require_links(analysis, path) {
        return None;
    }
    let cursor = LuauBytePosition::from_source_position(source, position)?;
    let require = authored_requirements(analysis, path)
        .find(|require| require.span.start <= cursor && cursor < require.span.end)?;
    let link = require_link(&SourcePositionIndex::new(source), source, require)?;
    Some((&require.literal, link))
}

fn supports_authored_require_links(analysis: &LuauProjectAnalysis, path: &Path) -> bool {
    // A replaced global loader is not the statically resolved stock require
    // contract. The same owned project write facts qualify runtime lowering.
    analysis.analysis.entry == path
        && analysis.analysis.stamp.source_version(path).is_some()
        && !analysis.analysis.project_global_writes.contains("require")
        && !analysis.analysis.project_global_writes.contains("_G")
}

fn authored_requirements<'a>(
    analysis: &'a LuauProjectAnalysis,
    path: &Path,
) -> impl Iterator<Item = &'a LuauResolvedRequire> {
    // Project resolution appends each source's requires in scan map order.
    let start = analysis
        .requires
        .partition_point(|require| require.importer.as_path() < path);
    let remaining = &analysis.requires[start..];
    let end = remaining.partition_point(|require| require.importer == path);
    remaining[..end]
        .iter()
        .filter(|require| require.origin == LuauRequireOrigin::Authored)
}

fn require_link(
    index: &SourcePositionIndex,
    source: &str,
    require: &LuauResolvedRequire,
) -> Option<ModuleLink> {
    let target = if require.type_only {
        &require.module.analysis_path
    } else {
        require.module.runtime_path.as_ref()?
    };
    authored_link(index, source, require.span, target)
}

impl ProjectSession {
    #[allow(clippy::too_many_arguments)] // Captured sources, settings and resolver belong to the same revision.
    pub(in crate::analysis) fn stock_document_links(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
        config: &EffectiveLuauConfig,
        parsed: &ParsedSource,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<ModuleLink>, LuauError> {
        if cancellation.is_some_and(LuauCancellation::is_cancelled) {
            return Err(LuauError::Cancelled);
        }
        self.accept_scan_revision(revision)?;
        let path = &parsed.path;
        let Some(source) = snapshot.source(path) else {
            return Ok(Vec::new());
        };
        let Ok(sites) = stock_require_sites_from_parsed(parsed, source) else {
            return Ok(Vec::new());
        };
        if sites.is_empty() {
            return Ok(Vec::new());
        }
        self.sync_host_catalog(workspace.target())?;
        let declarations = match self
            .resolution
            .as_ref()
            .filter(|resolved| resolved.revision == revision)
        {
            Some(resolved) if resolved.require_write => return Ok(Vec::new()),
            Some(resolved) => Cow::Borrowed(&resolved.declarations),
            None if workspace.type_libraries().is_empty() => Cow::Owned(BTreeMap::new()),
            None => Cow::Owned(
                self.source_catalog
                    .prepare(snapshot, workspace, modules)?
                    .declarations,
            ),
        };
        let host = &self.host_catalog.as_ref().expect("captured host catalog").1;
        let bundled = qualified_game_runtime_modules(workspace.config())
            .into_iter()
            .filter(|module| module.explicit_qualified)
            .map(|module| module.canonical_runtime_key)
            .collect::<BTreeSet<_>>();
        let index = SourcePositionIndex::new(source);
        Ok(sites
            .into_iter()
            .filter_map(|site| {
                let alias_base = site
                    .literal
                    .strip_prefix('@')
                    .and_then(|literal| literal.split('/').next())
                    .and_then(|name| config.alias_target(path, name))
                    .map(|target| target.path.as_path());
                let module = modules
                    .resolve_luau_requirement_with_declarations(
                        path,
                        &site.literal,
                        &workspace.config().extension,
                        workspace.require_path_separator(),
                        alias_base,
                        &declarations,
                    )
                    .ok()?;
                if [&site.literal, &module.canonical_runtime_key]
                    .into_iter()
                    .any(|key| host.modules.contains_key(key) || bundled.contains(key.as_str()))
                {
                    return None;
                }
                let target = module.runtime_path?;
                snapshot.source(&target)?;
                authored_link(&index, source, site.span, &target)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luau_document_link_interiors_preserve_exact_authored_escapes_and_long_delimiters() {
        for (source, expected) in [
            ("\"./player\"", "./player"),
            ("'player\\x2elua'", "player\\x2elua"),
            ("[=[./player]=]", "./player"),
            ("[==[line\nnext]==]", "line\nnext"),
            ("\"🧪\"", "🧪"),
        ] {
            assert_eq!(&source[literal_interior(source).unwrap()], expected);
        }
        for source in ["x", "\"unterminated", "[=[bad]]"] {
            assert!(literal_interior(source).is_none());
        }
    }
}
