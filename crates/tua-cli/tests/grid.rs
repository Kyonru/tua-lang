mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r##"local walls: { [number]: boolean } = {}
walls[Grid.key(1, 0)] = true

local function enter(x: number, y: number, _fromX: number, _fromY: number, blocked: { [number]: boolean }): number?
  if x < -3 or x > 3 or y < -3 or y > 3 or blocked[Grid.key(x, y)] then
    return nil
  end
  return 1
end

local search: GridSearch = Grid.search({
  diagonals = true,
  diagonalCost = 1.5,
})
local reachable: number = search:range(0, 0, 1.5, enter, walls)
local found: boolean = search:find(0, 0, 3, 0, math.huge, enter, walls)
local spent: number? = search:costTo(3, 0)
local route = 0
search:path(3, 0, function(_x, _y)
  route += 1
end)
-- Inline callbacks get typed parameters without annotations.
local total = 0
search:each(function(cx, cy, cost)
  total += cx * 0 + cy * 0 + cost
end)
assert(total > 0)
local nx, ny = Grid.neighbor(0, 0, 2)
local facing: number? = Grid.direction(0, 0, 1, 1)
local steps: number = Grid.distance(0, 0, 3, 4, true)
local x, y = Grid.unkey(Grid.key(-2, 5))
assert(reachable == 6 and found and spent == 4.5 and route == 5)
assert(nx == 1 and ny == -1 and facing == 8 and steps == 4)
assert(x == -2 and y == 5)

local wall: number = Grid.edgeKey(0, 0, 1)
local wallX, wallY, wallSide = Grid.unkeyEdge(wall)
local backX, backY = search:previous(3, 0)
assert(Grid.edgeKey(1, 0, 5) == wall and wallX == 1 and wallY == 0 and wallSide == 5)
assert(backX ~= nil and backY ~= nil)

local fourWay = Grid.search()
assert(fourWay:range(0, 0, 1, enter, walls) == 4)
"##;

#[test]
fn grid_is_typed_optional_and_runs() {
    let project = support::TempDir::new("grid");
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
    assert!(build.join("tuagrid.lua").exists());
    assert!(build.join("tuagridsearch.lua").exists());
    assert!(!build.join("tuahex.lua").exists());
    assert!(!build.join("tuarot.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuagrid\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("grid_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/grid_runtime.lua")).unwrap();
        let result = Command::new(&lua)
            .arg(fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    for invalid in [
        SOURCE.replace("diagonals = true,", "diagonals = \"yes\","),
        SOURCE.replace("diagonalCost = 1.5,", "diagonalCost = \"high\","),
        SOURCE.replace(
            "Grid.distance(0, 0, 3, 4, true)",
            "Grid.distance(0, 0, \"far\")",
        ),
        SOURCE.replace("local steps: number", "local steps: string"),
        SOURCE.replace("local search: GridSearch", "local search: GridPath"),
        SOURCE.replace("  return 1\nend", "  return \"one\"\nend"),
        SOURCE.replace(
            "search:range(0, 0, 1.5, enter, walls)",
            "search:range(0, 0, enter, walls)",
        ),
        SOURCE.replace("local found: boolean", "local found: number"),
        SOURCE.replace("local spent: number?", "local spent: number"),
        SOURCE.replace("local facing: number?", "local facing: number"),
        SOURCE.replace("local wall: number", "local wall: string"),
        SOURCE.replace(
            "local backX, backY = search:previous(3, 0)",
            "local backX: number, backY: number = search:previous(3, 0)",
        ),
    ] {
        fs::write(&main, &invalid).unwrap();
        assert!(!run("check").status.success(), "{invalid}");
    }
    fs::write(
        &main,
        format!("local Grid = require(\"tuagrid\")\n{SOURCE}"),
    )
    .unwrap();
    assert!(run("check").status.success());
    fs::write(
        &main,
        "local Grid = { distance = function() return 5 end }\nreturn Grid.distance()\n",
    )
    .unwrap();
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    assert!(!build.join("tuagrid.lua").exists());
    assert!(!build.join("tuagridsearch.lua").exists());
}
