mod support;

use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Output;
use support::{tua, TempDir};

fn project() -> TempDir {
    let dir = TempDir::new("replay");
    let root = dir.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n[test]\nsource = \"tests\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local game = { taps = 0, clicks = 0, ticks = 0 }
function love.keypressed(key: string)
  if key == "space" then
    game.taps += 1
  end
end
function love.mousepressed(x: number, y: number, button: number)
  assert(x == 12 and y == 34 and button == 1)
  game.clicks += 1
end
function love.update(dt: number)
  assert(dt == 1 / 60)
  game.ticks += 1
end
return game
"#,
    )
    .unwrap();
    fs::write(
        root.join("tests/check.luau"),
        r#"type Game = { taps: number, clicks: number, ticks: number }
local scenario: ReplayScenario<Game> = {
  beforeFrame = function(ctx: ReplayContext<Game>)
    assert(ctx.game.ticks == ctx.frame - 1)
    ctx.key("space", ctx.frame <= 2)
    ctx.pointer(12, 34, ctx.frame == 1)
  end,
  afterFrame = function(ctx: ReplayContext<Game>)
    assert(ctx.game.ticks == ctx.frame)
    assert(love.keyboard.isDown("space") == (ctx.frame <= 2))
    assert(love.mouse.isDown(1) == (ctx.frame == 1))
  end,
  verify = function(ctx: ReplayContext<Game>)
    assert(ctx.game.taps == 1 and ctx.game.clicks == 1)
    assert(ctx.seed == 0 and ctx.frame == 3 and ctx.time == 3 * ctx.dt)
  end,
}
return scenario
"#,
    )
    .unwrap();
    dir
}

fn failed(output: Output, reason: &str) {
    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(reason),
        "{output:?}"
    );
}

fn metadata(root: &Path) -> Value {
    serde_json::from_slice(&fs::read(root.join("out/provenance.json")).unwrap()).unwrap()
}

#[test]
fn replay_help_and_argument_limits() {
    let help = tua().args(["replay", "--help"]).output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("verify(context)"));
    for (flag, value) in [
        ("--frames", "0"),
        ("--frames", "18001"),
        ("--fps", "241"),
        ("--timeout", "0"),
        ("--seed", "2147483648"),
        ("--unknown", "1"),
    ] {
        failed(
            tua()
                .args(["replay", "test.lua", flag, value])
                .output()
                .unwrap(),
            flag,
        );
    }
    failed(
        tua().args(["replay", "a.lua", "b.lua"]).output().unwrap(),
        "one scenario",
    );
    failed(tua().arg("replay").output().unwrap(), "SCENARIO");
}

#[test]
fn replay_rejects_bad_scenarios_and_preserves_existing_output() {
    let project = project();
    let root = project.path();
    let run = |scenario: &str, path: &str| {
        tua()
            .current_dir(root)
            .args(["replay", scenario, "--output", path, "--love", "./missing"])
            .output()
            .unwrap()
    };
    failed(
        run("tests/missing.lua", "out"),
        "cannot open replay scenario",
    );
    failed(run("tua.toml", "out"), "expected a .lua");
    failed(run("tests/check.luau", "src/run"), "outside source");
    failed(run("tests/check.luau", "SRC/run"), "outside source");
    failed(run("tests/check.luau", "build/run"), "outside source");
    failed(run("tests/check.luau", "Build/run"), "outside source");
    assert!(!root.join("SRC/run").exists());
    assert!(!root.join("Build/run").exists());
    failed(run("tests/check.luau", "tests"), "outside source");
    #[cfg(unix)]
    {
        let external = TempDir::new("replay-alias");
        let alias = external.path().join("alias");
        std::os::unix::fs::symlink(root.join("src"), &alias).unwrap();
        let path = alias.join("nested/run");
        failed(
            run("tests/check.luau", path.to_str().unwrap()),
            "outside source",
        );
        assert!(!root.join("src/nested").exists());
    }
    fs::write(root.join("tests/check.luau"), "local function check(ctx: ReplayContext<{ shots: number }>)\n  ctx.key(12, true)\n  return ctx.game.missing\nend\nreturn { verify = check }\n").unwrap();
    failed(run("tests/check.luau", "out"), "check.luau");
    assert_eq!(metadata(root)["status"], "failed");
    let log = fs::read_to_string(root.join("out/build.log")).unwrap();
    assert!(log.contains("missing"), "{log}");
    failed(run("tests/check.luau", "out"), "new output directory");
    assert_eq!(fs::read_to_string(root.join("out/build.log")).unwrap(), log);
}

#[cfg(unix)]
#[test]
fn replay_requires_verification_complete_capture_and_a_bounded_run() {
    use std::os::unix::fs::PermissionsExt;
    let project = project();
    let root = project.path();
    fs::write(
        root.join("external.lua"),
        "return { verify = function() end }\n",
    )
    .unwrap();
    for (out, script, reason) in [
        (
            "early",
            "printf 'TUA_REPLAY_OK\\t3\\n'",
            "without completing",
        ),
        (
            "partial",
            r#"printf 'TUA_REPLAY_OK\t3\n' > "$TUA_REPLAY_OUTPUT/runtime.tsv""#,
            "incomplete capture",
        ),
        ("slow", "exec sleep 10", "timed out"),
    ] {
        let stub = root.join("love");
        fs::write(&stub, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        failed(
            tua()
                .current_dir(root)
                .args([
                    "replay",
                    "external.lua",
                    "--capture",
                    "--output",
                    out,
                    "--frames",
                    "3",
                    "--timeout",
                    if out == "slow" { "1" } else { "60" },
                    "--love",
                ])
                .arg(stub)
                .output()
                .unwrap(),
            reason,
        );
        assert!(root.join(out).join("runtime.log").is_file());
        assert!(!root.join("build").exists());
    }
}

#[test]
fn native_replay_drives_input_and_runs_typed_and_plain_scenarios() {
    let Some(love) = support::love_executable() else {
        return;
    };
    let project = project();
    let root = project.path();
    fs::write(
        root.join("src/conf.lua"),
        r#"function love.conf(t)
  t.identity = "normal-saves"
  t.window.width = 128
  t.window.height = 80
end
"#,
    )
    .unwrap();
    let build = tua().current_dir(root).arg("build").output().unwrap();
    assert!(build.status.success(), "{build:?}");
    let original = fs::read(root.join("build/main.lua")).unwrap();
    let replay = |path, out| {
        tua()
            .current_dir(root)
            .args([
                "replay",
                path,
                "--frames",
                "3",
                "--fps",
                "60",
                "--seed",
                "0",
                "--capture",
                "--output",
                out,
                "--love",
            ])
            .arg(&love)
            .output()
            .unwrap()
    };
    let run = replay("tests/check.luau", "out");
    assert!(run.status.success(), "{run:?}");
    assert_eq!(metadata(root)["status"], "passed");
    assert_eq!(metadata(root)["seed"], 0);
    assert!(root.join("out/frames/000003.png").is_file());
    fs::write(
        root.join("external.lua"),
        r#"return {
  setup = function(ctx)
    assert(ctx.frame == 0)
    assert(love.filesystem.getIdentity():match("^tua%-replay%-"))
    assert(love.filesystem.write("save.txt", "isolated"))
  end,
  verify = function(ctx)
    assert(ctx.game.ticks == 3 and ctx.game.taps == 0)
    io.write(string.rep("x", 20000))
  end,
}
"#,
    )
    .unwrap();
    let run = replay("external.lua", "plain");
    assert!(run.status.success(), "{run:?}");
    let plain: Value =
        serde_json::from_slice(&fs::read(root.join("plain/provenance.json")).unwrap()).unwrap();
    assert!(plain["love_version"].is_string());
    assert!(plain["lua_version"].is_string());
    assert!(plain["jit_enabled"].is_boolean());
    let log = fs::read_to_string(root.join("plain/runtime.log")).unwrap();
    let save = log
        .lines()
        .find_map(|line| line.strip_prefix("TUA_REPLAY_SAVE\t"))
        .unwrap();
    assert!(!Path::new(save).exists(), "{save}");
    fs::write(
        root.join("external.lua"),
        "return { verify = function() error('wrong score') end }",
    )
    .unwrap();
    failed(replay("external.lua", "failed"), "wrong score");
    fs::write(root.join("external.lua"), "return {}\n").unwrap();
    failed(replay("external.lua", "no-verify"), "must provide verify");
    fs::write(
        root.join("tests/check.luau"),
        "return { verify = function() error('wrong score') end }\n",
    )
    .unwrap();
    failed(replay("tests/check.luau", "bad-typed"), "check.luau:1");
    assert_eq!(fs::read(root.join("build/main.lua")).unwrap(), original);
    assert!(!root.join("build/__tua_tests__").exists());
    assert!(!root.join("build/__tua_replay_game.lua").exists());
}

#[test]
fn replay_wraps_callbacks_installed_during_load_with_optional_modules_disabled() {
    let Some(love) = support::love_executable() else {
        return;
    };
    let project = project();
    let root = project.path();
    fs::write(
        root.join("src/conf.lua"),
        r#"function love.conf(settings)
  settings.modules.mouse = false
  settings.modules.keyboard = false
  settings.modules.math = false
end
"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local game = { updates = 0, draws = 0 }
function love.load()
  function love.update()
    game.updates += 1
  end
  function love.draw()
    game.draws += 1
  end
end
return game
"#,
    )
    .unwrap();
    fs::write(
        root.join("late.lua"),
        r#"return {
  verify = function(ctx)
    assert(ctx.game.updates == 3)
    assert(ctx.game.draws == 3)
  end,
}
"#,
    )
    .unwrap();
    let output = tua()
        .current_dir(root)
        .args(["replay", "late.lua", "--frames", "3", "--love"])
        .arg(love)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
