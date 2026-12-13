//! Collect shader facts from stock Lua without a type environment.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use full_moon::{ast::FunctionCall, visitors::Visitor};

use crate::asset::{self, AssetIndex, AssetLoaderCall, AssetLoaderKind, InlineShader};
use crate::{
    AssetCategory, AssetReference, ProjectAsset, ProjectWorkspace, VfsFile, VfsSourceVersion,
};

use super::{append_inline_shader_requests, check_request_limits, ShaderValidationRequest};

#[derive(Debug, Default)]
pub(crate) struct StockLuaShaderCache {
    facts: BTreeMap<PathBuf, (VfsSourceVersion, Arc<ShaderFacts>)>,
}

#[derive(Debug, Default)]
struct ShaderFacts {
    loaders: Vec<AssetLoaderCall>,
    inline: Vec<InlineShader>,
}

impl StockLuaShaderCache {
    pub(crate) fn retain(&mut self, files: &crate::VfsSnapshot) {
        self.facts.retain(|path, _| {
            files
                .file(path)
                .is_some_and(|file| file.kind() == crate::VfsSourceKind::Lua)
        });
    }

    fn facts(&mut self, file: &VfsFile) -> Arc<ShaderFacts> {
        if let Some((version, facts)) = self.facts.get(file.path()) {
            if *version == file.version() {
                return Arc::clone(facts);
            }
        }
        let facts = Arc::new(collect_shader_facts(file.path(), file.source()));
        self.facts.insert(
            file.path().to_path_buf(),
            (file.version(), Arc::clone(&facts)),
        );
        facts
    }
}

fn collect_shader_facts(path: &Path, source: &str) -> ShaderFacts {
    if !(source.contains("newShader") || source.contains("shader")) {
        return ShaderFacts::default();
    }
    let Ok(parsed) = crate::parse_lua_source(path, source) else {
        return ShaderFacts::default();
    };

    struct Collect<'a> {
        scope: &'a crate::scope::ScopeMap,
        facts: ShaderFacts,
    }
    impl Visitor for Collect<'_> {
        fn visit_function_call(&mut self, call: &FunctionCall) {
            if let Some(loader) = asset::asset_loader_call(call)
                .filter(|loader| loader.kind == AssetLoaderKind::Shader)
            {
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

    let scope = crate::scope::scope_map_parsed_source(&parsed);
    let mut collect = Collect {
        scope: &scope,
        facts: ShaderFacts::default(),
    };
    collect.visit_ast(&parsed.ast);
    collect.facts
}

pub(crate) fn stock_lua_shader_requests(
    workspace: &ProjectWorkspace,
    index: &AssetIndex,
    cache: &mut StockLuaShaderCache,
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
    cache: &mut StockLuaShaderCache,
    files: &crate::VfsSnapshot,
    owns: impl Fn(&Path) -> bool,
    mut inline: impl FnMut(&Path, &[InlineShader]) -> Result<(), String>,
) -> Result<BTreeMap<PathBuf, Vec<AssetReference>>, String> {
    cache.retain(files);
    let roots = workspace.asset_roots();
    let mut references = BTreeMap::<PathBuf, Vec<AssetReference>>::new();
    for file in files
        .files()
        .filter(|file| file.kind() == crate::VfsSourceKind::Lua)
    {
        let path = file.path();
        if !owns(path) || workspace.is_ignored(path) || workspace.is_type_library_path(path) {
            continue;
        }
        let facts = cache.facts(file);
        for loader in &facts.loaders {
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
                references
                    .entry(asset_path)
                    .or_default()
                    .push(AssetReference {
                        path: path.to_path_buf(),
                        span: metadata.span,
                        loader_kind: AssetLoaderKind::Shader,
                    });
            }
        }
        inline(path, &facts.inline)?;
    }

    Ok(references)
}
