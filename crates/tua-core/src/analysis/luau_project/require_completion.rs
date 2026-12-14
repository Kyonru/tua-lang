//! Module-path completions from exact native require-token context and the
//! authoritative immutable project resolver. No disk discovery or parser.
use super::{LuauHostModules, ModulePathIndex, ResolvedRevision};
use crate::analysis::luau_definitions::qualified_game_runtime_modules;
use crate::analysis::luau_project_config::LuauAliasTarget;
use crate::analysis::luau_spike::{
    LuauCancellation, LuauCompletionEntryKind, LuauCompletionFact, LuauCompletionParentheses,
    LuauCompletionTypeCorrect, LuauError, LuauQueryResult, LuauRequireCompletionContext,
};
use crate::{LuauModuleResolutionError, ProjectSourceKind, ProjectWorkspace};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

const MAX_REQUIRE_COMPLETIONS: usize = 1024;

/// Pure path spelling, not resolution. The resolver is still authoritative
/// about relative roots, init, aliases and canonical package collisions.
pub(super) fn relative_spelling(
    entry: &Path,
    target: &Path,
    full_extension: bool,
) -> Option<String> {
    let mut base = entry.parent()?;
    if entry.file_stem().is_some_and(|stem| stem == "init") {
        base = base.parent()?;
    }
    let target = if full_extension {
        target.to_path_buf()
    } else {
        crate::vfs::module_path_without_runtime_suffix(target)
    };
    let mut parts = super::super::relative_path_parts(base, &target)?;
    if parts.is_empty() {
        return None;
    }
    if parts[0] != ".." {
        parts.insert(0, ".".into());
    }
    Some(parts.join("/"))
}

pub(super) fn alias_spelling(
    alias: &str,
    base: &Path,
    target: &Path,
    full_extension: bool,
) -> Option<String> {
    if base == target {
        return Some(format!("@{alias}"));
    }
    let module = if full_extension {
        target.to_path_buf()
    } else {
        crate::vfs::module_path_without_runtime_suffix(target)
    };
    let tail = module.strip_prefix(base).ok()?;
    if tail.as_os_str().is_empty() {
        return Some(format!("@{alias}"));
    }
    let suffix = tail
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()?
        .join("/");
    Some(format!("@{alias}/{suffix}"))
}

fn prefix_matches(prefix: &str, literal: &str) -> bool {
    if let Some(prefix) = prefix.strip_prefix('@') {
        let Some(literal) = literal.strip_prefix('@') else {
            return false;
        };
        let (prefix_alias, prefix_path) = prefix.split_once('/').unwrap_or((prefix, ""));
        let (literal_alias, literal_path) = literal.split_once('/').unwrap_or((literal, ""));
        if prefix.contains('/') {
            prefix_alias.eq_ignore_ascii_case(literal_alias)
                && literal_path.starts_with(prefix_path)
        } else {
            literal_alias
                .to_ascii_lowercase()
                .starts_with(&prefix_alias.to_ascii_lowercase())
        }
    } else {
        literal.starts_with(prefix)
    }
}

fn alias_base<'a>(
    entry: &'a Path,
    resolved: &'a ResolvedRevision,
    literal: &str,
) -> Option<&'a Path> {
    let alias = literal.strip_prefix('@')?.split('/').next()?;
    if alias.eq_ignore_ascii_case("self") {
        return entry.parent();
    }
    resolved
        .config
        .alias_target(entry, alias)
        .map(|target| target.path.as_path())
}

fn aliases<'a>(
    entry: &'a Path,
    prefix: &str,
    resolved: &'a ResolvedRevision,
) -> Vec<(&'a str, &'a Path)> {
    let requested = prefix
        .strip_prefix('@')
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    let matches = |alias: &str| {
        if prefix.contains('/') {
            alias.eq_ignore_ascii_case(requested)
        } else {
            alias
                .to_ascii_lowercase()
                .starts_with(&requested.to_ascii_lowercase())
        }
    };
    let mut result = Vec::new();
    if matches("self") {
        if let Some(parent) = entry.parent() {
            result.push(("self", parent));
        }
    }
    if let Some(aliases) = resolved.config.aliases_for_source(entry) {
        for LuauAliasTarget {
            path,
            original_case,
            ..
        } in aliases.values()
        {
            if matches(original_case) && !original_case.eq_ignore_ascii_case("self") {
                result.push((original_case.as_str(), path.as_path()));
            }
        }
    }
    result
}

pub(super) fn canonical_spelling(key: &str, prefix: &str) -> String {
    if prefix.contains('/') {
        key.replace('.', "/")
    } else if prefix.contains('.') {
        key.replace('/', ".")
    } else {
        key.to_owned()
    }
}

fn candidate_spellings(
    context: &LuauRequireCompletionContext,
    entry: &Path,
    target: &Path,
    workspace: &ProjectWorkspace,
    resolved: &ResolvedRevision,
    matching_aliases: &[(&str, &Path)],
) -> Vec<String> {
    let prefix = &context.prefix;
    let mut result = Vec::new();
    let plain_lua = workspace.source_classification(entry) == ProjectSourceKind::Lua;
    if prefix.starts_with('@') {
        if !plain_lua {
            for (alias, base) in matching_aliases {
                result.extend(alias_spelling(alias, base, target, false));
                // An explicitly typed file suffix needs an exact spelling,
                // but avoid doubling the ordinary extensionless candidates.
                if prefix
                    .rsplit('/')
                    .next()
                    .is_some_and(|last| last.contains('.'))
                {
                    result.extend(alias_spelling(alias, base, target, true));
                }
            }
        }
    } else if prefix.starts_with('.') {
        if !plain_lua {
            result.extend(relative_spelling(entry, target, false));
            if prefix
                .rsplit('/')
                .next()
                .is_some_and(|last| last.contains('.') && last != "." && last != "..")
            {
                result.extend(relative_spelling(entry, target, true));
            }
        }
    } else {
        result.extend(
            workspace
                .module_name_for_path(target)
                .map(|key| canonical_spelling(&key, prefix)),
        );
        result.extend(
            resolved
                .declarations
                .iter()
                .filter(|(_, paths)| paths.iter().any(|path| path == target))
                .map(|(key, _)| canonical_spelling(key, prefix)),
        );
    }
    result
}

fn completion(context: &LuauRequireCompletionContext, literal: &str) -> LuauCompletionFact {
    LuauCompletionFact {
        kind: LuauCompletionEntryKind::RequirePath,
        callable: false,
        deprecated: false,
        wrong_index_type: false,
        type_correct: LuauCompletionTypeCorrect::None,
        parentheses: LuauCompletionParentheses::None,
        indexed_with_self: false,
        usage_score: 0,
        local_binding_distance: None,
        insert_text: Some(context.quote.literal(literal)),
        filter_text: None,
        snippet: None,
        replacement: Some(context.replace),
        documentation_symbol: None,
        documentation: None,
        documentation_origin: None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn augment_require_completions(
    query: &mut LuauQueryResult,
    entry: &Path,
    workspace: &ProjectWorkspace,
    resolved: &ResolvedRevision,
    modules: &ModulePathIndex,
    host: &LuauHostModules,
    cancellation: Option<&LuauCancellation>,
) -> Result<(), LuauError> {
    let Some(context) = query.require_context.as_ref() else {
        return Ok(());
    };
    let game_keys = qualified_game_runtime_modules(workspace.config())
        .into_iter()
        .filter(|module| module.explicit_qualified)
        .map(|module| module.canonical_runtime_key)
        .collect::<BTreeSet<_>>();
    let matching_aliases = if context.prefix.starts_with('@') {
        aliases(entry, &context.prefix, resolved)
    } else {
        Vec::new()
    };
    let resolve = |literal: &str| {
        modules.resolve_luau_requirement_with_declarations(
            entry,
            literal,
            &workspace.config().extension,
            workspace.require_path_separator(),
            alias_base(entry, resolved, literal),
            &resolved.declarations,
        )
    };
    let cancelled = || {
        if cancellation.is_some_and(LuauCancellation::is_cancelled) {
            Err(LuauError::Cancelled)
        } else {
            Ok(())
        }
    };
    let mut candidates = BTreeSet::new();
    let admitted = resolved.sources.iter().collect::<BTreeSet<_>>();
    let mut paths = resolved.sources.iter().cloned().collect::<BTreeSet<_>>();
    for root in workspace.require_roots() {
        paths.extend(
            modules
                .paths_under(root)
                .filter(|path| {
                    !workspace.is_ignored(path)
                        && matches!(
                            workspace.source_classification(path),
                            ProjectSourceKind::Typed
                                | ProjectSourceKind::Declaration
                                | ProjectSourceKind::Lua
                        )
                })
                .map(Path::to_path_buf),
        );
    }
    for target in &paths {
        cancelled()?;
        if target == entry {
            continue;
        }
        for literal in candidate_spellings(
            context,
            entry,
            target,
            workspace,
            resolved,
            &matching_aliases,
        ) {
            if !prefix_matches(&context.prefix, &literal) || candidates.contains(&literal) {
                continue;
            }
            if resolve(&literal).is_ok_and(|module| {
                (module.analysis_path == *target || module.runtime_path.as_ref() == Some(target))
                    && admitted.contains(&module.analysis_path)
                    && (context.type_only || module.runtime_path.is_some())
                    && !host.modules.contains_key(&literal)
                    && !host.modules.contains_key(&module.canonical_runtime_key)
                    && !game_keys.contains(literal.as_str())
                    && !game_keys.contains(module.canonical_runtime_key.as_str())
            }) {
                candidates.insert(literal);
            }
        }
    }
    // Stock and bundled module names are explicit trusted runtime contracts,
    // not filesystem discoveries. Do not suggest a conflicting authored key.
    if !context.prefix.starts_with(['.', '@']) {
        for key in host
            .modules
            .keys()
            .map(String::as_str)
            .chain(game_keys.iter().copied())
        {
            cancelled()?;
            if prefix_matches(&context.prefix, key)
                && matches!(resolve(key), Err(LuauModuleResolutionError::Missing))
            {
                candidates.insert(key.to_owned());
            }
        }
    }
    query.completion_incomplete = candidates.len() > MAX_REQUIRE_COMPLETIONS;
    let metadata = candidates
        .into_iter()
        .take(MAX_REQUIRE_COMPLETIONS)
        .map(|literal| {
            let facts = completion(context, &literal);
            (literal, facts)
        })
        .collect::<BTreeMap<_, _>>();
    // A proven require literal has a path context, not generic expression
    // suggestions. If no admitted target matches, return an honestly empty list.
    query.completions = metadata
        .keys()
        .map(|literal| (literal.clone(), None))
        .collect();
    query.completion_metadata = metadata;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn luau_require_spelling_preserves_init_parent_and_alias_variants() {
        let entry = PathBuf::from("/project/src/player/init.tua");
        let target = PathBuf::from("/project/src/data/stats.d.luau");
        assert_eq!(
            relative_spelling(&entry, &target, false).as_deref(),
            Some("./data/stats")
        );
        assert_eq!(
            relative_spelling(&entry, &target, true).as_deref(),
            Some("./data/stats.d.luau")
        );
        assert_eq!(
            alias_spelling("Data", Path::new("/project/src/data"), &target, false).as_deref(),
            Some("@Data/stats")
        );
        assert!(prefix_matches("@data/st", "@Data/stats"));
        assert!(!prefix_matches("@data/ST", "@Data/stats"));
    }
}
