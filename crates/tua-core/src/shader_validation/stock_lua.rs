//! Collect authored asset loaders and inline shaders from stock Lua.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use full_moon::{ast::FunctionCall, visitors::Visitor};

use crate::asset::{
    self, AssetIndex, AssetLoaderCall, AssetLoaderKind, AssetMetadata, InlineShader,
};
use crate::{
    AssetCategory, AssetReference, ProjectAsset, ProjectWorkspace, VfsFile, VfsSourceVersion,
};

use super::{append_inline_shader_requests, check_request_limits, ShaderValidationRequest};

type LoaderReferences = BTreeMap<PathBuf, Vec<AssetReference>>;
pub(crate) type StockLuaAssetFact = (PathBuf, AssetMetadata, PathBuf);

pub(crate) fn group_asset_references(
    facts: impl IntoIterator<Item = StockLuaAssetFact>,
) -> LoaderReferences {
    let mut references = LoaderReferences::new();
    for (path, metadata, asset) in facts {
        references.entry(asset).or_default().push(AssetReference {
            path,
            span: metadata.span,
            loader_kind: metadata.kind,
        });
    }
    references
}

#[derive(Debug, Default)]
pub(crate) struct StockLuaLoaderCache {
    facts: BTreeMap<PathBuf, (VfsSourceVersion, Arc<LoaderFacts>)>,
}

#[derive(Debug, Default)]
struct LoaderFacts {
    loaders: Vec<AssetLoaderCall>,
    inline: Vec<InlineShader>,
    qualified: bool,
}

impl StockLuaLoaderCache {
    pub(crate) fn retain(&mut self, files: &crate::VfsSnapshot) {
        self.facts.retain(|path, _| {
            files
                .file(path)
                .is_some_and(|file| file.kind() == crate::VfsSourceKind::Lua)
        });
    }

    fn facts(&mut self, file: &VfsFile) -> Arc<LoaderFacts> {
        if let Some((version, facts)) = self.facts.get(file.path()) {
            if *version == file.version() {
                return Arc::clone(facts);
            }
        }
        let facts = Arc::new(collect_loader_facts(file.path(), file.source()));
        self.facts.insert(
            file.path().to_path_buf(),
            (file.version(), Arc::clone(&facts)),
        );
        facts
    }

    #[cfg(feature = "luau-migration-spike")]
    pub(crate) fn asset_at_position(
        &mut self,
        file: &VfsFile,
        position: crate::SourcePosition,
        workspace: &ProjectWorkspace,
        index: &AssetIndex,
    ) -> Option<AssetMetadata> {
        if !LoaderSelection::Assets.may_match(file.source()) {
            return None;
        }
        let facts = self.facts(file);
        let loader = facts
            .loaders
            .iter()
            .find(|loader| asset::contains_position(loader.path_span, position))?;
        Some(asset::validate_asset_with_index(
            loader.kind,
            &loader.path,
            loader.path_span,
            &workspace.asset_roots(),
            Some(index),
        ))
    }
}

fn collect_loader_facts(path: &Path, source: &str) -> LoaderFacts {
    let Ok(parsed) = crate::parse_lua_source(path, source) else {
        return LoaderFacts::default();
    };

    struct Collect<'a> {
        scope: &'a crate::scope::ScopeMap,
        facts: LoaderFacts,
    }
    impl Visitor for Collect<'_> {
        fn visit_function_call(&mut self, call: &FunctionCall) {
            if let Some(loader) = asset::asset_loader_call(call) {
                if asset::loader_binding_is_builtin(self.scope, call) {
                    self.facts.loaders.push(loader);
                }
            } else if let Some(inline) = asset::inline_shader_call(call) {
                if asset::loader_binding_is_builtin(self.scope, call) {
                    self.facts.inline.push(inline);
                }
            }
        }
    }

    let scope = crate::scope::stock_lua_scope_map(&parsed);
    let mut collect = Collect {
        scope: &scope,
        facts: LoaderFacts {
            qualified: true,
            ..LoaderFacts::default()
        },
    };
    collect.visit_ast(&parsed.ast);
    collect.facts
}

pub(crate) fn stock_lua_shader_requests(
    workspace: &ProjectWorkspace,
    index: &AssetIndex,
    cache: &mut StockLuaLoaderCache,
    files: &crate::VfsSnapshot,
    owns: impl Fn(&Path) -> bool,
) -> Result<Vec<ShaderValidationRequest>, String> {
    let config = &workspace.config().shaders;
    if config.validate == crate::config::ShaderValidationMode::Off {
        return Ok(Vec::new());
    }
    let targets = config.targets.iter().copied().collect::<BTreeSet<_>>();
    let mut requests = Vec::new();
    let mut references = collect_stock_lua_shader_references(
        workspace,
        index,
        cache,
        files,
        owns,
        |path, inline| append_inline_shader_requests(path, inline, config, &mut requests),
    )?;

    // Use the exact indexed shader and include bytes. The editor can overlay
    // either independently, and an idle job must not read a newer disk file.
    for (path, relative_path, extension, dimensions) in index.files() {
        let Some(references) = references.remove(path) else {
            continue;
        };
        let Some(shader) = index
            .shader(path)
            .filter(|shader| !shader.missing_entry_point())
        else {
            continue;
        };
        let project_asset = ProjectAsset {
            path: path.to_path_buf(),
            relative_path: relative_path.to_owned(),
            extension: extension.to_owned(),
            category: AssetCategory::Shader,
            dimensions,
            references,
        };
        for target in &targets {
            requests.push(ShaderValidationRequest {
                source_origin: None,
                source_map: shader.source_map.as_deref().cloned(),
                mode: config.validate,
                asset: project_asset.clone(),
                target: *target,
                source: shader.source.to_string(),
            });
            check_request_limits(&requests)?;
        }
    }
    Ok(requests)
}

pub(crate) fn collect_stock_lua_shader_references(
    workspace: &ProjectWorkspace,
    index: &AssetIndex,
    cache: &mut StockLuaLoaderCache,
    files: &crate::VfsSnapshot,
    owns: impl Fn(&Path) -> bool,
    inline: impl FnMut(&Path, &[InlineShader]) -> Result<(), String>,
) -> Result<LoaderReferences, String> {
    let (facts, _) = collect_stock_lua_loaders(
        workspace,
        index,
        cache,
        files,
        owns,
        LoaderSelection::Shaders,
        inline,
    )?;
    Ok(group_asset_references(facts))
}

enum LoaderSelection {
    Shaders,
    #[cfg(feature = "luau-migration-spike")]
    Assets,
}

impl LoaderSelection {
    fn may_match(&self, source: &str) -> bool {
        match self {
            Self::Shaders => source.contains("newShader") || source.contains("shader"),
            #[cfg(feature = "luau-migration-spike")]
            Self::Assets => {
                source.contains("love")
                    || asset::IMPLICIT_ASSET_LOADERS
                        .iter()
                        .any(|kind| source.contains(kind.name()))
            }
        }
    }

    fn includes(&self, kind: AssetLoaderKind) -> bool {
        match self {
            Self::Shaders => kind == AssetLoaderKind::Shader,
            #[cfg(feature = "luau-migration-spike")]
            Self::Assets => true,
        }
    }
}

#[cfg(feature = "luau-migration-spike")]
pub(crate) fn collect_stock_lua_asset_facts(
    workspace: &ProjectWorkspace,
    index: &AssetIndex,
    cache: &mut StockLuaLoaderCache,
    files: &crate::VfsSnapshot,
    owns: impl Fn(&Path) -> bool,
) -> (Vec<StockLuaAssetFact>, bool) {
    match collect_stock_lua_loaders(
        workspace,
        index,
        cache,
        files,
        owns,
        LoaderSelection::Assets,
        |_, _| Ok::<_, std::convert::Infallible>(()),
    ) {
        Ok(inventory) => inventory,
        Err(never) => match never {},
    }
}

fn collect_stock_lua_loaders<E>(
    workspace: &ProjectWorkspace,
    index: &AssetIndex,
    cache: &mut StockLuaLoaderCache,
    files: &crate::VfsSnapshot,
    owns: impl Fn(&Path) -> bool,
    selection: LoaderSelection,
    mut inline: impl FnMut(&Path, &[InlineShader]) -> Result<(), E>,
) -> Result<(Vec<StockLuaAssetFact>, bool), E> {
    cache.retain(files);
    let roots = workspace.asset_roots();
    let mut asset_facts = Vec::new();
    let mut complete = true;
    for file in files
        .files()
        .filter(|file| file.kind() == crate::VfsSourceKind::Lua)
    {
        let path = file.path();
        if !owns(path)
            || workspace.is_ignored(path)
            || workspace.is_type_library_path(path)
            || !selection.may_match(file.source())
        {
            continue;
        }
        let facts = cache.facts(file);
        complete &= facts.qualified;
        for loader in facts
            .loaders
            .iter()
            .filter(|loader| selection.includes(loader.kind))
        {
            let metadata = asset::validate_asset_with_index(
                loader.kind,
                &loader.path,
                loader.path_span,
                &roots,
                Some(index),
            );
            if let Some(asset_path) = index
                .resolved_indexed_path(&metadata)
                .filter(|path| owns(path))
            {
                asset_facts.push((path.to_path_buf(), metadata, asset_path));
            }
        }
        inline(path, &facts.inline)?;
    }

    Ok((asset_facts, complete))
}
