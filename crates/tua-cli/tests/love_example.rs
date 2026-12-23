use std::fs;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;

mod support;

use support::{copy_dir_all, example_root, love_executable, tua, wait_for_child_output, TempDir};

#[test]
fn screens_example_packages_and_optionally_runs_with_love() {
    let temp = TempDir::new("screens-example");
    copy_dir_all(&example_root("framework/screens"), temp.path()).unwrap();
    let output = tua()
        .args(["package", "--target", "love", "--name", "screens"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    for file in [
        "baton.lua",
        "tuascreens.lua",
        "tuascope.lua",
        "flow.lua",
        "screens/game.lua",
    ] {
        assert!(temp.path().join("build").join(file).is_file(), "{file}");
    }
    let package = temp.path().join("dist/screens.love");
    assert!(package.is_file());

    if let Some(love) = love_executable() {
        let child = Command::new(love)
            .arg(package)
            .env("TUA_SCREENS_SMOKE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = wait_for_child_output(child, Duration::from_secs(10));
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("Screens native smoke passed"));
    }
}

#[test]
fn timer_example_packages_and_optionally_runs_with_love() {
    let project = support::TempDir::new("timer-example");
    copy_dir_all(&example_root("framework/timers"), project.path()).unwrap();
    let result = support::tua()
        .args(["package", "--target", "love", "--name", "timers"])
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    for file in [
        "tuatimer.lua",
        "tuascreens.lua",
        "tuascope.lua",
        "flow.lua",
        "screens/briefing.lua",
        "screens/playing.lua",
    ] {
        assert!(project.path().join("build").join(file).is_file(), "{file}");
    }
    let package = project.path().join("dist/timers.love");
    assert!(package.is_file());
    if let Some(love) = support::love_executable() {
        let child = Command::new(love)
            .arg(package)
            .env("TUA_TIMER_SMOKE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = support::wait_for_child_output(child, Duration::from_secs(10));
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("Timers native smoke passed"));
    }
}

#[test]
fn fixed_step_example_packages_and_optionally_runs_with_love() {
    let project = TempDir::new("fixed-step-example");
    let example = example_root("framework/fixed-step");
    fs::create_dir_all(project.path().join("src")).unwrap();
    for file in ["tua.toml", "src/main.tua", "src/conf.tua"] {
        fs::copy(example.join(file), project.path().join(file)).unwrap();
    }
    let result = tua()
        .args(["package", "--target", "love", "--name", "fixed-step"])
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let package = project.path().join("dist/fixed-step.love");
    assert!(package.is_file());
    assert!(project.path().join("build/tuafixedstep.lua").is_file());

    if let Some(love) = love_executable() {
        let mut command = Command::new(love);
        command.arg(package);
        #[cfg(target_os = "macos")]
        command.args(["-ApplePersistenceIgnoreState", "YES"]);
        let child = command
            .env("TUA_FIXED_STEP_SMOKE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = wait_for_child_output(child, Duration::from_secs(10));
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("Fixed-step native smoke passed"));
    }
}

#[test]
fn hex_scout_example_packages_and_optionally_runs_with_love() {
    let project = TempDir::new("hex-scout-example");
    let example = example_root("games/hex-scout");
    fs::create_dir_all(project.path().join("src")).unwrap();
    for file in [
        "tua.toml",
        "src/main.tua",
        "src/conf.tua",
        "src/board.tua",
        "src/reveal.tua",
        "src/smoke.tua",
    ] {
        fs::copy(example.join(file), project.path().join(file)).unwrap();
    }
    let result = tua()
        .args(["package", "--target", "love", "--name", "hex-scout"])
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(project.path().join("dist/hex-scout.love").is_file());
    assert!(project.path().join("build/tuahex.lua").is_file());
    assert!(project.path().join("build/tuagridsearch.lua").is_file());
    assert!(project.path().join("build/tuatween.lua").is_file());
    assert!(!project.path().join("build/tuagrid.lua").exists());
    assert!(!project.path().join("build/tuafixedstep.lua").exists());

    if let Some(love) = love_executable() {
        let mut command = Command::new(love);
        command.arg(project.path().join("dist/hex-scout.love"));
        #[cfg(target_os = "macos")]
        command.args(["-ApplePersistenceIgnoreState", "YES"]);
        let child = command
            .env("TUA_HEX_SMOKE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = wait_for_child_output(child, Duration::from_secs(30));
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("Hex native smoke passed"));
    }
}

#[test]
fn grid_tactics_example_packages_and_optionally_runs_with_love() {
    let project = TempDir::new("grid-tactics-example");
    let example = example_root("games/grid-tactics");
    fs::create_dir_all(project.path().join("src")).unwrap();
    for file in [
        "tua.toml",
        "src/main.tua",
        "src/conf.tua",
        "src/board.tua",
        "src/smoke.tua",
    ] {
        fs::copy(example.join(file), project.path().join(file)).unwrap();
    }
    let result = tua()
        .args(["package", "--target", "love", "--name", "grid-tactics"])
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(project.path().join("dist/grid-tactics.love").is_file());
    for runtime in ["tuagrid", "tuagridsearch", "tuapriorityqueue", "tuarot"] {
        assert!(project
            .path()
            .join(format!("build/{runtime}.lua"))
            .is_file());
    }
    assert!(!project.path().join("build/tuahex.lua").exists());

    if let Some(love) = love_executable() {
        let mut command = Command::new(love);
        command.arg(project.path().join("dist/grid-tactics.love"));
        #[cfg(target_os = "macos")]
        command.args(["-ApplePersistenceIgnoreState", "YES"]);
        let child = command
            .env("TUA_GRID_SMOKE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = wait_for_child_output(child, Duration::from_secs(60));
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("Grid native smoke passed"));
    }
}

#[test]
fn resource_example_packages_and_optionally_runs_with_love() {
    let project = TempDir::new("resource-example");
    let example = example_root("framework/resources");
    for file in [
        "tua.toml",
        "src/main.tua",
        "src/library.tua",
        "src/state.tua",
        "src/flow.tua",
        "src/smoke.tua",
        "src/screens/harbor.tua",
        "src/screens/lighthouse.tua",
        "src/assets/sprites/player.png",
        "src/assets/fonts/manrope.ttf",
        "src/assets/fonts/manrope-OFL.txt",
        "src/assets/sounds/jump.wav",
        "src/assets/shaders/solid.glsl",
    ] {
        let output = project.path().join(file);
        fs::create_dir_all(output.parent().unwrap()).unwrap();
        fs::copy(example.join(file), output).unwrap();
    }
    let result = tua()
        .args(["package", "--target", "love", "--name", "resources"])
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    for file in [
        "tuaassets.lua",
        "tuascreens.lua",
        "tuascope.lua",
        "screens/harbor.lua",
        "screens/lighthouse.lua",
        "assets/sprites/player.png",
        "assets/fonts/manrope.ttf",
        "assets/sounds/jump.wav",
        "assets/shaders/solid.glsl",
    ] {
        assert!(project.path().join("build").join(file).is_file(), "{file}");
    }
    let package = project.path().join("dist/resources.love");
    assert!(package.is_file());

    if let Some(love) = love_executable() {
        let child = Command::new(love)
            .arg(package)
            .env("TUA_ASSETS_SMOKE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = wait_for_child_output(child, Duration::from_secs(10));
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("Resources native smoke passed"));
    }
}

#[test]
fn love_minimal_example_builds_and_optionally_runs_with_love() {
    let temp = TempDir::new("love-minimal");
    let example = example_root("love/love-minimal");

    copy_dir_all(&example, temp.path()).expect("failed to copy love-minimal example");

    let build_output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build for love-minimal");

    assert!(
        build_output.status.success(),
        "tua build failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build_output.stdout),
        String::from_utf8_lossy(&build_output.stderr)
    );

    let stdout = String::from_utf8(build_output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("built 3 file(s)"));
    assert!(temp.path().join("build/conf.lua").is_file());
    assert!(temp.path().join("build/demo.lua").is_file());
    assert!(temp.path().join("build/main.lua").is_file());

    let main_output =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read main.lua");

    assert!(main_output.contains(r#"require("demo")"#));
    assert!(!main_output.contains(": DemoState"));

    let Some(love) = love_executable() else {
        eprintln!("skipping LOVE runtime validation; set TUA_TEST_LOVE_RUNTIME=1 to enable it");
        return;
    };

    let child = Command::new(&love)
        .arg(temp.path().join("build"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|source| panic!("failed to run {:?}: {source}", love));

    let love_output = wait_for_child_output(child, Duration::from_secs(5));

    assert!(
        love_output.status.success(),
        "LOVE runtime failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&love_output.stdout),
        String::from_utf8_lossy(&love_output.stderr)
    );
}

#[test]
fn love_full_example_builds_and_optionally_runs_with_love() {
    let temp = TempDir::new("love-full");
    let example = example_root("love/love-full");

    copy_dir_all(&example, temp.path()).expect("failed to copy love-full example");

    let check_output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check for love-full");

    assert!(
        check_output.status.success(),
        "tua check failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&check_output.stdout),
        String::from_utf8_lossy(&check_output.stderr)
    );

    let build_output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build for love-full");

    assert!(
        build_output.status.success(),
        "tua build failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build_output.stdout),
        String::from_utf8_lossy(&build_output.stderr)
    );

    let stdout = String::from_utf8(build_output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("built 7 file(s)"), "{stdout}");
    assert!(temp.path().join("game/baton.lua").is_file());
    assert!(temp.path().join("game/main.lua").is_file());
    assert!(temp.path().join("game/player.lua").is_file());
    assert!(temp.path().join("game/obstacles.lua").is_file());
    assert!(temp.path().join("game/friends.lua").is_file());
    assert!(temp.path().join("game/score.lua").is_file());
    assert!(temp.path().join("game/background.lua").is_file());
    assert!(temp.path().join("game/screen.lua").is_file());
    assert!(temp.path().join("game/assets/player/idle.png").is_file());

    let main_output =
        fs::read_to_string(temp.path().join("game/main.lua")).expect("failed to read main.lua");
    let player_output =
        fs::read_to_string(temp.path().join("game/player.lua")).expect("failed to read player.lua");

    assert!(main_output.contains(r#"require("background")"#));
    assert!(main_output.contains("---@param dt number"));
    assert!(!main_output.contains("function love.update(dt: number)"));
    // Signature metadata remains LuaCATS where representable; the
    // compound member expression is erased for stock Lua.
    assert!(player_output.contains("---@param amount number"));
    assert!(player_output.contains(r#"require("baton").new"#));
    assert!(player_output.contains("if player.lives <= 0 then"));
    assert!(!player_output.contains("player.lives -="));
    assert!(!player_output.contains("function player.damage(amount: number"));

    let Some(love) = love_executable() else {
        eprintln!(
            "skipping LOVE full runtime validation; set TUA_TEST_LOVE_RUNTIME=1 to enable it"
        );
        return;
    };

    let child = Command::new(&love)
        .arg(temp.path().join("game"))
        .env("TUA_LOVE_FULL_SMOKE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|source| panic!("failed to run {:?}: {source}", love));

    let love_output = wait_for_child_output(child, Duration::from_secs(5));

    assert!(
        love_output.status.success(),
        "LOVE full runtime failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&love_output.stdout),
        String::from_utf8_lossy(&love_output.stderr)
    );
}

#[test]
fn love_tua_example_keeps_tua_lua_and_vendored_feel_together() {
    let temp = TempDir::new("love-tua");
    let example = example_root("games/love-tua");

    copy_dir_all(&example, temp.path()).expect("failed to copy love-tua example");

    let check_output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check for love-tua");

    assert!(
        check_output.status.success(),
        "tua check failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&check_output.stdout),
        String::from_utf8_lossy(&check_output.stderr)
    );

    let build_output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build for love-tua");

    assert!(
        build_output.status.success(),
        "tua build failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build_output.stdout),
        String::from_utf8_lossy(&build_output.stderr)
    );

    assert!(temp.path().join("main.tua").is_file());
    assert!(temp.path().join("patterns.lua").is_file());
    assert!(temp.path().join("lib/feel/init.lua").is_file());
    assert!(temp.path().join("lib/feel/types/feel.lua").is_file());
    assert!(temp.path().join("build/main.lua").is_file());
    assert_eq!(
        fs::read(temp.path().join("patterns.lua")).expect("failed to read source patterns.lua"),
        fs::read(temp.path().join("build/patterns.lua"))
            .expect("failed to read built patterns.lua")
    );
    assert_eq!(
        fs::read(temp.path().join("lib/feel/init.lua"))
            .expect("failed to read source Feel runtime"),
        fs::read(temp.path().join("build/lib/feel/init.lua"))
            .expect("failed to read built Feel runtime")
    );
    assert!(!temp.path().join("build/lib/feel/types/feel.lua").exists());

    let Some(love) = love_executable() else {
        eprintln!("skipping LOVE/Tua runtime validation; set TUA_TEST_LOVE_RUNTIME=1 to enable it");
        return;
    };

    let child = Command::new(&love)
        .arg(temp.path().join("build"))
        .env("TUA_LOVE_TUA_SMOKE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|source| panic!("failed to run {:?}: {source}", love));

    let love_output = wait_for_child_output(child, Duration::from_secs(5));

    assert!(
        love_output.status.success(),
        "LOVE/Tua runtime failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&love_output.stdout),
        String::from_utf8_lossy(&love_output.stderr)
    );
}
