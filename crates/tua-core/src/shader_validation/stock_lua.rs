//! Find literal shader loads in ordinary Lua, including LuaJIT syntax and
//! runtime bodies with a separate Luau declaration. This needs lexical
//! binding information from the stock Lua tree and no type environment.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::asset::{self, AssetIndex, AssetLoaderKind};
use crate::{AssetCategory, AssetInventory, AssetReference, ProjectAsset, ProjectWorkspace};

use super::{
    append_inline_shader_requests, check_request_limits, shader_validation_requests,
    ShaderValidationRequest,
};

pub(crate) fn stock_lua_shader_requests<'a>(
    workspace: &ProjectWorkspace,
    index: &AssetIndex,
    files: impl IntoIterator<Item = (&'a Path, &'a str)>,
) -> Result<Vec<ShaderValidationRequest>, String> {
    let config = &workspace.config().shaders;
    if config.validate == crate::config::ShaderValidationMode::Off {
        return Ok(Vec::new());
    }
    let roots = workspace.asset_roots();
    let mut references = BTreeMap::<PathBuf, Vec<AssetReference>>::new();
    let mut requests = Vec::new();
    for (path, source) in files {
        if workspace.is_ignored(path)
            || workspace.is_type_library_path(path)
            || !(source.contains("newShader") || source.contains("shader"))
        {
            continue;
        }
        let Ok(parsed) = crate::parse_lua_source(path, source) else {
            continue;
        };
        let scope = crate::scope::scope_map_parsed_source(&parsed);
        for metadata in
            asset::collect_asset_metadata_with_scope(&parsed, &roots, Some(index), &scope)
        {
            if metadata.kind != AssetLoaderKind::Shader {
                continue;
            }
            if let Some(asset_path) = asset::resolved_asset_path(&metadata, &roots, Some(index)) {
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
        let inline = asset::inline_shaders(&parsed, &scope);
        append_inline_shader_requests(path, &inline, config, &mut requests)?;
    }
    let assets = index
        .files()
        .filter_map(|(path, relative_path, extension, dimensions)| {
            references.remove(path).map(|references| ProjectAsset {
                path: path.to_path_buf(),
                relative_path: relative_path.to_owned(),
                category: AssetCategory::Shader,
                extension: extension.to_owned(),
                dimensions,
                references,
            })
        })
        .collect();
    let inventory = AssetInventory {
        assets,
        diagnostics: Vec::new(),
    };
    requests.extend(shader_validation_requests(&inventory, config, |path| {
        crate::input_limits::read_source(path)
            .map_err(|error| format!("{}: {error}", path.display()))
    })?);
    check_request_limits(&requests)?;
    Ok(requests)
}
