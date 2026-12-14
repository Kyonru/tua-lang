mod inline_shaders;
pub(crate) mod shader_includes;
mod shader_uniforms;
pub(crate) use inline_shaders::{inline_shader_call, inline_shaders, map_position, InlineShader};
#[cfg(test)]
use shader_uniforms::shader_uniforms;
pub(crate) use shader_uniforms::{ShaderSource, ShaderUniform, ShaderUniformSet};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use full_moon::ast::{Call, Expression, FunctionArgs, FunctionCall, Index, Prefix, Suffix};
use full_moon::node::Node;
use full_moon::tokenizer::TokenReference;
use full_moon::visitors::Visitor;

use crate::types::{FunctionType, Type};
use crate::{Diagnostic, ParsedSource, SourcePosition, SourceSpan};

#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "camelCase")]
pub enum AssetLoaderKind {
    Image,
    Sound,
    Music,
    Font,
    Shader,
    ImageData,
    ImageFont,
    SoundData,
    Video,
    VideoStream,
    Canvas,
    Quad,
    SpriteBatch,
    Particles,
}

impl AssetLoaderKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Sound => "sound",
            Self::Music => "music",
            Self::Font => "font",
            Self::Shader => "shader",
            Self::ImageData => "imageData",
            Self::ImageFont => "imageFont",
            Self::SoundData => "soundData",
            Self::Video => "video",
            Self::VideoStream => "videoStream",
            Self::Canvas => "canvas",
            Self::Quad => "quad",
            Self::SpriteBatch => "spriteBatch",
            Self::Particles => "particles",
        }
    }

    pub(crate) const fn emitted_callee(self) -> &'static str {
        match self {
            Self::Image => "love.graphics.newImage",
            Self::Sound => "love.audio.newSource",
            Self::Music => "love.audio.newSource",
            Self::Font => "love.graphics.newFont",
            Self::Shader => "love.graphics.newShader",
            Self::ImageData => "love.image.newImageData",
            Self::ImageFont => "love.graphics.newImageFont",
            Self::SoundData => "love.sound.newSoundData",
            Self::Video => "love.graphics.newVideo",
            Self::VideoStream => "love.video.newVideoStream",
            Self::Canvas => "love.graphics.newCanvas",
            Self::Quad => "love.graphics.newQuad",
            Self::SpriteBatch => "love.graphics.newSpriteBatch",
            Self::Particles => "love.graphics.newParticleSystem",
        }
    }

    pub(crate) fn return_type(self) -> Type {
        match self {
            Self::Image => Type::alias("Image"),
            Self::Sound | Self::Music => Type::alias("Source"),
            Self::Font => Type::alias("Font"),
            Self::Shader => Type::alias("Shader"),
            Self::ImageData => Type::alias("ImageData"),
            Self::ImageFont => Type::alias("Font"),
            Self::SoundData => Type::alias("SoundData"),
            Self::Video => Type::alias("Video"),
            Self::VideoStream => Type::alias("VideoStream"),
            Self::Canvas => Type::alias("Canvas"),
            Self::Quad => Type::alias("Quad"),
            Self::SpriteBatch => Type::alias("SpriteBatch"),
            Self::Particles => Type::alias("ParticleSystem"),
        }
    }

    pub const fn return_type_name(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Sound | Self::Music => "Source",
            Self::Font => "Font",
            Self::Shader => "Shader",
            Self::ImageData => "ImageData",
            Self::ImageFont => "Font",
            Self::SoundData => "SoundData",
            Self::Video => "Video",
            Self::VideoStream => "VideoStream",
            Self::Canvas => "Canvas",
            Self::Quad => "Quad",
            Self::SpriteBatch => "SpriteBatch",
            Self::Particles => "ParticleSystem",
        }
    }

    pub(crate) fn function_type(self) -> FunctionType {
        FunctionType::new(self.parameter_types(), self.return_type())
    }

    pub(crate) fn parameter_types(self) -> Vec<Type> {
        match self {
            Self::Image | Self::Sound | Self::Music | Self::Shader | Self::ImageData => {
                vec![Type::string()]
            }
            Self::Font => vec![Type::string(), Type::number()],
            Self::ImageFont => vec![Type::string(), Type::string()],
            Self::SoundData | Self::Video | Self::VideoStream => vec![Type::string()],
            Self::Canvas => vec![Type::number(), Type::number()],
            Self::Quad => vec![
                Type::number(),
                Type::number(),
                Type::number(),
                Type::number(),
                Type::number(),
                Type::number(),
            ],
            Self::SpriteBatch | Self::Particles => vec![Type::alias("Image"), Type::number()],
        }
    }

    pub(crate) const fn parameter_names(self) -> &'static [&'static str] {
        match self {
            Self::Image | Self::Sound | Self::Music | Self::Shader | Self::ImageData => &["path"],
            Self::Font => &["path", "size"],
            Self::ImageFont => &["path", "glyphs"],
            Self::SoundData | Self::Video | Self::VideoStream => &["path"],
            Self::Canvas => &["width", "height"],
            Self::Quad => &["x", "y", "width", "height", "sw", "sh"],
            Self::SpriteBatch => &["image", "size"],
            Self::Particles => &["image", "count"],
        }
    }

    pub(crate) const fn required_argument_count(self) -> usize {
        match self {
            Self::Image | Self::Sound | Self::Music | Self::Shader | Self::ImageData => 1,
            Self::SoundData | Self::Video | Self::VideoStream => 1,
            Self::ImageFont => 2,
            Self::Font | Self::Canvas | Self::SpriteBatch | Self::Particles => 2,
            Self::Quad => 6,
        }
    }

    #[cfg(test)]
    pub(crate) const fn supports_string_sugar(self) -> bool {
        matches!(
            self,
            Self::Image | Self::Sound | Self::Music | Self::Shader | Self::ImageData
        )
    }

    pub(crate) const fn detail(self) -> &'static str {
        match self {
            Self::Image => "function image(path: string): Image",
            Self::Sound => "function sound(path: string): Source",
            Self::Music => "function music(path: string): Source",
            Self::Font => "function font(path: string, size: number): Font",
            Self::Shader => "function shader(path: string): Shader",
            Self::ImageData => "function imageData(path: string): ImageData",
            Self::ImageFont => "function love.graphics.newImageFont(path: string, glyphs: string): Font",
            Self::SoundData => "function love.sound.newSoundData(path: string): SoundData",
            Self::Video => "function love.graphics.newVideo(path: string): Video",
            Self::VideoStream => "function love.video.newVideoStream(path: string): VideoStream",
            Self::Canvas => "function canvas(width: number, height: number): Canvas",
            Self::Quad => {
                "function quad(x: number, y: number, width: number, height: number, sw: number, sh: number): Quad"
            }
            Self::SpriteBatch => "function spriteBatch(image: Image, size: number): SpriteBatch",
            Self::Particles => "function particles(image: Image, count: number): ParticleSystem",
        }
    }

    pub(crate) const fn documentation(self) -> &'static str {
        match self {
            Self::Image => {
                "Loads an image asset. Emits love.graphics.newImage(path) in generated Lua."
            }
            Self::Sound => {
                "Loads a static sound asset. Emits love.audio.newSource(path, \"static\") in generated Lua."
            }
            Self::Music => {
                "Loads a streaming music asset. Emits love.audio.newSource(path, \"stream\") in generated Lua."
            }
            Self::Font => "Loads a font asset. Emits love.graphics.newFont(path, size) in generated Lua.",
            Self::Shader => {
                "Loads a shader asset. Emits love.graphics.newShader(path) in generated Lua."
            }
            Self::ImageData => {
                "Loads image data. Emits love.image.newImageData(path) in generated Lua."
            }
            Self::ImageFont => {
                "Loads an image font asset. Emits love.graphics.newImageFont(path, glyphs) in generated Lua."
            }
            Self::SoundData => {
                "Loads sound data. Emits love.sound.newSoundData(path) in generated Lua."
            }
            Self::Video => "Loads a video asset. Emits love.graphics.newVideo(path) in generated Lua.",
            Self::VideoStream => {
                "Loads a video stream. Emits love.video.newVideoStream(path) in generated Lua."
            }
            Self::Canvas => {
                "Creates a canvas. Emits love.graphics.newCanvas(width, height) in generated Lua."
            }
            Self::Quad => "Creates a quad. Emits love.graphics.newQuad(...) in generated Lua.",
            Self::SpriteBatch => {
                "Creates a sprite batch. Emits love.graphics.newSpriteBatch(image, size) in generated Lua."
            }
            Self::Particles => {
                "Creates a particle system. Emits love.graphics.newParticleSystem(image, count) in generated Lua."
            }
        }
    }

    pub const fn supported_extensions(self) -> &'static [&'static str] {
        match self {
            Self::Image | Self::ImageData | Self::ImageFont => {
                &["bmp", "exr", "hdr", "jpeg", "jpg", "pic", "png", "tga"]
            }
            Self::Sound | Self::Music | Self::SoundData => &["flac", "mp3", "ogg", "wav"],
            Self::Font => &["otf", "ttf"],
            Self::Shader => &["frag", "fs", "glsl", "vert", "vs"],
            Self::Video | Self::VideoStream => &["ogg", "ogm", "ogv"],
            Self::Canvas | Self::Quad | Self::SpriteBatch | Self::Particles => &[],
        }
    }

    pub const fn asset_label(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Sound => "sound",
            Self::Music => "music",
            Self::Font => "font",
            Self::Shader => "shader",
            Self::ImageData => "image data",
            Self::ImageFont => "image font",
            Self::SoundData => "sound data",
            Self::Video => "video",
            Self::VideoStream => "video stream",
            Self::Canvas => "canvas",
            Self::Quad => "quad",
            Self::SpriteBatch => "sprite batch",
            Self::Particles => "particle system",
        }
    }

    pub const fn has_asset_path(self) -> bool {
        match self {
            Self::Image
            | Self::Sound
            | Self::Music
            | Self::Font
            | Self::Shader
            | Self::ImageData
            | Self::ImageFont
            | Self::SoundData
            | Self::Video
            | Self::VideoStream => true,
            Self::Canvas | Self::Quad | Self::SpriteBatch | Self::Particles => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssetMetadata {
    pub kind: AssetLoaderKind,
    pub relative_path: String,
    pub canonical_path: Option<String>,
    pub extension: Option<String>,
    pub span: SourceSpan,
    pub inferred_love_type: &'static str,
    pub status: AssetValidationStatus,
    pub dimensions: Option<(u32, u32)>,
    pub duration_seconds: Option<f32>,
}

impl AssetMetadata {
    pub fn validation_label(&self) -> &'static str {
        match self.status {
            AssetValidationStatus::Valid => "valid",
            AssetValidationStatus::Unchecked => "unchecked",
            AssetValidationStatus::Missing => "missing",
            AssetValidationStatus::UnsupportedExtension => "unsupported extension",
            AssetValidationStatus::WrongKind => "wrong asset type",
            AssetValidationStatus::PathCaseMismatch => "path casing differs",
        }
    }

    pub fn hover_markdown(&self) -> String {
        let mut lines = vec![
            format!("asset `{}`", self.relative_path),
            format!("kind: {}", self.kind.asset_label()),
            format!("LOVE type: {}", self.inferred_love_type),
            format!("status: {}", self.validation_label()),
        ];

        if let Some(extension) = &self.extension {
            lines.push(format!("extension: .{extension}"));
        }

        if self.status == AssetValidationStatus::PathCaseMismatch {
            if let Some(canonical_path) = &self.canonical_path {
                lines.push(format!("filesystem path: `{canonical_path}`"));
            }
        }

        if let Some((width, height)) = self.dimensions {
            lines.push(format!("dimensions: {width}x{height}"));
        }

        if let Some(duration) = self.duration_seconds {
            lines.push(format!("duration: {duration:.2}s"));
        }

        lines.join("\n")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssetValidationStatus {
    Valid,
    Missing,
    UnsupportedExtension,
    WrongKind,
    PathCaseMismatch,
    Unchecked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AssetCategory {
    Image,
    Audio,
    AudioVideo,
    Font,
    Shader,
    Video,
}

impl AssetCategory {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Audio => "audio",
            Self::AudioVideo => "audioVideo",
            Self::Font => "font",
            Self::Shader => "shader",
            Self::Video => "video",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Image => "Images",
            Self::Audio => "Audio",
            Self::AudioVideo => "Audio / Video",
            Self::Font => "Fonts",
            Self::Shader => "Shaders",
            Self::Video => "Video",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetReference {
    pub path: PathBuf,
    pub span: SourceSpan,
    pub loader_kind: AssetLoaderKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectAsset {
    pub path: PathBuf,
    pub relative_path: String,
    pub category: AssetCategory,
    pub extension: String,
    pub dimensions: Option<(u32, u32)>,
    pub references: Vec<AssetReference>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AssetInventory {
    pub assets: Vec<ProjectAsset>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AssetPathCandidate {
    pub path: String,
    pub kind: AssetLoaderKind,
    pub extension: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AssetIndex {
    roots: Vec<PathBuf>,
    by_relative: BTreeMap<String, AssetIndexEntry>,
    by_folded_relative: BTreeMap<String, Option<String>>,
    by_absolute: BTreeMap<PathBuf, String>,
    // Captured disk-only shader and include inputs. All overlay expansion
    // and restoration use this immutable baseline until explicit refresh.
    shader_inputs: BTreeMap<PathBuf, Arc<str>>,
    virtual_shaders: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
struct AssetIndexEntry {
    relative_path: String,
    absolute_path: PathBuf,
    extension: Option<String>,
    dimensions: Option<(u32, u32)>,
    shader: Option<ShaderSource>,
    shader_dependencies: BTreeSet<PathBuf>,
}

impl AssetIndex {
    #[cfg(test)]
    pub(crate) fn from_roots(roots: &[PathBuf]) -> Self {
        Self::from_roots_with_previous(roots, None)
    }

    pub(crate) fn from_roots_with_previous(roots: &[PathBuf], previous: Option<&Self>) -> Self {
        let roots = normalize_asset_roots(roots);
        let mut index = Self {
            roots: roots.clone(),
            by_relative: BTreeMap::new(),
            by_folded_relative: BTreeMap::new(),
            by_absolute: BTreeMap::new(),
            shader_inputs: BTreeMap::new(),
            virtual_shaders: BTreeSet::new(),
        };

        for root in roots {
            collect_asset_index_entries(&root, &root, &mut index);
        }

        let mut remaining = 16 * 1024 * 1024;
        let mut input_remaining = 16 * 1024 * 1024;
        for entry in index.by_relative.values_mut() {
            if entry
                .extension
                .as_deref()
                .and_then(asset_category_for_extension)
                != Some(AssetCategory::Shader)
            {
                continue;
            }
            let previous = previous
                .and_then(|old| old.entry_for_path(&entry.relative_path))
                .filter(|old| old.absolute_path == entry.absolute_path)
                .and_then(|entry| entry.shader.as_ref());
            // Runtime-relative include paths are rooted at the most specific
            // configured root (e.g. src/, not its enclosing workspace).
            let shader_root = index
                .roots
                .iter()
                .filter(|root| entry.absolute_path.starts_with(root))
                .max_by_key(|root| root.components().count());
            let shader = shader_root.and_then(|root| {
                let relative = entry.absolute_path.strip_prefix(root).ok()?;
                let source = capture_shader_input(
                    root,
                    &entry.absolute_path,
                    &mut index.shader_inputs,
                    &mut input_remaining,
                )
                .ok()?;
                let expanded =
                    shader_includes::expand_shader_includes(root, relative, &source, |path| {
                        capture_shader_input(
                            root,
                            path,
                            &mut index.shader_inputs,
                            &mut input_remaining,
                        )
                    });
                if let Ok(expanded) = &expanded {
                    entry.shader_dependencies = expanded
                        .dependencies
                        .iter()
                        .map(|path| root.join(path))
                        .collect();
                }
                ShaderSource::from_include_result(source, expanded, previous)
            });
            if let Some(shader) = shader {
                if shader.source.len() <= remaining {
                    remaining -= shader.source.len();
                    entry.shader = Some(shader);
                }
            }
        }
        index
    }

    pub(crate) fn shader(&self, path: &Path) -> Option<&ShaderSource> {
        self.by_absolute
            .get(&normalize_path_components(path))
            .and_then(|relative| self.by_relative.get(relative))?
            .shader
            .as_ref()
    }

    pub(crate) fn captured_shader_source(&self, path: &Path) -> Option<&str> {
        self.shader_inputs.get(path).map(AsRef::as_ref)
    }

    /// Rebuild only the affected shader/include closure, with every current
    /// unsaved overlay visible together. Clearing an overlay restores the
    /// captured disk bytes and performs no implicit disk scan/read.
    pub(crate) fn update_shader_overlays(
        &mut self,
        overlays: &BTreeMap<PathBuf, String>,
        changed: Option<&Path>,
    ) {
        let changed = changed.map(normalize_path_components);
        let removed = self
            .virtual_shaders
            .iter()
            .filter(|path| !overlays.contains_key(*path))
            .cloned()
            .collect::<Vec<_>>();
        if !removed.is_empty() {
            self.by_relative
                .retain(|_, entry| !removed.contains(&entry.absolute_path));
            for path in removed {
                self.virtual_shaders.remove(&path);
            }
            self.rebuild_asset_lookup();
        }
        // Unsaved new shader files are legitimate source overlays. Never
        // read an unadmitted path to populate their metadata.
        for path in overlays.keys() {
            let path = normalize_path_components(path);
            if self.by_absolute.contains_key(&path)
                || path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .map(str::to_ascii_lowercase)
                    .as_deref()
                    .and_then(asset_category_for_extension)
                    != Some(AssetCategory::Shader)
            {
                continue;
            }
            let extension = path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase);
            let mut inserted = false;
            for root in &self.roots {
                let Ok(relative_path) = path.strip_prefix(root) else {
                    continue;
                };
                if !relative_path
                    .components()
                    .all(|component| matches!(component, std::path::Component::Normal(_)))
                {
                    continue;
                }
                let relative = normalize_relative_path(relative_path);
                if relative.is_empty() || self.by_relative.contains_key(&relative) {
                    continue;
                }
                self.by_relative.insert(
                    relative.clone(),
                    AssetIndexEntry {
                        relative_path: relative,
                        absolute_path: path.clone(),
                        extension: extension.clone(),
                        dimensions: None,
                        shader: None,
                        shader_dependencies: BTreeSet::new(),
                    },
                );
                inserted = true;
            }
            if inserted {
                self.virtual_shaders.insert(path);
                self.rebuild_asset_lookup();
            }
        }

        let roots = self.roots.clone();
        let inputs = &self.shader_inputs;
        let read = |path: &Path| -> Result<String, String> {
            let path = normalize_path_components(path);
            if let Some(source) = overlays.get(&path) {
                if source.len() > shader_uniforms::MAX_SHADER_BYTES {
                    return Err("shader overlay exceeds its byte bound".to_owned());
                }
                return Ok(source.clone());
            }
            inputs
                .get(&path)
                .map(|source| source.to_string())
                .ok_or_else(|| "shader source is absent from captured inputs".to_owned())
        };
        for entry in self.by_relative.values_mut().filter(|entry| {
            entry
                .extension
                .as_deref()
                .and_then(asset_category_for_extension)
                == Some(AssetCategory::Shader)
        }) {
            let Some(root) = roots
                .iter()
                .filter(|root| entry.absolute_path.starts_with(root))
                .max_by_key(|root| root.components().count())
            else {
                continue;
            };
            let affected = |path: &Path| {
                path == entry.absolute_path
                    || entry.shader_dependencies.contains(path)
                    || (path.starts_with(root)
                        && entry
                            .shader
                            .as_ref()
                            .is_none_or(|shader| shader.include_error.is_some()))
            };
            if !changed.as_ref().map_or_else(
                || overlays.keys().any(|path| affected(path)),
                |path| affected(path),
            ) {
                continue;
            }
            let Ok(relative) = entry.absolute_path.strip_prefix(root) else {
                continue;
            };
            let Ok(raw) = read(&entry.absolute_path) else {
                entry.shader = None;
                continue;
            };
            let expanded =
                shader_includes::expand_shader_includes_owned(root, relative, &raw, &read);
            if let Ok(expanded) = &expanded {
                entry.shader_dependencies = expanded
                    .dependencies
                    .iter()
                    .map(|path| root.join(path))
                    .collect();
            }
            entry.shader = ShaderSource::from_include_result(raw, expanded, entry.shader.as_ref());
        }
    }

    fn rebuild_asset_lookup(&mut self) {
        self.by_folded_relative.clear();
        self.by_absolute.clear();
        for (relative, entry) in &self.by_relative {
            self.by_absolute
                .insert(entry.absolute_path.clone(), relative.clone());
            self.by_folded_relative
                .entry(fold_asset_path(relative))
                .and_modify(|existing| {
                    if existing.as_deref() != Some(relative.as_str()) {
                        *existing = None;
                    }
                })
                .or_insert_with(|| Some(relative.clone()));
        }
    }

    #[cfg(feature = "luau-migration-spike")]
    pub(crate) fn shader_contract_models(
        &self,
        excluded_roots: &[PathBuf],
    ) -> Vec<(String, PathBuf, ShaderSource)> {
        self.by_relative
            .values()
            .filter_map(|entry| {
                if !asset_path_is_visible(
                    &entry.absolute_path,
                    &entry.relative_path,
                    &self.roots,
                    excluded_roots,
                ) {
                    return None;
                }
                Some((
                    entry.relative_path.clone(),
                    entry.absolute_path.clone(),
                    entry.shader.clone()?,
                ))
            })
            .collect()
    }

    pub(crate) fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub(crate) fn complete_paths(
        &self,
        kind: AssetLoaderKind,
        prefix: &str,
        excluded_roots: &[PathBuf],
    ) -> Vec<AssetPathCandidate> {
        self.by_relative
            .values()
            .filter_map(|entry| {
                let extension = entry.extension.as_deref()?;

                if !kind.supported_extensions().contains(&extension) {
                    return None;
                }

                if !asset_path_is_visible(
                    &entry.absolute_path,
                    &entry.relative_path,
                    &self.roots,
                    excluded_roots,
                ) || !asset_path_matches(&entry.relative_path, prefix)
                {
                    return None;
                }

                Some(AssetPathCandidate {
                    path: entry.relative_path.clone(),
                    kind,
                    extension: Some(extension.to_owned()),
                })
            })
            .collect()
    }

    fn entry_for_path(&self, relative_path: &str) -> Option<&AssetIndexEntry> {
        self.entry_for_path_with_case(relative_path)
            .map(|(entry, _)| entry)
    }

    fn entry_for_path_with_case(&self, relative_path: &str) -> Option<(&AssetIndexEntry, bool)> {
        let path = Path::new(relative_path);

        if path.is_absolute() {
            let normalized = normalize_path_components(path);

            return self
                .by_absolute
                .get(&normalized)
                .and_then(|relative| self.by_relative.get(relative))
                .map(|entry| (entry, false));
        }

        if let Some(entry) = self.by_relative.get(relative_path) {
            return Some((entry, false));
        }

        let canonical = self
            .by_folded_relative
            .get(&fold_asset_path(relative_path))?
            .as_ref()?;

        self.by_relative.get(canonical).map(|entry| (entry, true))
    }

    pub(crate) fn resolved_indexed_path(&self, metadata: &AssetMetadata) -> Option<PathBuf> {
        if !matches!(
            metadata.status,
            AssetValidationStatus::Valid | AssetValidationStatus::PathCaseMismatch
        ) {
            return None;
        }
        self.entry_for_path(&metadata.relative_path)
            .map(|entry| entry.absolute_path.clone())
    }

    pub(crate) fn files(&self) -> impl Iterator<Item = (&Path, &str, &str, Option<(u32, u32)>)> {
        self.by_absolute
            .iter()
            .filter_map(|(absolute_path, relative_path)| {
                let entry = self.by_relative.get(relative_path)?;
                Some((
                    absolute_path.as_path(),
                    entry.relative_path.as_str(),
                    entry.extension.as_deref()?,
                    entry.dimensions,
                ))
            })
    }
}

/// The authored implicit helper set. Native declarations, runtime lowering,
/// and existing asset tooling all use these same authoritative kinds.
pub(crate) const IMPLICIT_ASSET_LOADERS: &[AssetLoaderKind] = &[
    AssetLoaderKind::Image,
    AssetLoaderKind::Sound,
    AssetLoaderKind::Music,
    AssetLoaderKind::Font,
    AssetLoaderKind::Shader,
    AssetLoaderKind::ImageData,
    AssetLoaderKind::Canvas,
    AssetLoaderKind::Quad,
    AssetLoaderKind::SpriteBatch,
    AssetLoaderKind::Particles,
];

pub(crate) fn loader_kind(name: &str) -> Option<AssetLoaderKind> {
    IMPLICIT_ASSET_LOADERS
        .iter()
        .copied()
        .find(|kind| kind.name() == name)
}

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    &[
        "Body",
        "Canvas",
        "Font",
        "Image",
        "ImageData",
        "ParticleSystem",
        "Quad",
        "Shader",
        "Source",
        "SoundData",
        "SpriteBatch",
        "Video",
        "VideoStream",
        "World",
    ]
}

pub(crate) fn asset_loader_kind_for_callee_parts(parts: &[String]) -> Option<AssetLoaderKind> {
    asset_loader_spec_for_callee_parts(parts).map(|spec| spec.kind)
}

pub(crate) fn asset_source_type_label(path: &str) -> Option<&'static str> {
    asset_extension(path)
        .as_deref()
        .and_then(source_type_label_for_extension)
}

#[cfg(test)]
pub(crate) fn collect_asset_metadata(
    parsed: &ParsedSource,
    asset_roots: &[PathBuf],
) -> Vec<AssetMetadata> {
    collect_asset_metadata_with_index(parsed, asset_roots, None)
}

#[cfg(test)]
pub(crate) fn collect_asset_metadata_with_index(
    parsed: &ParsedSource,
    asset_roots: &[PathBuf],
    asset_index: Option<&AssetIndex>,
) -> Vec<AssetMetadata> {
    let scope = crate::scope::scope_map_parsed_source(parsed);
    collect_asset_metadata_with_scope(parsed, asset_roots, asset_index, &scope)
}

pub(crate) fn collect_asset_metadata_with_scope(
    parsed: &ParsedSource,
    asset_roots: &[PathBuf],
    asset_index: Option<&AssetIndex>,
    scope: &crate::scope::ScopeMap,
) -> Vec<AssetMetadata> {
    let mut visitor = AssetVisitor {
        scope,
        assets: Vec::new(),
        roots: if asset_index.is_some() {
            normalize_asset_roots_without_fs(asset_roots)
        } else {
            normalize_asset_roots(asset_roots)
        },
        index: asset_index,
    };

    visitor.visit_ast(&parsed.ast);
    for declaration in &parsed.sprite_declarations {
        if let Some(metadata) =
            crate::sprite::asset_metadata_for_declaration(declaration, &visitor.roots, asset_index)
        {
            visitor.assets.push(metadata);
        }
    }
    visitor.assets
}

pub(crate) fn asset_at_position(
    assets: &[AssetMetadata],
    position: SourcePosition,
) -> Option<&AssetMetadata> {
    assets
        .iter()
        .find(|asset| contains_position(asset.span, position))
}

#[cfg(test)]
pub(crate) fn complete_asset_paths(
    roots: &[PathBuf],
    kind: AssetLoaderKind,
    prefix: &str,
) -> Vec<AssetPathCandidate> {
    complete_asset_paths_excluding(roots, &[], kind, prefix)
}

pub(crate) fn complete_asset_paths_excluding(
    roots: &[PathBuf],
    excluded_roots: &[PathBuf],
    kind: AssetLoaderKind,
    prefix: &str,
) -> Vec<AssetPathCandidate> {
    let mut candidates = BTreeMap::new();
    let roots = normalize_asset_roots(roots);
    for root in &roots {
        collect_asset_path_candidates(
            root,
            root,
            &roots,
            excluded_roots,
            kind,
            prefix,
            &mut candidates,
        );
    }

    candidates.into_values().collect()
}

pub(crate) fn validate_asset(
    kind: AssetLoaderKind,
    relative_path: &str,
    span: SourceSpan,
    asset_roots: &[PathBuf],
) -> AssetMetadata {
    validate_asset_with_index(kind, relative_path, span, asset_roots, None)
}

pub(crate) fn validate_asset_with_index(
    kind: AssetLoaderKind,
    relative_path: &str,
    span: SourceSpan,
    asset_roots: &[PathBuf],
    asset_index: Option<&AssetIndex>,
) -> AssetMetadata {
    let extension = asset_extension(relative_path);
    if !kind.has_asset_path() {
        return AssetMetadata {
            kind,
            relative_path: relative_path.to_owned(),
            canonical_path: None,
            extension,
            span,
            inferred_love_type: kind.return_type_name(),
            status: AssetValidationStatus::Unchecked,
            dimensions: None,
            duration_seconds: None,
        };
    }

    if relative_path.trim().is_empty() {
        return AssetMetadata {
            kind,
            relative_path: relative_path.to_owned(),
            canonical_path: None,
            extension,
            span,
            inferred_love_type: kind.return_type_name(),
            status: AssetValidationStatus::Missing,
            dimensions: None,
            duration_seconds: None,
        };
    }

    if let Some(asset_index) = asset_index {
        return validate_asset_from_index(kind, relative_path, span, asset_roots, asset_index);
    }

    let wrong_kind = extension
        .as_deref()
        .is_some_and(|extension| source_type_label_for_extension(extension).is_some())
        && extension
            .as_deref()
            .is_some_and(|extension| !kind.supported_extensions().contains(&extension));
    let unsupported = extension
        .as_deref()
        .is_none_or(|extension| !kind.supported_extensions().contains(&extension));
    let resolved_path = if unsupported {
        None
    } else {
        resolve_asset_path(relative_path, asset_roots)
    };
    let path_is_absolute = Path::new(relative_path).is_absolute();
    let status = if wrong_kind {
        AssetValidationStatus::WrongKind
    } else if unsupported {
        AssetValidationStatus::UnsupportedExtension
    } else if resolved_path.is_some() {
        AssetValidationStatus::Valid
    } else if asset_roots.is_empty() && !path_is_absolute {
        AssetValidationStatus::Unchecked
    } else {
        AssetValidationStatus::Missing
    };
    let dimensions = resolved_path
        .as_deref()
        .filter(|_| matches!(kind, AssetLoaderKind::Image | AssetLoaderKind::ImageData))
        .and_then(read_png_dimensions);

    AssetMetadata {
        kind,
        relative_path: relative_path.to_owned(),
        canonical_path: resolved_path.and_then(|path| {
            asset_roots
                .iter()
                .find_map(|root| path.strip_prefix(root).ok().map(normalize_relative_path))
        }),
        extension,
        span,
        inferred_love_type: kind.return_type_name(),
        status,
        dimensions,
        duration_seconds: None,
    }
}

pub(crate) fn resolved_asset_path(
    metadata: &AssetMetadata,
    asset_roots: &[PathBuf],
    asset_index: Option<&AssetIndex>,
) -> Option<PathBuf> {
    if metadata.status != AssetValidationStatus::Valid
        && metadata.status != AssetValidationStatus::PathCaseMismatch
    {
        return None;
    }

    asset_index
        .and_then(|index| index.entry_for_path(&metadata.relative_path))
        .map(|entry| entry.absolute_path.clone())
        .or_else(|| resolve_asset_path(&metadata.relative_path, asset_roots))
}

pub(crate) fn renamed_asset_reference_path(
    metadata: &AssetMetadata,
    old_path: &Path,
    new_path: &Path,
    asset_roots: &[PathBuf],
    asset_index: Option<&AssetIndex>,
) -> Option<String> {
    let old_path = normalize_path_components(old_path);
    let new_path = normalize_path_components(new_path);

    if resolved_asset_path(metadata, asset_roots, asset_index)? != old_path {
        return None;
    }

    let canonical_path = metadata
        .canonical_path
        .as_deref()
        .unwrap_or(&metadata.relative_path);

    asset_roots.iter().find_map(|root| {
        let old_relative = old_path
            .strip_prefix(root)
            .ok()
            .map(normalize_relative_path)?;

        if old_relative != canonical_path {
            return None;
        }

        new_path
            .strip_prefix(root)
            .ok()
            .map(normalize_relative_path)
    })
}

struct AssetVisitor<'a> {
    scope: &'a crate::scope::ScopeMap,
    assets: Vec<AssetMetadata>,
    roots: Vec<PathBuf>,
    index: Option<&'a AssetIndex>,
}

impl Visitor for AssetVisitor<'_> {
    fn visit_function_call(&mut self, function_call: &FunctionCall) {
        if !loader_binding_is_builtin(self.scope, function_call) {
            return;
        }
        if let Some(call) = asset_loader_call(function_call) {
            let metadata = if let Some(index) = self.index {
                validate_asset_with_index(
                    call.kind,
                    &call.path,
                    call.path_span,
                    &self.roots,
                    Some(index),
                )
            } else {
                validate_asset(call.kind, &call.path, call.path_span, &self.roots)
            };

            self.assets.push(metadata);
        }
    }
}

/// Loader recognition requires the callee's lexical root to remain builtin.
pub(crate) fn loader_binding_is_builtin(
    scope: &crate::scope::ScopeMap,
    call: &FunctionCall,
) -> bool {
    let Prefix::Name(name) = call.prefix() else {
        return false;
    };
    let Some(position) = node_span(name).map(|span| span.start) else {
        return false;
    };
    scope.references().iter().any(|reference| {
        reference.span.start == position
            && matches!(
                &reference.resolution,
                crate::scope::ScopeResolution::Unresolved
                    | crate::scope::ScopeResolution::Global(crate::scope::ScopeGlobal {
                        kind: crate::scope::ScopeGlobalKind::LuaBuiltin
                            | crate::scope::ScopeGlobalKind::LoveBuiltin,
                        ..
                    })
            )
    })
}

pub(crate) fn builtin_loader_at_position(
    parsed: &ParsedSource,
    scope: &crate::scope::ScopeMap,
    position: SourcePosition,
    root: &str,
) -> bool {
    struct Loader<'a> {
        scope: &'a crate::scope::ScopeMap,
        position: SourcePosition,
        best: Option<(SourceSpan, bool)>,
    }
    impl Visitor for Loader<'_> {
        fn visit_function_call(&mut self, call: &FunctionCall) {
            let Some(span) = node_span(call) else {
                return;
            };
            let key = |p: SourcePosition| (p.line, p.column);
            if key(span.start) <= key(self.position)
                && key(self.position) <= key(span.end)
                && self.best.is_none_or(|(best, _)| {
                    key(best.start) <= key(span.start) && key(span.end) <= key(best.end)
                })
                && field_chain_before_first_call(call)
                    .is_some_and(|(parts, _)| asset_loader_kind_for_callee_parts(&parts).is_some())
            {
                self.best = Some((span, loader_binding_is_builtin(self.scope, call)));
            }
        }
    }
    let position = parsed
        .raw
        .parser_position_for_source(position)
        .unwrap_or(position);
    let mut loader = Loader {
        scope,
        position,
        best: None,
    };
    loader.visit_ast(&parsed.ast);
    loader
        .best
        .map(|(_, builtin)| builtin)
        .unwrap_or_else(|| !scope.has_non_builtin_binding_at(root, position))
}

#[derive(Debug)]
pub(crate) struct AssetLoaderCall {
    pub(crate) kind: AssetLoaderKind,
    pub(crate) path: String,
    pub(crate) path_span: SourceSpan,
}

pub(crate) fn asset_loader_call(function_call: &FunctionCall) -> Option<AssetLoaderCall> {
    if inline_shaders::inline_shader_token(function_call).is_some() {
        return None;
    }
    let (callee_parts, call) = field_chain_before_first_call(function_call)?;
    let spec = asset_loader_spec_for_callee_parts(&callee_parts)?;
    let (path, path_span) = call_string_argument(call, 0)?;
    let kind = kind_for_call_arguments(spec.kind, call);

    if matches!(spec.path_mode, AssetPathMode::PathLikeOnly) && !looks_like_asset_path(&path) {
        return None;
    }

    Some(AssetLoaderCall {
        kind,
        path,
        path_span,
    })
}

fn field_chain_before_first_call(function_call: &FunctionCall) -> Option<(Vec<String>, &Call)> {
    let Prefix::Name(name) = function_call.prefix() else {
        return None;
    };

    let mut parts = vec![token_text(name)];

    for suffix in function_call.suffixes() {
        match suffix {
            Suffix::Index(Index::Dot { name, .. }) => parts.push(token_text(name)),
            Suffix::Call(call @ Call::AnonymousCall(_)) => return Some((parts, call)),
            _ => return None,
        }
    }

    None
}

#[derive(Clone, Copy)]
struct AssetLoaderSpec {
    kind: AssetLoaderKind,
    path_mode: AssetPathMode,
}

#[derive(Clone, Copy)]
enum AssetPathMode {
    Always,
    PathLikeOnly,
}

fn asset_loader_spec_for_callee_parts(parts: &[String]) -> Option<AssetLoaderSpec> {
    if parts.len() == 1 {
        let kind = loader_kind(&parts[0])?;

        return kind.has_asset_path().then_some(AssetLoaderSpec {
            kind,
            path_mode: AssetPathMode::Always,
        });
    }

    let kind = if parts_match(parts, &["love", "graphics", "newImage"]) {
        AssetLoaderKind::Image
    } else if parts_match(parts, &["love", "graphics", "newImageFont"]) {
        AssetLoaderKind::ImageFont
    } else if parts_match(parts, &["love", "graphics", "newFont"]) {
        AssetLoaderKind::Font
    } else if parts_match(parts, &["love", "graphics", "newShader"]) {
        return Some(AssetLoaderSpec {
            kind: AssetLoaderKind::Shader,
            path_mode: AssetPathMode::PathLikeOnly,
        });
    } else if parts_match(parts, &["love", "image", "newImageData"]) {
        AssetLoaderKind::ImageData
    } else if parts_match(parts, &["love", "audio", "newSource"]) {
        AssetLoaderKind::Sound
    } else if parts_match(parts, &["love", "sound", "newSoundData"]) {
        AssetLoaderKind::SoundData
    } else if parts_match(parts, &["love", "graphics", "newVideo"]) {
        AssetLoaderKind::Video
    } else if parts_match(parts, &["love", "video", "newVideoStream"]) {
        AssetLoaderKind::VideoStream
    } else {
        return None;
    };

    Some(AssetLoaderSpec {
        kind,
        path_mode: AssetPathMode::Always,
    })
}

fn kind_for_call_arguments(kind: AssetLoaderKind, call: &Call) -> AssetLoaderKind {
    if kind == AssetLoaderKind::Sound
        && call_string_argument(call, 1).is_some_and(|(mode, _)| mode == "stream")
    {
        AssetLoaderKind::Music
    } else {
        kind
    }
}

fn call_string_argument(call: &Call, index: usize) -> Option<(String, SourceSpan)> {
    match crate::ast_utils::anonymous_call_arguments(call) {
        Some(FunctionArgs::String(path)) if index == 0 => {
            Some((string_literal_value(path)?, node_span(path)?))
        }
        Some(FunctionArgs::Parentheses { arguments, .. }) => {
            let Expression::String(path) = arguments.iter().nth(index)? else {
                return None;
            };

            Some((string_literal_value(path)?, node_span(path)?))
        }
        _ => None,
    }
}

fn looks_like_asset_path(path: &str) -> bool {
    path.contains('/')
        || path.contains('\\')
        || (asset_extension(path).is_some() && !path.chars().any(char::is_whitespace))
}

fn parts_match(parts: &[String], expected: &[&str]) -> bool {
    parts.len() == expected.len()
        && parts
            .iter()
            .zip(expected.iter())
            .all(|(actual, expected)| actual.as_str() == *expected)
}

fn collect_asset_path_candidates(
    root: &Path,
    dir: &Path,
    roots: &[PathBuf],
    excluded_roots: &[PathBuf],
    kind: AssetLoaderKind,
    prefix: &str,
    candidates: &mut BTreeMap<String, AssetPathCandidate>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            if !excluded_roots
                .iter()
                .any(|excluded| path.starts_with(excluded))
                && !roots
                    .iter()
                    .any(|nested| nested.as_path() != root && path == *nested)
            {
                collect_asset_path_candidates(
                    root,
                    &path,
                    roots,
                    excluded_roots,
                    kind,
                    prefix,
                    candidates,
                );
            }
            continue;
        }

        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();

        if !kind.supported_extensions().contains(&extension.as_str()) {
            continue;
        }

        let Some(relative) = path.strip_prefix(root).ok().map(normalize_relative_path) else {
            continue;
        };

        if asset_path_is_visible(&path, &relative, roots, excluded_roots)
            && asset_path_matches(&relative, prefix)
        {
            candidates
                .entry(relative.clone())
                .or_insert(AssetPathCandidate {
                    path: relative,
                    kind,
                    extension: Some(extension),
                });
        }
    }
}

fn asset_path_matches(path: &str, prefix: &str) -> bool {
    path.starts_with(prefix)
        || path
            .match_indices(prefix)
            .any(|(index, _)| index > 0 && path.as_bytes()[index - 1] == b'/')
}

fn asset_path_is_visible(
    path: &Path,
    relative: &str,
    roots: &[PathBuf],
    excluded_roots: &[PathBuf],
) -> bool {
    if excluded_roots
        .iter()
        .any(|excluded| path.starts_with(excluded))
    {
        return false;
    }
    roots
        .iter()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.components().count())
        .and_then(|root| path.strip_prefix(root).ok())
        .is_some_and(|canonical| normalize_relative_path(canonical) == relative)
}

fn capture_shader_input(
    root: &Path,
    path: &Path,
    inputs: &mut BTreeMap<PathBuf, Arc<str>>,
    remaining: &mut usize,
) -> Result<String, String> {
    use std::io::Read;
    let path = normalize_path_components(path);
    if let Some(source) = inputs.get(&path) {
        return Ok(source.to_string());
    }
    crate::path_security::reject_symlink_path(root, &path)?;
    if inputs.len() >= 4096 || *remaining == 0 {
        return Err("shader input snapshot exceeds its bound".to_owned());
    }
    let mut source = String::new();
    fs::File::open(crate::input_limits::observe_read(&path))
        .map_err(|error| error.to_string())?
        .take(shader_uniforms::MAX_SHADER_BYTES as u64 + 1)
        .read_to_string(&mut source)
        .map_err(|error| error.to_string())?;
    if source.len() > shader_uniforms::MAX_SHADER_BYTES || source.len() > *remaining {
        return Err("shader input exceeds its byte bound".to_owned());
    }
    *remaining -= source.len();
    inputs.insert(path, Arc::from(source.as_str()));
    Ok(source)
}

fn collect_asset_index_entries(root: &Path, dir: &Path, index: &mut AssetIndex) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        #[cfg(windows)]
        if crate::path_security::reject_symlink_path(root, &path).is_err() {
            continue;
        }
        if kind.is_dir() {
            collect_asset_index_entries(root, &path, index);
            continue;
        }

        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();

        if !supported_asset_extension(&extension) {
            continue;
        }

        let Some(relative_path) = path.strip_prefix(root).ok().map(normalize_relative_path) else {
            continue;
        };

        if index.by_relative.contains_key(&relative_path) {
            continue;
        }

        let absolute_path = normalize_path_components(&path);
        let dimensions = if extension == "png" {
            read_png_dimensions(&path)
        } else {
            None
        };

        index
            .by_absolute
            .insert(absolute_path.clone(), relative_path.clone());
        index.by_relative.insert(
            relative_path.clone(),
            AssetIndexEntry {
                relative_path: relative_path.clone(),
                absolute_path,
                extension: Some(extension),
                dimensions,
                shader: None,
                shader_dependencies: BTreeSet::new(),
            },
        );
        let folded = fold_asset_path(&relative_path);

        index
            .by_folded_relative
            .entry(folded)
            .and_modify(|existing| {
                if existing.as_deref() != Some(relative_path.as_str()) {
                    *existing = None;
                }
            })
            .or_insert_with(|| Some(relative_path));
    }
}

fn validate_asset_from_index(
    kind: AssetLoaderKind,
    relative_path: &str,
    span: SourceSpan,
    asset_roots: &[PathBuf],
    asset_index: &AssetIndex,
) -> AssetMetadata {
    let extension = asset_extension(relative_path);
    let wrong_kind = extension
        .as_deref()
        .is_some_and(|extension| source_type_label_for_extension(extension).is_some())
        && extension
            .as_deref()
            .is_some_and(|extension| !kind.supported_extensions().contains(&extension));
    let unsupported = extension
        .as_deref()
        .is_none_or(|extension| !kind.supported_extensions().contains(&extension));
    let indexed = (!unsupported)
        .then(|| asset_index.entry_for_path_with_case(relative_path))
        .flatten();
    let path_is_absolute = Path::new(relative_path).is_absolute();
    let roots_are_empty = asset_roots.is_empty() && asset_index.roots().is_empty();
    let status = if wrong_kind {
        AssetValidationStatus::WrongKind
    } else if unsupported {
        AssetValidationStatus::UnsupportedExtension
    } else if indexed.is_some_and(|(_, case_mismatch)| case_mismatch) {
        AssetValidationStatus::PathCaseMismatch
    } else if indexed.is_some() {
        AssetValidationStatus::Valid
    } else if roots_are_empty && !path_is_absolute {
        AssetValidationStatus::Unchecked
    } else {
        AssetValidationStatus::Missing
    };
    let dimensions = indexed
        .map(|(entry, _)| entry)
        .filter(|_| matches!(kind, AssetLoaderKind::Image | AssetLoaderKind::ImageData))
        .and_then(|entry| entry.dimensions);
    let canonical_path = indexed.map(|(entry, _)| entry.relative_path.clone());

    AssetMetadata {
        kind,
        relative_path: relative_path.to_owned(),
        canonical_path,
        extension,
        span,
        inferred_love_type: kind.return_type_name(),
        status,
        dimensions,
        duration_seconds: None,
    }
}

fn resolve_asset_path(relative_path: &str, asset_roots: &[PathBuf]) -> Option<PathBuf> {
    let path = Path::new(relative_path);

    if path.is_absolute() {
        return path.exists().then(|| path.to_path_buf());
    }

    asset_roots
        .iter()
        .map(|root| root.join(path))
        .find(|candidate| candidate.exists())
}

fn read_png_dimensions(path: &Path) -> Option<(u32, u32)> {
    let bytes = fs::read(crate::input_limits::observe_read(path)).ok()?;

    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }

    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);

    Some((width, height))
}

fn normalize_asset_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    roots
        .iter()
        .map(|root| root.components().collect::<PathBuf>())
        .collect()
}

fn normalize_asset_roots_without_fs(roots: &[PathBuf]) -> Vec<PathBuf> {
    roots
        .iter()
        .filter(|root| !root.as_os_str().is_empty())
        .map(|root| root.components().collect::<PathBuf>())
        .collect()
}

fn normalize_relative_path(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn normalize_path_components(path: &Path) -> PathBuf {
    path.components().collect()
}

fn asset_extension(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
}

fn supported_asset_extension(extension: &str) -> bool {
    source_type_label_for_extension(extension).is_some()
}

fn source_type_label_for_extension(extension: &str) -> Option<&'static str> {
    if AssetLoaderKind::Image
        .supported_extensions()
        .contains(&extension)
    {
        Some("image")
    } else if AssetLoaderKind::Sound
        .supported_extensions()
        .contains(&extension)
        && AssetLoaderKind::Video
            .supported_extensions()
            .contains(&extension)
    {
        Some("audio or video")
    } else if AssetLoaderKind::Sound
        .supported_extensions()
        .contains(&extension)
    {
        Some("audio")
    } else if AssetLoaderKind::Font
        .supported_extensions()
        .contains(&extension)
    {
        Some("font")
    } else if AssetLoaderKind::Shader
        .supported_extensions()
        .contains(&extension)
    {
        Some("shader")
    } else if AssetLoaderKind::Video
        .supported_extensions()
        .contains(&extension)
    {
        Some("video")
    } else {
        None
    }
}

pub(crate) fn asset_category_for_extension(extension: &str) -> Option<AssetCategory> {
    match source_type_label_for_extension(extension)? {
        "image" => Some(AssetCategory::Image),
        "audio" => Some(AssetCategory::Audio),
        "audio or video" => Some(AssetCategory::AudioVideo),
        "font" => Some(AssetCategory::Font),
        "shader" => Some(AssetCategory::Shader),
        "video" => Some(AssetCategory::Video),
        _ => None,
    }
}

fn fold_asset_path(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ShaderUniformReference {
    Exact(String),
    /// A name built around one runtime value, as in `"light" .. index`,
    /// `"light" .. tostring(index) .. "Color"`, or
    /// `string.format("light%d", index)`. `variable` names the value when it
    /// is a plain local, so a constant loop range can expand it.
    Pattern {
        prefix: String,
        suffix: String,
        variable: Option<String>,
    },
}

impl ShaderUniformReference {
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Exact(name) => format!("`{name}`"),
            Self::Pattern { prefix, suffix, .. } => format!("`{prefix}…{suffix}`"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShaderSendCall {
    pub(crate) receiver: String,
    pub(crate) uniform: ShaderUniformReference,
    pub(crate) span: SourceSpan,
}

/// Recognizes `receiver:send("name", ...)` and `receiver:sendColor(...)`.
pub(crate) fn shader_send_call(function_call: &FunctionCall) -> Option<ShaderSendCall> {
    let Prefix::Name(receiver) = function_call.prefix() else {
        return None;
    };
    let mut suffixes = function_call.suffixes();
    let Some(Suffix::Call(Call::MethodCall(method))) = suffixes.next() else {
        return None;
    };
    if suffixes.next().is_some()
        || !matches!(token_text(method.name()).as_str(), "send" | "sendColor")
    {
        return None;
    }
    let first = match method.args() {
        FunctionArgs::Parentheses { arguments, .. } => arguments.iter().next()?,
        _ => return None,
    };
    let uniform = match first {
        Expression::String(token) => ShaderUniformReference::Exact(string_literal_value(token)?),
        Expression::BinaryOperator {
            binop: full_moon::ast::BinOp::TwoDots(_),
            ..
        } => concatenated_uniform_name(first)?,
        Expression::FunctionCall(call) => formatted_uniform_name(call)?,
        _ => return None,
    };

    Some(ShaderSendCall {
        receiver: token_text(receiver),
        uniform,
        span: node_span(first)?,
    })
}

/// `"prefix" .. value .. "suffix"` with exactly one runtime operand.
fn concatenated_uniform_name(expression: &Expression) -> Option<ShaderUniformReference> {
    let mut operands = Vec::new();
    flatten_concatenation(expression, &mut operands);

    let mut prefix = String::new();
    let mut suffix = String::new();
    let mut variable = None;
    let mut seen_value = false;
    for operand in operands {
        if let Expression::String(token) = operand {
            let text = string_literal_value(token)?;
            if seen_value {
                suffix.push_str(&text);
            } else {
                prefix.push_str(&text);
            }
            continue;
        }
        if seen_value {
            return None;
        }
        seen_value = true;
        variable = uniform_name_variable(operand);
    }

    (seen_value && !(prefix.is_empty() && suffix.is_empty())).then_some(
        ShaderUniformReference::Pattern {
            prefix,
            suffix,
            variable,
        },
    )
}

fn flatten_concatenation<'a>(expression: &'a Expression, operands: &mut Vec<&'a Expression>) {
    match expression {
        Expression::BinaryOperator {
            lhs,
            binop: full_moon::ast::BinOp::TwoDots(_),
            rhs,
        } => {
            flatten_concatenation(lhs, operands);
            flatten_concatenation(rhs, operands);
        }
        Expression::Parentheses { expression, .. } => flatten_concatenation(expression, operands),
        _ => operands.push(expression),
    }
}

/// `string.format("prefix%dsuffix", value)` with a single conversion.
fn formatted_uniform_name(call: &FunctionCall) -> Option<ShaderUniformReference> {
    let (parts, Call::AnonymousCall(boxed_arguments)) = field_chain_before_first_call(call)? else {
        return None;
    };
    let FunctionArgs::Parentheses { arguments, .. } = boxed_arguments.as_ref() else {
        return None;
    };
    if parts != ["string", "format"] {
        return None;
    }
    let mut arguments = arguments.iter();
    let Some(Expression::String(format)) = arguments.next() else {
        return None;
    };
    let value = arguments.next()?;
    if arguments.next().is_some() {
        return None;
    }

    let format = string_literal_value(format)?;
    let mut pieces = format.split("%d").collect::<Vec<_>>();
    if pieces.len() != 2 {
        pieces = format.split("%i").collect();
    }
    if pieces.len() != 2 || pieces.iter().any(|piece| piece.contains('%')) {
        return None;
    }

    Some(ShaderUniformReference::Pattern {
        prefix: pieces[0].to_owned(),
        suffix: pieces[1].to_owned(),
        variable: uniform_name_variable(value),
    })
}

/// The local behind `index` or `tostring(index)`.
fn uniform_name_variable(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Var(full_moon::ast::Var::Name(name)) => Some(token_text(name)),
        Expression::FunctionCall(call) => {
            let (parts, Call::AnonymousCall(boxed_arguments)) =
                field_chain_before_first_call(call)?
            else {
                return None;
            };
            let FunctionArgs::Parentheses { arguments, .. } = boxed_arguments.as_ref() else {
                return None;
            };
            if parts != ["tostring"] || arguments.len() != 1 {
                return None;
            }
            uniform_name_variable(arguments.iter().next()?)
        }
        _ => None,
    }
}

pub(crate) fn string_literal_value(token: &TokenReference) -> Option<String> {
    String::from_utf8(crate::ast_utils::string_literal_runtime_bytes(token)?).ok()
}

fn token_text(token: &TokenReference) -> String {
    token.token().to_string().trim().to_owned()
}

fn node_span(node: &impl Node) -> Option<SourceSpan> {
    node.range()
        .map(|(start, end)| SourceSpan::from_range(start, end))
}

pub(crate) fn contains_position(span: SourceSpan, position: SourcePosition) -> bool {
    let start = (span.start.line, span.start.column);
    let end = (span.end.line, span.end.column);
    let position = (position.line, position.column);

    start <= position && position < end
}

#[cfg(test)]
mod tests;
