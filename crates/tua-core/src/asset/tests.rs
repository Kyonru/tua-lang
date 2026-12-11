use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::parse_tua_source;

struct TempProject {
    path: PathBuf,
}

impl TempProject {
    fn new(name: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let path = env::temp_dir().join(format!(
            "tua-asset-metadata-{name}-{}-{unique}",
            process::id()
        ));

        fs::create_dir_all(&path).expect("failed to create temp project");

        Self { path }
    }

    fn write(&self, path: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path.join(path);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("failed to create parent directory");
        }

        fs::write(&path, contents).expect("failed to write fixture file");
        path
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn collects_love_asset_metadata_with_validation_status() {
    let temp = TempProject::new("metadata");
    let source = r#"
local player = image "assets/player.png"
local missing = sound "assets/missing.wav"
local wrong = image "assets/readme.txt"
local wrongKind = image "assets/jump.wav"
local theme = music "assets/theme.ogg"
local mainFont = font("assets/ui.ttf", 18)
local wave = shader "assets/wave.glsl"
local data = imageData "assets/player.png"
local raw = love.graphics.newImage("assets/player.png")
local streamed = love.audio.newSource("assets/theme.ogg", "stream")
local fontImage = love.graphics.newImageFont("assets/font.png", "abc")
local soundData = love.sound.newSoundData("assets/jump.wav")
local video = love.graphics.newVideo("assets/intro.ogv")
"#;
    let path = temp.write("src/main.tua", source);

    temp.write("assets/player.png", png_header(32, 16));
    temp.write("assets/font.png", png_header(8, 8));
    temp.write("assets/jump.wav", b"placeholder");
    temp.write("assets/readme.txt", b"not an image");
    temp.write("assets/theme.ogg", b"placeholder");
    temp.write("assets/intro.ogv", b"placeholder");
    temp.write("assets/ui.ttf", b"placeholder");
    temp.write("assets/wave.glsl", b"placeholder");

    let parsed = parse_tua_source(&path, source).expect("source should parse");
    let assets = collect_asset_metadata(&parsed, std::slice::from_ref(&temp.path));

    assert_eq!(assets.len(), 13);
    assert_eq!(assets[0].kind, AssetLoaderKind::Image);
    assert_eq!(assets[0].relative_path, "assets/player.png");
    assert_eq!(assets[0].extension.as_deref(), Some("png"));
    assert_eq!(assets[0].inferred_love_type, "Image");
    assert_eq!(assets[0].status, AssetValidationStatus::Valid);
    assert_eq!(assets[0].dimensions, Some((32, 16)));
    assert_eq!(assets[1].status, AssetValidationStatus::Missing);
    assert_eq!(
        assets[2].status,
        AssetValidationStatus::UnsupportedExtension
    );
    assert_eq!(assets[3].status, AssetValidationStatus::WrongKind);
    assert_eq!(assets[4].kind, AssetLoaderKind::Music);
    assert_eq!(assets[4].inferred_love_type, "Source");
    assert_eq!(assets[4].status, AssetValidationStatus::Valid);
    assert_eq!(assets[5].kind, AssetLoaderKind::Font);
    assert_eq!(assets[5].inferred_love_type, "Font");
    assert_eq!(assets[5].status, AssetValidationStatus::Valid);
    assert_eq!(assets[6].kind, AssetLoaderKind::Shader);
    assert_eq!(assets[6].inferred_love_type, "Shader");
    assert_eq!(assets[6].status, AssetValidationStatus::Valid);
    assert_eq!(assets[7].kind, AssetLoaderKind::ImageData);
    assert_eq!(assets[7].inferred_love_type, "ImageData");
    assert_eq!(assets[7].dimensions, Some((32, 16)));
    assert_eq!(assets[8].kind, AssetLoaderKind::Image);
    assert_eq!(assets[8].dimensions, Some((32, 16)));
    assert_eq!(assets[9].kind, AssetLoaderKind::Music);
    assert_eq!(assets[10].kind, AssetLoaderKind::ImageFont);
    assert_eq!(assets[10].inferred_love_type, "Font");
    assert_eq!(assets[11].kind, AssetLoaderKind::SoundData);
    assert_eq!(assets[11].inferred_love_type, "SoundData");
    assert_eq!(assets[12].kind, AssetLoaderKind::Video);
    assert_eq!(assets[12].inferred_love_type, "Video");
}

#[test]
fn completes_asset_paths_by_kind_and_prefix() {
    let temp = TempProject::new("completion");

    temp.write("assets/player.png", b"placeholder");
    temp.write("assets/jump.wav", b"placeholder");
    temp.write("assets/theme.ogg", b"placeholder");
    temp.write("assets/ui.ttf", b"placeholder");
    temp.write("assets/wave.glsl", b"placeholder");
    temp.write("assets/intro.ogv", b"placeholder");
    temp.write("assets/readme.txt", b"placeholder");

    let image_paths = complete_asset_paths(
        std::slice::from_ref(&temp.path),
        AssetLoaderKind::Image,
        "assets/p",
    )
    .into_iter()
    .map(|candidate| candidate.path)
    .collect::<Vec<_>>();
    let sound_paths = complete_asset_paths(
        std::slice::from_ref(&temp.path),
        AssetLoaderKind::Sound,
        "assets/j",
    )
    .into_iter()
    .map(|candidate| candidate.path)
    .collect::<Vec<_>>();
    let music_paths = complete_asset_paths(
        std::slice::from_ref(&temp.path),
        AssetLoaderKind::Music,
        "assets/t",
    )
    .into_iter()
    .map(|candidate| candidate.path)
    .collect::<Vec<_>>();
    let font_paths = complete_asset_paths(
        std::slice::from_ref(&temp.path),
        AssetLoaderKind::Font,
        "assets/u",
    )
    .into_iter()
    .map(|candidate| candidate.path)
    .collect::<Vec<_>>();
    let shader_paths = complete_asset_paths(
        std::slice::from_ref(&temp.path),
        AssetLoaderKind::Shader,
        "assets/w",
    )
    .into_iter()
    .map(|candidate| candidate.path)
    .collect::<Vec<_>>();
    let video_paths = complete_asset_paths(
        std::slice::from_ref(&temp.path),
        AssetLoaderKind::Video,
        "assets/i",
    )
    .into_iter()
    .map(|candidate| candidate.path)
    .collect::<Vec<_>>();

    assert_eq!(image_paths, vec!["assets/player.png".to_owned()]);
    assert_eq!(sound_paths, vec!["assets/jump.wav".to_owned()]);
    assert_eq!(music_paths, vec!["assets/theme.ogg".to_owned()]);
    assert_eq!(font_paths, vec!["assets/ui.ttf".to_owned()]);
    assert_eq!(shader_paths, vec!["assets/wave.glsl".to_owned()]);
    assert_eq!(video_paths, vec!["assets/intro.ogv".to_owned()]);
}

#[test]
fn finds_asset_metadata_at_source_position() {
    let temp = TempProject::new("position");
    let source = r#"local player = image "assets/player.png"
"#;
    let path = temp.write("src/main.tua", source);

    temp.write("assets/player.png", b"placeholder");

    let parsed = parse_tua_source(&path, source).expect("source should parse");
    let assets = collect_asset_metadata(&parsed, std::slice::from_ref(&temp.path));
    let asset = asset_at_position(
        &assets,
        SourcePosition {
            line: 1,
            column: 23,
        },
    )
    .expect("asset should be found at path literal");

    assert_eq!(asset.relative_path, "assets/player.png");
}

#[test]
fn indexed_validation_reports_canonical_path_casing() {
    let temp = TempProject::new("path-case");
    let source = r#"local player = image "Assets/Player.PNG"
"#;
    let path = temp.write("src/main.tua", source);

    temp.write("assets/player.png", b"placeholder");

    let parsed = parse_tua_source(&path, source).expect("source should parse");
    let index = AssetIndex::from_roots(std::slice::from_ref(&temp.path));
    let assets =
        collect_asset_metadata_with_index(&parsed, std::slice::from_ref(&temp.path), Some(&index));
    let asset = assets.first().expect("asset metadata should be collected");

    assert_eq!(asset.status, AssetValidationStatus::PathCaseMismatch);
    assert_eq!(asset.canonical_path.as_deref(), Some("assets/player.png"));
    assert_eq!(
        resolved_asset_path(asset, std::slice::from_ref(&temp.path), Some(&index)),
        Some(temp.path.join("assets/player.png"))
    );
}

#[test]
fn collects_sprite_image_asset_metadata() {
    let temp = TempProject::new("sprite-metadata");
    let source = r#"local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = { from = 0, to = 3, fps = 8 },
  },
})
"#;
    let path = temp.write("src/sprites.tua", source);

    temp.write("assets/player.png", png_header(32, 16));

    let parsed = parse_tua_source(&path, source).expect("sprite source should parse");
    let assets = collect_asset_metadata(&parsed, std::slice::from_ref(&temp.path));
    let asset = assets
        .iter()
        .find(|asset| asset.relative_path == "assets/player.png")
        .expect("sprite image should be collected as asset metadata");

    assert_eq!(asset.kind, AssetLoaderKind::Image);
    assert_eq!(asset.status, AssetValidationStatus::Valid);
    assert_eq!(asset.dimensions, Some((32, 16)));
    assert_eq!(
        asset_at_position(
            &assets,
            SourcePosition {
                line: 2,
                column: 11
            },
        )
        .map(|asset| asset.relative_path.as_str()),
        Some("assets/player.png")
    );
}

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes.extend_from_slice(&0u32.to_be_bytes());

    bytes
}

#[test]
fn lists_shader_uniform_declarations() {
    let uniforms = shader_uniforms(
        r#"#pragma language glsl3
// uniform float commented;
/* uniform vec4 blockComment; */
extern number time;
uniform highp vec4 first, second;
uniform Image layers[2];
const float scale = 2.0;
vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen) { return color * scale; }
"#,
    )
    .expect("plain declarations should be listed");

    assert_eq!(
        uniforms.names.into_iter().collect::<Vec<_>>(),
        ["first", "layers", "second", "time"]
    );
    assert_eq!(shader_uniforms("uniform Lights { vec4 color; };"), None);
    assert_eq!(
        shader_uniforms("#define PARAM(name) uniform float name;\nPARAM(time)"),
        None
    );
}

#[test]
fn finds_shader_uniforms_that_no_code_reads() {
    let uniforms = shader_uniforms(
        r#"extern number time;
extern number unused; // unused stays unread even when a comment names it
uniform vec4 tint;
#ifdef VERTEX
uniform float sway;
vec4 position(mat4 transform, vec4 vertex) { return transform * vertex; }
#endif
#ifdef PIXEL
uniform float sway;
vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen) {
  return color * tint * sin(time);
}
#endif
"#,
    )
    .expect("plain declarations should be listed");

    assert_eq!(
        uniforms.unread.into_iter().collect::<Vec<_>>(),
        ["sway", "unused"]
    );
}

/// The shader fixtures and what the uniform parser finds in each. LOVE's own
/// results for the same files are recorded in
/// The shader editor findings were independently reproduced by
/// `love scripts/love-shader-facts`.
#[test]
fn parses_the_shader_fixture_corpus() {
    macro_rules! fixture {
        ($name:literal) => {
            (
                $name,
                include_str!(concat!("fixtures/shaders/", $name, ".glsl")),
            )
        };
    }
    // (file name, source), declared uniforms, unread uniforms.
    type Expected = (
        (&'static str, &'static str),
        &'static [&'static str],
        &'static [&'static str],
    );
    let expected: [Expected; 11] = [
        (
            fixture!("arrays"),
            &["colorMatrix", "lights", "weights"],
            &[],
        ),
        (fixture!("compile_error"), &[], &[]),
        (fixture!("gles_only_error"), &[], &[]),
        (fixture!("glsl3"), &["frame"], &[]),
        (fixture!("love_builtins"), &[], &[]),
        (fixture!("missing_entry_point"), &["time"], &[]),
        (fixture!("multi_canvas"), &[], &[]),
        (fixture!("pixel_basic"), &["time", "tint"], &[]),
        (
            fixture!("unread_uniform"),
            &["strength", "time"],
            &["strength"],
        ),
        (fixture!("vertex_pixel"), &["sway"], &[]),
        (
            fixture!("water"),
            &["horizonY", "ripple1", "ripple2", "ripple3", "time"],
            &[],
        ),
    ];

    for ((name, source), names, unread) in expected {
        let uniforms =
            shader_uniforms(source).unwrap_or_else(|| panic!("{name} should list its uniforms"));
        assert_eq!(
            uniforms
                .names
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            names,
            "{name} names"
        );
        assert_eq!(
            uniforms
                .unread
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            unread,
            "{name} unread"
        );
    }
}

#[test]
fn shader_uniform_model_keeps_types_stage_locations_and_comment_offsets() {
    let source = "#pragma language glsl3\r\n/* λ comment */ extern highp vec4 tint[4];\r\n#ifdef VERTEX\r\nuniform vec4 both;\r\nvec4 position(mat4 m, vec4 p) { return m * p + both; }\r\n#endif\r\n#ifdef PIXEL\r\nuniform vec4 both;\r\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return both + tint[0]; }\r\n#endif\r\n";
    let model = shader_uniforms(source).unwrap();
    assert!(model.has_effect && model.has_position);
    let tint = &model.uniforms["tint"];
    assert_eq!(tint.glsl_type, "vec4");
    assert_eq!(tint.array_len, Some(4));
    assert!(tint.read);
    let span = tint.declarations[0];
    let line = source.lines().nth(span.start.line - 1).unwrap();
    assert_eq!(
        line.chars()
            .skip(span.start.column - 1)
            .take(span.end.column - span.start.column)
            .collect::<String>(),
        "tint"
    );
    assert_eq!(
        model.uniforms["both"]
            .declarations
            .iter()
            .map(|span| span.start.line)
            .collect::<Vec<_>>(),
        [4, 8]
    );
    let source = "extern/*comment\nmore*/number time;\nvoid effect() {}";
    let model = shader_uniforms(source).unwrap();
    assert_eq!(model.uniforms["time"].declarations[0].start.line, 2);
    assert!(model.has_effect);
}

#[test]
fn shader_source_cache_reuses_unchanged_models_and_invalidates_changed_source() {
    let first = ShaderSource::from_source("extern number time;".into(), None).unwrap();
    let same = ShaderSource::from_source("extern number time;".into(), Some(&first)).unwrap();
    assert!(std::sync::Arc::ptr_eq(
        first.uniforms.as_ref().unwrap(),
        same.uniforms.as_ref().unwrap()
    ));
    let changed = ShaderSource::from_source("extern vec4 tint;".into(), Some(&first)).unwrap();
    assert_ne!(first.fingerprint, changed.fingerprint);
    assert!(changed.uniforms.unwrap().names.contains("tint"));
}

#[test]
fn escaped_asset_literals_share_runtime_identity_diagnostics_and_hover() {
    let temp = TempProject::new("escaped-literals");
    temp.write("assets/player's.png", png_header(32, 16));
    // Windows forbids double quotes in filenames; the other escaped paths are portable.
    #[cfg(not(windows))]
    temp.write("assets/player\"s.png", png_header(32, 16));
    for (literal, expected) in [
        (r"'assets/player\'s.png'", "assets/player's.png"),
        (r"'assets/player\039s.png'", "assets/player's.png"),
        (r"'assets/player\x27s.png'", "assets/player's.png"),
        #[cfg(not(windows))]
        (r#""assets/player\"s.png""#, "assets/player\"s.png"),
        ("[=[\nassets/player's.png]=]", "assets/player's.png"),
    ] {
        let source = format!("local picture = love.graphics.newImage({literal})\nreturn picture\n");
        let path = temp.write("src/main.tua", &source);
        let parsed = parse_tua_source(&path, &source).expect("escaped source parses");
        let roots = std::slice::from_ref(&temp.path);
        let metadata = collect_asset_metadata(&parsed, roots);
        assert_eq!(metadata.len(), 1, "{literal}");
        let asset = &metadata[0];
        assert_eq!(asset.relative_path, expected, "{literal}");
        assert_eq!(asset.status, AssetValidationStatus::Valid, "{literal}");
        assert_eq!(asset.dimensions, Some((32, 16)));
        let start = crate::source_text::byte_for_position(&source, asset.span.start).unwrap();
        let end = crate::source_text::byte_for_position(&source, asset.span.end).unwrap();
        assert_eq!(
            &source[start..end],
            literal,
            "source span must retain escapes"
        );
        crate::check_tua_source_with_asset_roots_and_diagnostics_config(
            &path,
            &source,
            roots,
            &crate::DiagnosticsConfig::default(),
        )
        .expect("existing escaped asset must not report TL2004");
        let mut host = crate::AnalysisHost::new();
        host.set_source_roots([temp.path.join("src")]);
        host.set_asset_roots([temp.path.clone()]);
        host.set_file(&path, source.clone());
        host.refresh_asset_index_from_disk();
        let snapshot = host.snapshot();
        let hover = snapshot
            .hover(&path, asset.span.start)
            .expect("asset hover");
        assert!(hover.contents.contains(expected), "{}", hover.contents);
        assert!(hover.contents.contains("status: valid"));
        assert!(hover.contents.contains("dimensions: 32x16"));
        let edits = snapshot.asset_file_rename_edits(
            temp.path.join(expected),
            temp.path.join("assets/hero's.png"),
        );
        assert_eq!(
            edits.len(),
            1,
            "escaped asset must retain rename identity: {literal}"
        );
        assert_eq!(edits[0].span, asset.span);
        let renamed = format!(
            "{}{}{}",
            &source[..start],
            edits[0].new_text,
            &source[end..]
        );
        let renamed = parse_tua_source(&path, renamed).expect("asset rename output should parse");
        let renamed_metadata = collect_asset_metadata(&renamed, roots);
        assert_eq!(renamed_metadata[0].relative_path, "assets/hero's.png");
    }
}

#[test]
fn escaped_sprite_image_paths_use_the_same_runtime_asset_identity() {
    let temp = TempProject::new("escaped-sprite-image");
    temp.write("assets/player's.png", png_header(32, 16));
    let source = r#"local Player = spriteSheet({
  image = 'assets/player\'s.png',
  frame = { width = 16, height = 16 },
  animations = { idle = { from = 0, to = 1, fps = 8 } },
})
return Player
"#;
    let path = temp.write("src/sprites.tua", source);
    let mut host = crate::AnalysisHost::new();
    host.set_source_roots([temp.path.join("src")]);
    host.set_asset_roots([temp.path.clone()]);
    host.set_file(&path, source);
    host.refresh_asset_index_from_disk();
    let snapshot = host.snapshot();
    let diagnostics = snapshot.pipeline_diagnostics(&path);
    assert!(
        !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == crate::DiagnosticSeverity::Error),
        "{diagnostics:#?}"
    );
    let inspections = snapshot.inspect(&path, None);
    let crate::InspectorItem::SpriteSheet(sprite) = &inspections[0] else {
        panic!("sprite inspection");
    };
    let image = sprite.image.as_ref().expect("sprite image metadata");
    assert_eq!(image.path, "assets/player's.png");
    assert_eq!(image.status, AssetValidationStatus::Valid);
    assert_eq!(image.dimensions, Some((32, 16)));
}

#[test]
fn macro_uniform_names_and_types_defer_metadata() {
    for source in [
        "#define NAME alpha\nextern number NAME;\n",
        "# define KIND number\nextern KIND alpha;\n",
        "#define NAME(x) x\nextern number NAME(alpha);\n",
    ] {
        assert_eq!(shader_uniforms(source), None, "{source}");
    }
    assert!(shader_uniforms("#define SCALE 2.0\nextern number alpha;\n").is_some());
}

#[test]
fn shader_owned_multibuffer_overlays_restore_captured_disk_and_deepest_root() {
    let temp = TempProject::new("shader-owned-overlays");
    let main = temp.write(
        "src/shaders/wave.glsl",
        "#include \"shaders/lib/parameters.glsl\"\nextern number diskMain;\nvec4 effect() { return vec4(diskMain + diskInclude); }\n",
    );
    let include = temp.write(
        "src/shaders/lib/parameters.glsl",
        "extern number diskInclude;\n",
    );
    let empty = temp.write("src/shaders/lib/empty.glsl", "");
    let unrelated = temp.write(
        "src/shaders/unrelated.glsl",
        "extern number untouched;\nvec4 effect() { return vec4(untouched); }\n",
    );
    let roots = [temp.path.clone(), temp.path.join("src")];
    let mut index = AssetIndex::from_roots(&roots);
    let names = |index: &AssetIndex, path: &Path| {
        index
            .shader(path)
            .unwrap()
            .uniforms
            .as_ref()
            .unwrap()
            .names
            .clone()
    };
    assert_eq!(
        names(&index, &main),
        BTreeSet::from(["diskInclude".into(), "diskMain".into()])
    );
    let unrelated_fingerprint = index.shader(&unrelated).unwrap().fingerprint;
    let mut overlays = BTreeMap::new();
    overlays.insert(
        main.clone(),
        "#include \"shaders/lib/parameters.glsl\"\n#include \"shaders/lib/empty.glsl\"\nextern number overlayMain;\nvec4 effect() { return vec4(overlayMain); }\n".into(),
    );
    index.update_shader_overlays(&overlays, Some(&main));
    overlays.insert(include.clone(), "extern bool overlayInclude;\n".into());
    index.update_shader_overlays(&overlays, Some(&include));
    assert_eq!(
        names(&index, &main),
        BTreeSet::from(["overlayInclude".into(), "overlayMain".into()])
    );
    // Empty includes have no source-map lines, but their dependency identity
    // still invalidates the establishing shader on an unsaved edit.
    overlays.insert(empty.clone(), "extern vec4 emptyChanged;\n".into());
    index.update_shader_overlays(&overlays, Some(&empty));
    assert!(names(&index, &main).contains("emptyChanged"));

    // Disk changed behind the retained snapshot. Closing one overlay must
    // not read that new disk version or discard the other unsaved buffer.
    fs::write(&include, "extern number refreshedInclude;\n").unwrap();
    overlays.remove(&include);
    index.update_shader_overlays(&overlays, Some(&include));
    assert_eq!(
        names(&index, &main),
        BTreeSet::from([
            "diskInclude".into(),
            "emptyChanged".into(),
            "overlayMain".into()
        ])
    );
    assert_eq!(
        index.shader(&unrelated).unwrap().fingerprint,
        unrelated_fingerprint
    );

    let mut refreshed = AssetIndex::from_roots_with_previous(&roots, Some(&index));
    refreshed.update_shader_overlays(&overlays, None);
    assert_eq!(
        names(&refreshed, &main),
        BTreeSet::from([
            "emptyChanged".into(),
            "overlayMain".into(),
            "refreshedInclude".into()
        ])
    );
    assert!(refreshed
        .shader(&main)
        .unwrap()
        .source_map
        .as_ref()
        .unwrap()
        .iter()
        .any(|location| location.path == include && location.line == 1));
    overlays.clear();
    refreshed.update_shader_overlays(&overlays, Some(&main));
    assert_eq!(
        names(&refreshed, &main),
        BTreeSet::from(["diskMain".into(), "refreshedInclude".into()])
    );
}

#[test]
fn shader_owned_virtual_overlay_admission_and_removal() {
    let temp = TempProject::new("shader-owned-virtual");
    let main = temp.write(
        "shaders/main.glsl",
        "#include \"shaders/new.glsl\"\nvec4 effect() { return vec4(value); }\n",
    );
    let created = temp.path.join("shaders/new.glsl");
    let mut index = AssetIndex::from_roots(std::slice::from_ref(&temp.path));
    assert!(index.shader(&main).unwrap().include_error.is_some());
    let mut overlays = BTreeMap::from([(created.clone(), "extern number value;\n".to_owned())]);
    index.update_shader_overlays(&overlays, Some(&created));
    assert!(index.shader(&created).is_some());
    assert!(index
        .shader(&main)
        .unwrap()
        .uniforms
        .as_ref()
        .unwrap()
        .names
        .contains("value"));
    assert!(!created.exists());
    overlays.clear();
    index.update_shader_overlays(&overlays, Some(&created));
    assert!(index.shader(&created).is_none());
    assert!(index.shader(&main).unwrap().include_error.is_some());
}

#[cfg(unix)]
#[test]
fn shader_index_does_not_follow_symlinked_assets_or_includes() {
    use std::os::unix::fs::symlink;
    let temp = TempProject::new("shader-owned-confinement");
    let foreign = TempProject::new("shader-private-foreign");
    let private = foreign.write("secret.glsl", "extern number privateUniform;\n");
    let main = temp.write(
        "shaders/main.glsl",
        "#include \"shaders/linked.glsl\"\nvec4 effect() { return vec4(1); }\n",
    );
    let linked = temp.path.join("shaders/linked.glsl");
    symlink(&private, &linked).unwrap();
    // A symlinked subtree is not traversed at asset snapshot capture.
    symlink(&foreign.path, temp.path.join("outside")).unwrap();
    let index = AssetIndex::from_roots(std::slice::from_ref(&temp.path));
    assert!(index.shader(&linked).is_none());
    assert!(index
        .shader(&temp.path.join("outside/secret.glsl"))
        .is_none());
    assert!(index.shader(&main).unwrap().include_error.is_some());
    assert!(!index
        .shader_inputs
        .values()
        .any(|source| source.contains("privateUniform")));
}
