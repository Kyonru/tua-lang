use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn dialogue_watch_keeps_last_valid_data_and_rechecks_duplicate_ids() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("tua-dialogue-watch-{}-{nonce}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local player = Dialogue.new(require(\"intro\"))\nplayer:start()\n",
    )
    .unwrap();
    let source = root.join("src/intro.tdialogue");
    let text = "@dialogue 1\n[start]\n// @id intro.hello\n: Hello (end)\n";
    fs::write(&source, text).unwrap();
    let loaded = tua_core::load_config_from_dir(&root).unwrap();
    let (mut session, initial) = WatchBuildSession::start(&root, loaded).unwrap();
    assert!(
        !has_errors(&initial.diagnostics),
        "{:?}",
        initial.diagnostics
    );
    let output = root.join("build/intro.lua");
    let valid = fs::read_to_string(&output).unwrap();
    fs::write(&source, text.replace("(end)", "")).unwrap();
    let broken = session.rebuild(vec![source.clone()], vec![]);
    assert!(has_errors(&broken.diagnostics));
    assert_eq!(fs::read_to_string(&output).unwrap(), valid);
    fs::write(&source, text.replace("Hello", "Welcome")).unwrap();
    let fixed = session.rebuild(vec![source.clone()], vec![]);
    assert!(!has_errors(&fixed.diagnostics), "{:?}", fixed.diagnostics);
    assert!(fs::read_to_string(&output).unwrap().contains("Welcome"));
    let second = root.join("src/other.tdialogue");
    fs::write(&second, text).unwrap();
    let duplicate = session.rebuild(vec![second.clone()], vec![]);
    assert!(duplicate
        .diagnostics
        .iter()
        .any(|d| d.message.contains("duplicated across project")));
    assert!(!root.join("build/other.lua").exists());
    fs::write(&second, text.replace("intro.hello", "other.hello")).unwrap();
    let unique = session.rebuild(vec![second.clone()], vec![]);
    assert!(!has_errors(&unique.diagnostics), "{:?}", unique.diagnostics);
    assert!(root.join("build/other.lua").exists());
    fs::remove_file(&second).unwrap();
    let removed = session.rebuild(vec![], vec![second.clone()]);
    assert!(!has_errors(&removed.diagnostics));
    assert!(session.host.source_text(&second).is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dialogue_watch_rechecks_shared_character_types_and_deletion() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "tua-dialogue-character-watch-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local document = require('intro')\nassert(document.entry == 'start')\n",
    )
    .unwrap();
    let characters = root.join("src/characters.tua");
    let valid = "return { Guide = { name = 'Guide' } }\n";
    fs::write(&characters, valid).unwrap();
    fs::write(root.join("src/intro.tdialogue"), "@dialogue 1\n@characters Cast \"characters\"\n[start]\n// @id intro\nCast.Guide: Hello (end)\n").unwrap();
    let loaded = tua_core::load_config_from_dir(&root).unwrap();
    let (mut session, initial) = WatchBuildSession::start(&root, loaded).unwrap();
    assert!(
        !has_errors(&initial.diagnostics),
        "{:?}",
        initial.diagnostics
    );
    let output = root.join("build/intro.lua");
    let original = fs::read_to_string(&output).unwrap();
    fs::write(&characters, valid.replace("'Guide'", "42")).unwrap();
    let invalid = session.rebuild(vec![characters.clone()], vec![]);
    assert!(
        invalid
            .diagnostics
            .iter()
            .any(|d| d.code == Some(DiagnosticCode::TYPE_UPSTREAM_LUAU)
                && d.line == 5
                && d.message.contains("accessing `name`")
                && d.message.contains("`number` is not a subtype of `string`")),
        "{:?}",
        invalid.diagnostics
    );
    assert_eq!(fs::read_to_string(&output).unwrap(), original);
    fs::write(&characters, valid).unwrap();
    let repaired = session.rebuild(vec![characters.clone()], vec![]);
    assert!(
        !has_errors(&repaired.diagnostics),
        "{:?}",
        repaired.diagnostics
    );
    fs::remove_file(&characters).unwrap();
    let removed = session.rebuild(vec![], vec![characters.clone()]);
    assert!(
        removed
            .diagnostics
            .iter()
            .any(|d| d.code == Some(DiagnosticCode::LINT_MISSING_REQUIRE)
                && d.line == 2
                && d.message.contains("Cannot resolve module \"characters\"")),
        "{:?}",
        removed.diagnostics
    );
    fs::write(&characters, valid).unwrap();
    let recreated = session.rebuild(vec![characters], vec![]);
    assert!(
        !has_errors(&recreated.diagnostics),
        "{:?}",
        recreated.diagnostics
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dialogue_watch_preserves_catalogs_on_placeholder_errors_and_recovers() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "tua-dialogue-localization-watch-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("tua.toml"), "language = 'luau'\nsource = 'src'\nout = 'build'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'en.lua'\n").unwrap();
    let scene = root.join("src/scene.tdialogue");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Hi %{name} (end)\n";
    fs::write(&scene, source).unwrap();
    fs::write(root.join("src/main.tua"), "local player = Dialogue.new(require('scene'), { locale = 'en', resolve = I18n.dialogue, args = { name = 'A' } })\nplayer:start()\n").unwrap();
    let catalog = root.join("src/en.lua");
    let valid = "return { en = { hello = 'Hi %{name}' } }";
    fs::write(&catalog, valid).unwrap();
    let loaded = tua_core::load_config_from_dir(&root).unwrap();
    let (mut session, initial) = WatchBuildSession::start(&root, loaded).unwrap();
    assert!(
        !has_errors(&initial.diagnostics),
        "{:?}",
        initial.diagnostics
    );
    let original = fs::read(root.join("build/en.lua")).unwrap();
    let original_scene = fs::read(root.join("build/scene.lua")).unwrap();
    fs::write(&catalog, valid.replace("name", "wrong")).unwrap();
    let invalid = session.rebuild(vec![catalog.clone()], vec![]);
    assert!(
        has_errors(&invalid.diagnostics),
        "{:?}",
        invalid.diagnostics
    );
    assert_eq!(fs::read(root.join("build/en.lua")).unwrap(), original);
    fs::write(&catalog, valid).unwrap();
    assert!(!has_errors(
        &session.rebuild(vec![catalog.clone()], vec![]).diagnostics
    ));
    fs::write(&scene, source.replace("name", "other")).unwrap();
    assert!(has_errors(
        &session.rebuild(vec![scene.clone()], vec![]).diagnostics
    ));
    assert_eq!(
        fs::read(root.join("build/scene.lua")).unwrap(),
        original_scene
    );
    fs::write(&catalog, valid.replace("name", "other")).unwrap();
    let repaired = session.rebuild(vec![catalog], vec![]);
    assert!(fs::read_to_string(root.join("build/scene.lua"))
        .unwrap()
        .contains("%{other}"));
    assert!(
        !has_errors(&repaired.diagnostics),
        "{:?}",
        repaired.diagnostics
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn model_watch_reconciles_assets_when_the_last_import_changes() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tua-model-watch-{}-{nonce}", std::process::id()));
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/3d/scene3d-model");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("models")).unwrap();
    fs::copy(example.join("tua.toml"), root.join("tua.toml")).unwrap();
    fs::copy(
        example.join("models/crate.glb"),
        root.join("models/crate.glb"),
    )
    .unwrap();
    let source = root.join("src/main.tua");
    let unused = "print('2D')\n";
    fs::write(&source, unused).unwrap();
    let loaded = tua_core::load_config_from_dir(&root).unwrap();
    let (mut session, first) = WatchBuildSession::start(&root, loaded).unwrap();
    assert!(!has_errors(&first.diagnostics), "{:?}", first.diagnostics);
    let mesh = root.join("build/generated/crate/model.lua");
    let runtime = root.join("build/tuascene3d_model.lua");
    assert!(!mesh.exists() && !runtime.exists());
    for (text, present) in [
        ("return require('generated.crate.model')\n", true),
        (unused, false),
    ] {
        fs::write(&source, text).unwrap();
        let outcome = session.rebuild(vec![source.clone()], vec![]);
        assert!(
            !has_errors(&outcome.diagnostics),
            "{:?}",
            outcome.diagnostics
        );
        assert_eq!(mesh.exists(), present);
        assert_eq!(runtime.exists(), present);
        assert!(!root.join("build/tuascene3d_animation.lua").exists());
    }
    let texture = fs::read_dir(root.join("src/generated/crate"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "png")
        })
        .expect("model pipeline emitted its texture")
        .file_name();
    let packaged_texture = root.join("build/generated/crate").join(texture);
    assert!(!packaged_texture.exists());

    // Directory resources can reach generated textures without importing the
    // underlying model descriptor or pulling in Scene3D runtime code.
    fs::write(&source, "return Assets.new('generated/crate')\n").unwrap();
    let outcome = session.rebuild(vec![source.clone()], vec![]);
    assert!(
        !has_errors(&outcome.diagnostics),
        "{:?}",
        outcome.diagnostics
    );
    assert!(packaged_texture.exists());
    assert!(!mesh.exists() && !runtime.exists());

    fs::write(&source, unused).unwrap();
    let outcome = session.rebuild(vec![source.clone()], vec![]);
    assert!(
        !has_errors(&outcome.diagnostics),
        "{:?}",
        outcome.diagnostics
    );
    assert!(!packaged_texture.exists());
    fs::remove_dir_all(root).unwrap();
}
