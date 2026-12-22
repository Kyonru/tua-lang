mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r##"type Turn = {
  name: string,
  speed: number,
}

local turns: PriorityQueue<Turn> = PriorityQueue.new()
turns:push({
  name = "scout",
  speed = 3,
}, 10)
turns:push({
  name = "knight",
  speed = 2,
}, 5)
local upcoming, at = turns:peek()
local first, priority = turns:pop()
local name: string = if first then first.name else "none"
local waiting: number = turns:count()
turns:clear()
assert(upcoming == first and at == 5 and priority == 5)
assert(name == "knight" and waiting == 1 and turns:count() == 0)
"##;

#[test]
fn priority_queue_is_typed_optional_and_runs() {
    let project = support::TempDir::new("priority-queue");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    fs::write(&main, SOURCE).unwrap();
    let run = |command: &str| {
        support::tua()
            .arg(command)
            .current_dir(project.path())
            .output()
            .unwrap()
    };
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    let build = project.path().join("build");
    assert!(build.join("tuapriorityqueue.lua").exists());
    assert!(!build.join("tuagridsearch.lua").exists());
    assert!(!build.join("tuaboundedqueue.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuapriorityqueue\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("priority_queue_runtime.lua");
        fs::write(
            &fixture,
            include_str!("fixtures/priority_queue_runtime.lua"),
        )
        .unwrap();
        let result = Command::new(&lua)
            .arg(fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    for invalid in [
        // The annotation decides what the queue holds.
        SOURCE.replace("name = \"scout\",", "title = \"scout\","),
        SOURCE.replace("}, 10)", "}, \"soon\")"),
        SOURCE.replace("local name: string", "local name: number"),
        SOURCE.replace("local waiting: number", "local waiting: string"),
        SOURCE.replace("turns:clear()", "turns:clear(1)"),
        SOURCE.replace("PriorityQueue<Turn>", "PriorityQueue<Turn, number>"),
    ] {
        fs::write(&main, &invalid).unwrap();
        assert!(!run("check").status.success(), "{invalid}");
    }
    fs::write(
        &main,
        format!("local PriorityQueue = require(\"tuapriorityqueue\")\n{SOURCE}"),
    )
    .unwrap();
    assert!(run("check").status.success());
    fs::write(
        &main,
        "local PriorityQueue = { new = function() return 5 end }\nreturn PriorityQueue.new()\n",
    )
    .unwrap();
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    assert!(!build.join("tuapriorityqueue.lua").exists());
}
