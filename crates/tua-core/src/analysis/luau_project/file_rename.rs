//! Preview qualified static require edits for an authored module move.
//! Work entirely from captured require sites and a hypothetical relocated
//! ModulePathIndex. All edits refer to authored source.
use super::{
    LuauHostModules, LuauRequireOrigin, LuauResolvedRequire, ModulePathIndex, ResolvedRevision,
};
use crate::analysis::luau_definitions::{project_luau_settings, qualified_game_runtime_modules};
use crate::analysis::luau_project_config::effective_luau_config;
use crate::analysis::luau_spike::{
    LuauBytePosition, LuauCancellation, LuauError, LuauRequireQuote, LuauRequireSite, LuauSpan,
};
use crate::source_text::SourcePositionIndex;
use crate::vfs::{normalize_path, VfsSnapshot};
use crate::{
    LuauModuleResolutionError, ProjectSourceKind, ProjectWorkspace, ResolvedLuauModule, SourceSpan,
    TextEdit,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_FILE_MOVES: usize = 4096;

fn stock_lua_require_sites(path: &Path, text: &str) -> Result<Vec<LuauRequireSite>, LuauError> {
    let raw = crate::parse_raw_lua_source(path, text).map_err(|_| {
        LuauError::InvalidInput(format!(
            "Cannot qualify stock Lua require sites in {}",
            path.display()
        ))
    })?;
    let parsed = crate::ParsedSource::from_raw_and_typed(raw, crate::TypedSourceModel::default());
    stock_require_sites_from_parsed(&parsed, text)
}

pub(super) fn stock_require_sites_from_parsed(
    parsed: &crate::ParsedSource,
    text: &str,
) -> Result<Vec<LuauRequireSite>, LuauError> {
    use full_moon::ast::{Expression, FunctionArgs, FunctionCall, Prefix};
    use full_moon::node::Node;
    use full_moon::visitors::Visitor;

    let path = &parsed.path;
    let scope = crate::scope::stock_lua_scope_map(parsed);
    if scope.has_global_write("require") || scope.has_global_write("_G") {
        return Err(LuauError::InvalidInput(format!(
            "Cannot qualify module moves when the stock require is replaced in {}",
            path.display()
        )));
    }
    struct Requires<'a> {
        scope: &'a crate::scope::ScopeMap,
        line_starts: Vec<usize>,
        bom: usize,
        sites: Vec<LuauRequireSite>,
        invalid: bool,
    }
    impl Requires<'_> {
        fn byte_position(
            &self,
            position: full_moon::tokenizer::Position,
        ) -> Option<LuauBytePosition> {
            let line = position.line().checked_sub(1)?;
            let column = (position.bytes() + self.bom).checked_sub(*self.line_starts.get(line)?)?;
            Some(LuauBytePosition(
                u32::try_from(line).ok()?,
                u32::try_from(column).ok()?,
            ))
        }
    }
    impl Visitor for Requires<'_> {
        fn visit_function_call(&mut self, call: &FunctionCall) {
            let Prefix::Name(name) = call.prefix() else {
                return;
            };
            if crate::ast_utils::token_text(name) != "require" {
                return;
            }
            let Some(arguments) = call
                .suffixes()
                .next()
                .and_then(crate::ast_utils::anonymous_suffix_arguments)
            else {
                return;
            };
            let token = match arguments {
                FunctionArgs::String(token) => token,
                FunctionArgs::Parentheses { arguments, .. } => {
                    let Some(Expression::String(token)) = arguments.iter().next() else {
                        return;
                    };
                    token
                }
                _ => return,
            };
            if !crate::asset::loader_binding_is_builtin(self.scope, call) {
                return;
            }
            let site = token.range().and_then(|(start, end)| {
                let literal = crate::asset::string_literal_value(token)?;
                if literal.is_empty() || self.sites.len() >= 65536 {
                    return None;
                }
                Some(LuauRequireSite {
                    literal,
                    span: LuauSpan {
                        start: self.byte_position(start)?,
                        end: self.byte_position(end)?,
                    },
                    type_only: false,
                })
            });
            if let Some(site) = site {
                self.sites.push(site);
            } else {
                self.invalid = true;
            }
        }
    }
    let mut requires = Requires {
        scope: &scope,
        line_starts: std::iter::once(0)
            .chain(text.match_indices('\n').map(|(index, _)| index + 1))
            .collect(),
        bom: text
            .strip_prefix('\u{feff}')
            .map_or(0, |source| text.len() - source.len()),
        sites: Vec::new(),
        invalid: false,
    };
    requires.visit_ast(&parsed.ast);
    if requires.invalid {
        return Err(LuauError::InvalidInput(format!(
            "Cannot qualify exact stock Lua require literals in {}",
            path.display()
        )));
    }
    Ok(requires.sites)
}

fn cancelled(cancellation: Option<&LuauCancellation>) -> Result<(), LuauError> {
    if cancellation.is_some_and(LuauCancellation::is_cancelled) {
        Err(LuauError::Cancelled)
    } else {
        Ok(())
    }
}

fn moved_path<'a>(moves: &'a BTreeMap<PathBuf, PathBuf>, path: &'a Path) -> &'a Path {
    moves.get(path).map(PathBuf::as_path).unwrap_or(path)
}

pub(super) fn qualify_moves(
    pairs: &[(PathBuf, PathBuf)],
    resolved: &ResolvedRevision,
    snapshot: &VfsSnapshot,
    workspace: &ProjectWorkspace,
    modules: &ModulePathIndex,
) -> Result<BTreeMap<PathBuf, PathBuf>, LuauError> {
    if pairs.len() > MAX_FILE_MOVES {
        return Err(LuauError::InvalidInput("Too many file moves".into()));
    }
    let pairs = pairs
        .iter()
        .map(|(old, new)| (normalize_path(old), normalize_path(new)))
        .collect::<Vec<_>>();
    let mut moves = BTreeMap::new();
    // Runtime Lua paired with an analysis-only declaration remains an
    // authored module path even when the declaration is the analysis ID.
    let mut paths = resolved.sources.iter().cloned().collect::<BTreeSet<_>>();
    for file in snapshot.files() {
        let path = file.path();
        if !workspace.is_ignored(path)
            && modules.luau_workspace_root(path) == Some(workspace.root())
            && workspace
                .require_roots()
                .iter()
                .any(|root| path.starts_with(root))
            && matches!(
                workspace.source_classification(path),
                crate::ProjectSourceKind::Typed
                    | crate::ProjectSourceKind::Declaration
                    | crate::ProjectSourceKind::Lua
            )
        {
            paths.insert(path.to_path_buf());
        }
    }
    for old in &paths {
        let relevant = pairs
            .iter()
            .filter(|(from, _)| old.starts_with(from))
            .collect::<Vec<_>>();
        if relevant.len() > 1 {
            return Err(LuauError::InvalidInput("Overlapping module moves".into()));
        }
        let Some((from, to)) = relevant.first() else {
            continue;
        };
        let tail = old
            .strip_prefix(from)
            .map_err(|_| LuauError::InvalidInput("Invalid module move origin".into()))?;
        let new = if tail.as_os_str().is_empty() {
            to.clone()
        } else {
            to.join(tail)
        };
        if *old == new {
            continue;
        }
        let role = workspace.source_classification(old);
        let library_for = |path: &Path| {
            workspace
                .type_libraries()
                .iter()
                .filter(|library| path.starts_with(library.root()))
                .max_by_key(|library| library.root().components().count())
        };
        if workspace.source_classification(&new) != role
            || library_for(old) != library_for(&new)
            || !(workspace
                .require_roots()
                .iter()
                .any(|root| new.starts_with(root))
                || workspace
                    .type_libraries()
                    .iter()
                    .any(|library| new.starts_with(library.root())))
            || snapshot.is_excluded(&new)
            || workspace.is_ignored(&new)
        {
            return Err(LuauError::InvalidInput(format!(
                "Module move changes source role or leaves configured authored roots: {}",
                new.display()
            )));
        }
        if moves.len() >= MAX_FILE_MOVES {
            return Err(LuauError::InvalidInput(
                "Module move count exceeds bound".into(),
            ));
        }
        moves.insert(old.clone(), new);
    }
    let mut destinations = BTreeSet::new();
    for new in moves.values() {
        if !destinations.insert(new.clone())
            || snapshot.file(new).is_some() && !moves.contains_key(new)
        {
            return Err(LuauError::InvalidInput(format!(
                "Module move destination already exists: {}",
                new.display()
            )));
        }
    }
    Ok(moves)
}

fn same_contract(
    edge: &LuauResolvedRequire,
    module: &ResolvedLuauModule,
    moves: &BTreeMap<PathBuf, PathBuf>,
) -> bool {
    let expected_analysis = moved_path(moves, &edge.module.analysis_path);
    module.analysis_path == expected_analysis
        && (edge.type_only
            || module.runtime_path.as_deref()
                == edge
                    .module
                    .runtime_path
                    .as_deref()
                    .map(|path| moved_path(moves, path)))
}

fn escaped_interior(quote: LuauRequireQuote, literal: &str) -> String {
    let spelling = quote.literal(literal);
    spelling[1..spelling.len() - 1].to_owned()
}

fn literal_edit(edge: &LuauResolvedRequire, literal: &str, source: &str) -> Option<TextEdit> {
    let span = edge.span.to_source_span(source)?;
    let index = SourcePositionIndex::new(source);
    let begin = index.byte(source, span.start)?;
    let end = index.byte(source, span.end)?;
    let token = source.get(begin..end)?;
    let interior = super::document_links::literal_interior(token)?;
    if interior.is_empty() {
        return None;
    }
    let replacement = match token.as_bytes().first()? {
        b'"' => escaped_interior(LuauRequireQuote::Double, literal),
        b'\'' => escaped_interior(LuauRequireQuote::Single, literal),
        b'[' => {
            let closing = &token[interior.end..];
            if literal.contains(closing) || literal.starts_with(['\n', '\r']) {
                return Some(TextEdit {
                    path: edge.importer.clone(),
                    span,
                    new_text: LuauRequireQuote::Double.literal(literal),
                });
            }
            literal.to_owned()
        }
        _ => return None,
    };
    Some(TextEdit {
        path: edge.importer.clone(),
        span: SourceSpan {
            start: index.position(begin + interior.start),
            end: index.position(begin + interior.end),
        },
        new_text: replacement,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rename_edits(
    pairs: &[(PathBuf, PathBuf)],
    resolved: &ResolvedRevision,
    additional_requires: &[LuauResolvedRequire],
    config_sources: &BTreeMap<PathBuf, String>,
    snapshot: &VfsSnapshot,
    workspace: &ProjectWorkspace,
    modules: &ModulePathIndex,
    host: &LuauHostModules,
    cancellation: Option<&LuauCancellation>,
) -> Result<Vec<TextEdit>, LuauError> {
    let moves = qualify_moves(pairs, resolved, snapshot, workspace, modules)?;
    if moves.is_empty() {
        return Ok(Vec::new());
    }
    let new_index =
        modules.relocate_workspace(workspace.root(), &moves, workspace.require_path_separator())?;
    let mut declarations = resolved.declarations.clone();
    for paths in declarations.values_mut() {
        for path in paths.iter_mut() {
            if let Some(moved) = moves.get(path) {
                *path = moved.clone();
            }
        }
    }
    let game_keys = qualified_game_runtime_modules(workspace.config())
        .into_iter()
        .filter(|module| module.explicit_qualified)
        .map(|module| module.canonical_runtime_key)
        .collect::<BTreeSet<_>>();
    // A folder move can relocate an inherited .luaurc, or place an
    // importer under different aliases. Recompute only the immutable
    // config projection for the proposed paths with upstream's existing
    // config parser. Never assume an old alias scope will still apply.
    let mut future_config_sources = BTreeMap::new();
    for (path, source) in config_sources {
        let mut relocated = path.clone();
        for (old, new) in pairs {
            if let Ok(tail) = path.strip_prefix(normalize_path(old)) {
                if relocated != *path {
                    return Err(LuauError::InvalidInput(
                        "Overlapping configuration moves".into(),
                    ));
                }
                relocated = if tail.as_os_str().is_empty() {
                    normalize_path(new)
                } else {
                    normalize_path(new).join(tail)
                };
            }
        }
        if relocated.file_name().is_some_and(|name| name == ".luaurc")
            && future_config_sources
                .insert(relocated, source.clone())
                .is_some()
        {
            return Err(LuauError::InvalidInput(
                "Conflicting .luaurc move destinations".into(),
            ));
        }
    }
    let future_sources = resolved
        .sources
        .iter()
        .chain(moves.keys())
        .chain(additional_requires.iter().map(|edge| &edge.importer))
        .map(|path| moved_path(&moves, path).to_path_buf())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let future_config = effective_luau_config(
        workspace,
        &future_config_sources,
        &future_sources,
        &project_luau_settings(workspace.config()),
    )?;
    if let Some(error) = future_config.diagnostics.first() {
        return Err(LuauError::InvalidInput(format!(
            "Moved configuration is not qualified: {}",
            error.message
        )));
    }

    let resolve = |old_importer: &Path, literal: &str| {
        let importer = moved_path(&moves, old_importer);
        let alias_base = literal.strip_prefix('@').and_then(|name| {
            let alias = name.split('/').next()?;
            future_config
                .alias_target(importer, alias)
                .map(|target| target.path.as_path())
        });
        new_index
            .resolve_luau_requirement_with_declarations(
                importer,
                literal,
                &workspace.config().extension,
                workspace.require_path_separator(),
                alias_base,
                &declarations,
            )
            .ok()
            .filter(|target| {
                !host.modules.contains_key(literal)
                    && !host.modules.contains_key(&target.canonical_runtime_key)
                    && !game_keys.contains(literal)
                    && !game_keys.contains(target.canonical_runtime_key.as_str())
            })
    };
    // Every relocated authored module must have a unique qualified proposed
    // key, even if no current require references it.
    for (old, new) in &moves {
        cancelled(cancellation)?;
        let prior_key = resolved
            .declarations
            .iter()
            .find_map(|(key, paths)| paths.contains(old).then_some(key.clone()))
            .or_else(|| workspace.module_name_for_path(old));
        let future_key = declarations
            .iter()
            .find_map(|(key, paths)| paths.contains(new).then_some(key.clone()))
            .or_else(|| workspace.module_name_for_path(new));
        let Some((prior_key, future_key)) = prior_key.zip(future_key) else {
            return Err(LuauError::InvalidInput(format!(
                "Moved path has no qualified module key: {}",
                new.display()
            )));
        };
        let target =
            resolve(&workspace.configured_main_source_path(), &future_key).ok_or_else(|| {
                LuauError::InvalidInput(format!(
                    "Moved module key is ambiguous or unavailable: {future_key}"
                ))
            })?;
        let old_module = match modules.resolve_luau_requirement_with_declarations(
            &workspace.configured_main_source_path(),
            &prior_key,
            &workspace.config().extension,
            workspace.require_path_separator(),
            None,
            &resolved.declarations,
        ) {
            Ok(module) => module,
            // Moving an authored runtime module can resolve an existing
            // ambiguity. The ambiguous require has no resolved edge to
            // edit, and the new key still has to name this same file.
            Err(LuauModuleResolutionError::Ambiguous { candidates })
                if candidates.contains(old)
                    && candidates
                        .iter()
                        .all(|path| workspace.source_classification(path).has_runtime_module())
                    && workspace.source_classification(old) == ProjectSourceKind::Typed
                    && target.analysis_path == *new
                    && target.runtime_path.as_ref() == Some(new) =>
            {
                continue;
            }
            Err(error) => {
                return Err(LuauError::InvalidInput(format!(
                    "Old module key is not qualified: {prior_key}: {error:?}"
                )));
            }
        };
        // A move may rename a declaration-only module or move both halves
        // of a paired module, but cannot silently pair different bodies
        // and declarations, even when nothing currently requires them.
        if target.analysis_path != moved_path(&moves, &old_module.analysis_path)
            || target.runtime_path.as_deref()
                != old_module
                    .runtime_path
                    .as_deref()
                    .map(|path| moved_path(&moves, path))
            || (target.analysis_path != *new && target.runtime_path.as_ref() != Some(new))
        {
            return Err(LuauError::InvalidInput(format!(
                "Moved module changes declaration/runtime identity: {future_key}"
            )));
        }
    }

    let mut edits = Vec::new();
    for edge in resolved
        .requires
        .iter()
        .chain(additional_requires)
        .filter(|edge| edge.origin == LuauRequireOrigin::Authored)
    {
        cancelled(cancellation)?;
        let importer = moved_path(&moves, &edge.importer);
        let target = if edge.type_only {
            moved_path(&moves, &edge.module.analysis_path)
        } else {
            let Some(path) = edge.module.runtime_path.as_deref() else {
                if moves.contains_key(&edge.importer)
                    || moves.contains_key(&edge.module.analysis_path)
                {
                    return Err(LuauError::InvalidInput(format!(
                        "Runtime require of analysis-only module is not qualified: '{}'",
                        edge.literal
                    )));
                }
                continue;
            };
            moved_path(&moves, path)
        };
        let raw_lua =
            workspace.source_classification(&edge.importer) == crate::ProjectSourceKind::Lua;
        if resolve(&edge.importer, &edge.literal)
            .is_some_and(|module| same_contract(edge, &module, &moves))
        {
            continue;
        }
        // Lua bodies aren't emitted; use their actual canonical package key
        // when changing a literal, rather than the typed-source aliases
        // whose spelling is rewritten during .tua/.luau emission.
        let preserves_contract = |module: &ResolvedLuauModule| {
            same_contract(edge, module, &moves)
                && (!raw_lua
                    || edge.type_only
                    || module.authored_runtime_key == module.canonical_runtime_key)
        };
        let explicit_extension = workspace
            .source_classification(Path::new(&edge.literal))
            .vfs_kind()
            .is_some();
        let mut candidates = Vec::new();
        if !raw_lua && (edge.literal.starts_with("./") || edge.literal.starts_with("../")) {
            candidates.extend(super::require_completion::relative_spelling(
                importer,
                target,
                explicit_extension,
            ));
        } else if let Some(alias) = (!raw_lua)
            .then_some(edge.literal.as_str())
            .and_then(|literal| literal.strip_prefix('@'))
            .and_then(|path| path.split('/').next())
        {
            let base = if alias.eq_ignore_ascii_case("self") {
                importer.parent()
            } else {
                future_config
                    .alias_target(importer, alias)
                    .map(|target| target.path.as_path())
            };
            if let Some(base) = base {
                candidates.extend(super::require_completion::alias_spelling(
                    alias,
                    base,
                    target,
                    explicit_extension,
                ));
            }
        }
        if let Some(key) = workspace.module_name_for_path(target) {
            candidates.push(if raw_lua || edge.literal.starts_with(['.', '@']) {
                key
            } else {
                super::require_completion::canonical_spelling(&key, &edge.literal)
            });
        }
        candidates.extend(declarations.iter().filter_map(|(key, paths)| {
            paths
                .iter()
                .any(|path| path == target)
                .then_some(key.clone())
        }));
        if !raw_lua {
            candidates.extend(super::require_completion::relative_spelling(
                importer,
                target,
                explicit_extension,
            ));
        }
        let new_literal = candidates
            .into_iter()
            .find(|literal| {
                resolve(&edge.importer, literal).is_some_and(|module| preserves_contract(&module))
            })
            .ok_or_else(|| {
                LuauError::InvalidInput(format!(
                    "Cannot preserve checked require identity for '{}' in {}",
                    edge.literal,
                    edge.importer.display()
                ))
            })?;
        let source = snapshot
            .source(&edge.importer)
            .ok_or_else(|| LuauError::Transport("Missing authored require move source".into()))?;
        edits.push(literal_edit(edge, &new_literal, source).ok_or_else(|| {
            LuauError::Transport("Require move has no exact authored literal token".into())
        })?);
    }
    edits.sort_by_key(|edit| {
        (
            edit.path.clone(),
            edit.span.start.line,
            edit.span.start.column,
            edit.span.end.line,
            edit.span.end.column,
        )
    });
    edits.dedup();
    if edits.windows(2).any(|pair| {
        pair[0].path == pair[1].path
            && (pair[0].span.end.line, pair[0].span.end.column)
                > (pair[1].span.start.line, pair[1].span.start.column)
    }) {
        return Err(LuauError::Transport(
            "Overlapping qualified module move edits".into(),
        ));
    }
    Ok(edits)
}

impl super::ProjectSession {
    /// Refactoring uses the cached upstream graph and inspects runtime
    /// bodies hidden behind a declaration interface. Marker-free Lua bodies
    /// use their stock syntax and lexical bindings for those require sites.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::analysis) fn file_rename_edits(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
        pairs: &[(PathBuf, PathBuf)],
        config_sources: &BTreeMap<PathBuf, String>,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<TextEdit>, LuauError> {
        let resolved = self
            .resolution
            .as_ref()
            .filter(|resolved| resolved.revision == revision)
            .ok_or_else(|| {
                LuauError::InvalidInput("Missing current module move resolution".into())
            })?;
        let host = &self
            .host_catalog
            .as_ref()
            .ok_or_else(|| {
                LuauError::InvalidInput("Missing current module move host catalog".into())
            })?
            .1;
        let moves = qualify_moves(pairs, resolved, snapshot, workspace, modules)?;
        if moves.is_empty() {
            return Ok(Vec::new());
        }
        let mut paths = resolved.sources.iter().cloned().collect::<BTreeSet<_>>();
        let opaque = snapshot
            .files()
            .filter_map(|file| {
                let path = file.path();
                let is_runtime_lua = workspace.source_classification(path)
                    == crate::ProjectSourceKind::Lua
                    && !workspace.is_ignored(path)
                    && modules.luau_workspace_root(path) == Some(workspace.root())
                    && workspace
                        .require_roots()
                        .iter()
                        .any(|root| path.starts_with(root))
                    && !workspace
                        .type_libraries()
                        .iter()
                        .any(|library| path.starts_with(library.root()));
                let has_body_scan = paths.contains(path)
                    && !resolved
                        .overrides
                        .iter()
                        .any(|projection| projection.module == path);
                (is_runtime_lua && !has_body_scan).then_some(path.to_path_buf())
            })
            .collect::<BTreeSet<_>>();
        let stock_opaque = if workspace.config().language == crate::ProjectLanguage::Unmarked {
            opaque.clone()
        } else {
            BTreeSet::new()
        };
        paths.extend(opaque.difference(&stock_opaque).cloned());
        paths.retain(|path| !stock_opaque.contains(path));
        let projections = resolved
            .overrides
            .iter()
            .filter(|projection| !opaque.contains(&projection.module))
            .cloned()
            .collect::<Vec<_>>();
        let scans = self.native.require_sites_with_overrides(
            snapshot,
            &paths.into_iter().collect::<Vec<_>>(),
            &projections,
            cancellation,
        )?;
        let mut additional_requires = Vec::new();
        let game_keys = qualified_game_runtime_modules(workspace.config())
            .into_iter()
            .filter(|module| module.explicit_qualified)
            .map(|module| module.canonical_runtime_key)
            .collect::<BTreeSet<_>>();
        let mut raw_sites = Vec::new();
        for (importer, scan) in scans {
            cancelled(cancellation)?;
            if scan.require_write {
                return Err(LuauError::InvalidInput(format!(
                    "Cannot qualify module moves when the stock require is replaced in {}",
                    importer.display()
                )));
            }
            if scan.status != super::LuauRequireScanStatus::Checked || !scan.diagnostics.is_empty()
            {
                return Err(LuauError::InvalidInput(format!(
                    "Cannot qualify static require references in {} (the pinned parser did not accept the authored source)",
                    importer.display()
                )));
            }
            if opaque.contains(&importer) {
                raw_sites.push((importer, scan.requires));
            }
        }
        for importer in stock_opaque {
            cancelled(cancellation)?;
            let text = snapshot.source(&importer).ok_or_else(|| {
                LuauError::Transport("Missing captured stock Lua module move source".into())
            })?;
            let sites = stock_lua_require_sites(&importer, text)?;
            raw_sites.push((importer, sites));
        }
        for (importer, sites) in raw_sites {
            // The resolved source plan deliberately doesn't analyze these
            // implementation bodies. The static refactoring must consider
            // their actual authored require literals as well.
            for site in sites {
                let alias_base = site
                    .literal
                    .strip_prefix('@')
                    .and_then(|name| name.split('/').next())
                    .and_then(|alias| resolved.config.alias_target(&importer, alias))
                    .map(|target| target.path.as_path());
                let authored = modules.resolve_luau_requirement_with_declarations(
                    &importer,
                    &site.literal,
                    &workspace.config().extension,
                    workspace.require_path_separator(),
                    alias_base,
                    &resolved.declarations,
                );
                match authored {
                    Ok(module)
                        if !host.modules.contains_key(&site.literal)
                            && !host.modules.contains_key(&module.canonical_runtime_key)
                            && !game_keys.contains(site.literal.as_str())
                            && !game_keys.contains(module.canonical_runtime_key.as_str()) =>
                    {
                        additional_requires.push(LuauResolvedRequire {
                            importer: importer.clone(),
                            literal: site.literal,
                            span: site.span,
                            type_only: site.type_only,
                            origin: LuauRequireOrigin::Authored,
                            module,
                        });
                    }
                    Err(crate::LuauModuleResolutionError::Missing) => {
                        // An unresolved (or known stock host) literal is not
                        // a qualified authored reference. Do not edit it.
                    }
                    _ => {
                        return Err(LuauError::InvalidInput(format!(
                            "Cannot qualify static require '{}' in runtime source {}",
                            site.literal,
                            importer.display()
                        )));
                    }
                }
            }
        }
        rename_edits(
            pairs,
            resolved,
            &additional_requires,
            config_sources,
            snapshot,
            workspace,
            modules,
            host,
            cancellation,
        )
    }
}
