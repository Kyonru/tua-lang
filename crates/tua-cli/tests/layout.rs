mod support;

use std::fs;
use std::process::Command;

const EXAMPLE: &str = include_str!("../../../examples/features/src/layout.tua");

#[test]
fn layout_is_typed_optional_and_runs_on_emitted_lua() {
    let project = support::TempDir::new("layout");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    let build = project.path().join("build");
    let runtime = build.join("tualayout.lua");
    let run = |cmd: &str, source: &str| {
        fs::write(&main, source).unwrap();
        support::tua()
            .arg(cmd)
            .current_dir(project.path())
            .output()
            .unwrap()
    };
    for prefix in ["", "local Layout = require(\"tualayout\")\n"] {
        let result = run("build", &format!("{prefix}{EXAMPLE}"));
        assert!(result.status.success(), "{result:?}");
        let emitted = fs::read_to_string(build.join("main.lua")).unwrap();
        assert_eq!(
            emitted.matches("require(\"tualayout\")").count(),
            1,
            "{emitted}"
        );
        assert!(runtime.exists());
        assert!(!build.join("tuamotion.lua").exists());
        if let Some(lua) = support::lua_executable() {
            let result = Command::new(lua)
                .arg("main.lua")
                .current_dir(&build)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
    }
    let rect = "local r = Layout.rect(0, 0, 1, 1)\n";
    let result = run(
        "check",
        &format!(
            "{rect}local a, b = r:split('x', 1)\nreturn a:inset({{ left = 1 }}), b:unpack()\n"
        ),
    );
    assert!(result.status.success(), "{result:?}");
    for invalid in [
        "return r:align(1, 1, 'middle')",
        "return r:split('z', 1)",
        "return r:contains(false, 1)",
        "return r:inset({ top = 'bad' })",
        "local value: string = r.width",
        "r.width = -1",
        "return Layout.row({ gap = true })",
        "return Layout.inspect(r, r)",
        "return Layout.inspect(Layout.box(), 42)",
        "local width: string = Layout.inspect(Layout.box(), r).entries[1].width.available",
        "return Layout.column({ children = { r } })",
        "return Layout.box({ width = 'stretch' })",
        "return Layout.stack({ align = 'middle' })",
        "return Layout.fill('two')",
        "Layout.box():insert(Layout.box())",
        "Layout.column():setContentSize(10, 10)",
        "Layout.row():arrange('screen')",
        "Layout.box():setConstraints({ minWidth = true })",
        "Layout.stack():arrange(r, 'stats')",
        "Layout.row():invalidate(42)",
        "return Layout.grid({ count = 2, cellHeight = 20 })",
        "return Layout.grid({ cellWidth = 10, cellHeight = 10 }):cell('first')",
        "return Layout.wrap({ gap = false })",
        "return Layout.pick({{ bounds = 1 }}, 1, 2)",
        "return Layout.toLocal(1, 2, { scaleX = 'large' })",
        "return Layout.neighbor({}, 2, 'back')",
        "return Layout.grid({ cellWidth = 4, cellHeight = 4 }):neighbor(1, 'left', nil, true)",
        "return Layout.neighbor({}, 1, 'up', function(i: number): number return i end)",
        "return Layout.fan({ itemWidth = 10 })",
        "return Layout.arc({ sweep = 'half' })",
        "return Layout.arc({ count = 5 }):pose('last')",
        "Layout.arc({ count = 1 }):setFocus(1)",
        "Layout.fan({ itemWidth = 10, itemHeight = 20 }):setFocus(true)",
        "return r:reveal(1, 2)",
        "return Layout.box({ measure = 1 })",
        "return Layout.box({ measure = function() return 'wide', 10 end })",
        "return Layout.measureText(false, 'hello', 100)",
    ] {
        let result = run("check", &format!("{rect}{invalid}\n"));
        assert!(!result.status.success(), "accepted {invalid}");
    }
    for source in [
        "return 42\n",
        "local Layout = { rect = 5 }\nreturn Layout.rect\n",
        "type Layout = { value: number }\nlocal x: Layout = { value = 1 }\nreturn x\n",
    ] {
        let result = run("build", source);
        assert!(result.status.success(), "{result:?}");
        assert!(!runtime.exists(), "{source}");
    }

    let font = r#"
local font = {
  getWrap = function(self, text: string, width: number)
    return 50, { text }
  end,
  getHeight = function(self)
    return 15
  end,
  getLineHeight = function(self)
    return 1
  end,
}
return Layout.measureText(font, "hello", 100)
"#;
    assert!(run("check", font).status.success());
    assert!(!run("check", &font.replace("{ text }", "1"))
        .status
        .success());

    let replacement = "return { rect = function() return { width = 73 } end }\n";
    fs::write(project.path().join("src/tualayout.lua"), replacement).unwrap();
    for prefix in ["", "local Layout = require(\"tualayout\")\n"] {
        let source = format!("{prefix}assert(Layout.rect(0, 0, 1, 1).width == 73)\n");
        let result = run("build", &source);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(fs::read_to_string(&runtime).unwrap(), replacement);
        if let Some(lua) = support::lua_executable() {
            let result = Command::new(lua)
                .arg("main.lua")
                .current_dir(&build)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
    }

    fs::write(
        project.path().join("src/tualayout.lua"),
        "return { custom = function() return 'project' end }\n",
    )
    .unwrap();
    for prefix in ["", "local Layout = require(\"tualayout\")\n"] {
        let valid =
            format!("{prefix}local value: string = Layout.custom()\nassert(value == 'project')\n");
        let result = run("build", &valid);
        assert!(result.status.success(), "{result:?}");
        if let Some(lua) = support::lua_executable() {
            let result = Command::new(lua)
                .arg("main.lua")
                .current_dir(&build)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
        let missing = run(
            "check",
            &format!("{prefix}return Layout.rect(0, 0, 1, 1)\n"),
        );
        assert!(!missing.status.success(), "{missing:?}");
        assert!(
            String::from_utf8_lossy(&missing.stderr).contains("rect"),
            "{missing:?}"
        );
    }
}

#[test]
fn layout_direct_options_preserve_open_records_and_shadowing() {
    let project = support::TempDir::new("layout-options");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    let check = |source: &str| {
        fs::write(&main, source).unwrap();
        support::tua()
            .arg("check")
            .current_dir(project.path())
            .output()
            .unwrap()
    };
    let result = check(
        r#"
local actual = Layout.box()
actual:setWidth(80, 100)
actual:setHeight(90, 20, 60)
actual:setConstraints({ width = 80, minWidth = 100 })
actual:setConstraints({ minHeight = 40, maxHeight = 20 })
actual:setPadding(-3)
local group = Layout.row()
group:setGap(-2)
local wheel = Layout.arc({ count = 2, sweep = -8 })
local hand = Layout.fan({ count = 2, itemWidth = 20, itemHeight = 30, spacing = -1, lift = -2 })
local layers = Layout.stack({ spacing = 4 })
local arc = Layout.arc({ spacing = 4 })
local a = Layout.box({ widht = 160 })
local b = Layout.row({ spacing = 16 })
local c = Layout.box({ align = "left" })
local d = Layout.fill(0)
local e = Layout.box({ width = 160, minWidth = 240 })
local f = Layout.grid({ count = 2, children = {}, cellWidth = 40, cellHeight = 40 })
return a,b,c,d,e,f
"#,
    );
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    for needle in [
        "TL5013",
        "Use `width`",
        "Use `gap`",
        "anchor on a box",
        "positive weight",
        "minWidth 240",
        "retained children",
        "setWidth fixed value is below the minimum",
        "setHeight fixed value exceeds the maximum",
        "setConstraints fixed width 80 is below minWidth 100",
        "setConstraints minHeight 40 exceeds maxHeight 20",
        "setPadding must be nonnegative",
        "setGap must be nonnegative",
        "Layout.arc sweep exceeds one turn",
        "Layout.fan spacing cannot be negative",
        "Layout.fan lift cannot be negative",
        "Layout.stack does not support `spacing`",
        "Layout.arc does not support `spacing`",
    ] {
        assert!(report.contains(needle), "{report}");
    }
    assert_eq!(report.matches("Use `gap`").count(), 1, "{report}");
    let result = check(
        r#"
local opts = { width = 20, extra = 4 }
local hud = Layout.box(opts)
hud:setWidth(Layout.fill, 80)
local custom = { setWidth = function(self: any, a: number, b: number) return a + b end }
custom:setWidth(80, 100)
local other = { setConstraints = function(self: any, opts: any) return opts end }
other:setConstraints({ width = 80, minWidth = 100 })
hud:setConstraints({ width = 100, minWidth = 100 })
local wheel = Layout.arc({ count = 2, sweep = -6.283185307179586 })
local hand = Layout.fan({ count = 2, itemWidth = 20, itemHeight = 30, spacing = 0, tilt = -1 })
local Layout = { box = function(options: any) return options end }
return hud, Layout.box({ widht = 1 })
"#,
    );
    assert!(result.status.success(), "{result:?}");
    fs::write(
        project.path().join("src/tualayout.tua"),
        "return { box = function(options: any) return options end }\n",
    )
    .unwrap();
    let result = check("return Layout.box({ widht = 1 })\n");
    assert!(result.status.success(), "{result:?}");
}
