use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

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
fn indexed_validation_reports_canonical_path_casing() {
    let temp = TempProject::new("path-case");
    temp.write("assets/player.png", b"placeholder");
    let roots = std::slice::from_ref(&temp.path);
    let index = AssetIndex::from_roots(roots);
    let span = SourceSpan {
        start: SourcePosition {
            line: 1,
            column: 17,
        },
        end: SourcePosition {
            line: 1,
            column: 34,
        },
    };
    let asset = validate_asset_with_index(
        AssetLoaderKind::Image,
        "Assets/Player.PNG",
        span,
        roots,
        Some(&index),
    );

    assert_eq!(asset.status, AssetValidationStatus::PathCaseMismatch);
    assert_eq!(asset.canonical_path.as_deref(), Some("assets/player.png"));
    assert_eq!(
        resolved_asset_path(&asset, roots, Some(&index)),
        Some(temp.path.join("assets/player.png"))
    );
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
