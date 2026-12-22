mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r##"local layout: HexLayout = Hex.layout({
  size = 32,
  orientation = "flat",
})
local q, r = layout:fromPixel(100, 40)
local x: number, y: number = layout:toPixel(q, r)
local steps: number = Hex.distance(q, r, 0, 0)
local cells: { [number]: boolean } = {}
Hex.range(0, 0, 2, function(cq, cr)
  cells[Hex.key(cq, cr)] = true
end)
local clear = Hex.line(0, 0, 3, -1, function(lq: number, lr: number, blocked: { [number]: boolean })
  return not blocked[Hex.key(lq, lr)]
end, cells)
local column, row = layout:toOffset(q, r)
assert(q == 2 and r == 0 and steps == 2)
assert(math.abs(x - 96) < 0.001 and math.abs(y - 55.4256) < 0.001)
assert(clear == false and column == 2 and row == 1)
assert(select("#", layout:corners(q, r)) == 12)

local function enter(cq: number, cr: number, _fromQ: number, _fromR: number, open: { [number]: boolean }): number?
  if open[Hex.key(cq, cr)] then
    return 1
  end
  return nil
end
local search: HexSearch = Hex.search({ minStepCost = 1 })
local reachable: number = search:range(0, 0, 2, enter, cells)
local found: boolean = search:find(0, 0, 2, -1, math.huge, enter, cells)
local spent: number? = search:costTo(2, -1)
local route = 0
search:path(2, -1, function(_rq, _rr)
  route += 1
end)
-- Inline callbacks get typed parameters without annotations.
local total = 0
search:each(function(eq, er, cost)
  total += eq * 0 + er * 0 + cost
end)
local facing: number? = Hex.direction(0, 0, 1, -1)
local turnedQ, turnedR = Hex.rotate(1, 0, 1)
assert(reachable == 19 and found and spent == 2 and route == 3)
assert(facing == 2 and turnedQ == 1 and turnedR == -1)

local riverKey: number = Hex.edgeKey(0, 0, 1)
local ownerQ, ownerR, side = Hex.unkeyEdge(riverKey)
local x1: number, y1: number, x2: number, y2: number = layout:edge(0, 0, 1)
local firstColumn, firstRow, lastColumn, lastRow = layout:offsetBounds(0, 0, 320, 240)
local diagonalQ, diagonalR = Hex.diagonal(0, 0, 1)
local mirroredQ, mirroredR = Hex.reflect(1, 0, "r")
local seen = 0
Hex.visible(0, 0, 2, function(vq, vr)
  return vq == 1 and vr == 0
end, function()
  seen += 1
end)
local backQ, backR = search:previous(2, -1)
assert(Hex.edgeKey(1, 0, 4) == riverKey and ownerQ == 0 and ownerR == 0 and side == 1)
assert(diagonalQ == 2 and diagonalR == -1 and mirroredQ == -1 and mirroredR == 0)
assert(firstColumn <= 0 and firstRow <= 0 and lastColumn >= 6 and lastRow >= 4)
assert(x1 ~= x2 or y1 ~= y2)
assert(seen > 1 and backQ ~= nil and backR ~= nil)
"##;

#[test]
fn hex_is_typed_optional_and_runs() {
    let project = support::TempDir::new("hex");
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
    assert!(build.join("tuahex.lua").exists());
    assert!(build.join("tuagridsearch.lua").exists());
    assert!(!build.join("tuagrid.lua").exists());
    assert!(!build.join("tuafixedstep.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuahex\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("hex_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/hex_runtime.lua")).unwrap();
        let result = Command::new(&lua)
            .arg(fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    for invalid in [
        SOURCE.replace("orientation = \"flat\"", "orientation = \"diagonal\""),
        SOURCE.replace("size = 32,", "size = \"large\","),
        SOURCE.replace("Hex.distance(q, r, 0, 0)", "Hex.distance(q, r, \"origin\")"),
        SOURCE.replace("local steps: number", "local steps: string"),
        SOURCE.replace(
            "local x: number, y: number =",
            "local x: number, y: number, z: number =",
        ),
        SOURCE.replace("local layout: HexLayout", "local layout: HexGrid"),
        SOURCE.replace("local riverKey: number", "local riverKey: string"),
        SOURCE.replace("Hex.reflect(1, 0, \"r\")", "Hex.reflect(1, 0, \"x\")"),
        SOURCE.replace(
            "local x1: number, y1: number, x2: number, y2: number =",
            "local x1: number, y1: number, x2: number, y2: number, z: number =",
        ),
        SOURCE.replace("Hex.visible(0, 0, 2,", "Hex.visible(0, 0, \"far\","),
        SOURCE.replace(
            "local backQ, backR = search:previous(2, -1)",
            "local backQ: number, backR: number = search:previous(2, -1)",
        ),
        SOURCE.replace("    return 1\n", "    return \"one\"\n"),
        SOURCE.replace(
            "search:range(0, 0, 2, enter, cells)",
            "search:range(0, 0, enter, cells)",
        ),
        SOURCE.replace("local found: boolean", "local found: number"),
        SOURCE.replace("local spent: number?", "local spent: number"),
        SOURCE.replace(
            "Hex.search({ minStepCost = 1 })",
            "Hex.search({ minStepCost = \"low\" })",
        ),
    ] {
        fs::write(&main, &invalid).unwrap();
        assert!(!run("check").status.success(), "{invalid}");
    }
    fs::write(&main, format!("local Hex = require(\"tuahex\")\n{SOURCE}")).unwrap();
    assert!(run("check").status.success());
    fs::write(
        &main,
        "local Hex = { distance = function() return 5 end }\nreturn Hex.distance()\n",
    )
    .unwrap();
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    assert!(!build.join("tuahex.lua").exists());
    assert!(!build.join("tuagridsearch.lua").exists());
}
