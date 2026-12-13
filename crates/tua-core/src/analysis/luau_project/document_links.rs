//! Source-backed require links. Luau uses retained checker facts. Stock Lua
//! uses its authored AST with the same captured module resolution inputs.

use super::{
    file_rename::stock_require_sites_from_parsed, LuauProjectAnalysis, LuauRequireOrigin,
    ProjectSession,
};
use crate::analysis::luau_definitions::qualified_game_runtime_modules;
use crate::analysis::luau_project_config::EffectiveLuauConfig;
use crate::analysis::luau_spike::{LuauCancellation, LuauError, LuauSpan};
use crate::module_path_index::ModulePathIndex;
use crate::source_text::SourcePositionIndex;
use crate::{ModuleLink, ParsedSource, ProjectWorkspace, SourceSpan, VfsSnapshot};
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
    // A replaced global loader is not the statically resolved stock require
    // contract. The same owned project write facts qualify runtime lowering.
    if analysis.analysis.entry != path
        || analysis.analysis.stamp.source_version(path).is_none()
        || analysis.analysis.project_global_writes.contains("require")
        || analysis.analysis.project_global_writes.contains("_G")
    {
        return Vec::new();
    }
    let index = SourcePositionIndex::new(source);
    analysis
        .requires
        .iter()
        .filter(|require| require.importer == path && require.origin == LuauRequireOrigin::Authored)
        .filter_map(|require| {
            let target = if require.type_only {
                &require.module.analysis_path
            } else {
                require.module.runtime_path.as_ref()?
            };
            authored_link(&index, source, require.span, target)
        })
        .collect()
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
