#!/usr/bin/env python3
"""Ordered LÖVE clear overload: actual native checking and stock runtime controls."""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess

from verify import Native, query
from verify_delta import Session

# This is the generated declaration shape, not a replacement catalog. The
# production generator's full-catalog control is tested separately in core.
DEFINITIONS = """
declare love: {
  graphics: {
    captureScreenshot: (callback: TuaLoveCatalogFunction) -> (),
    clear: (() -> ())
      & ((r: number, g: number, b: number, a: number?, clearstencil: boolean?, cleardepth: boolean?) -> ())
      & ((color: TuaLoveCatalogTable, ...(TuaLoveCatalogTable | boolean | number | nil)) -> ())
      & ((clearcolor: boolean, clearstencil: boolean, cleardepth: boolean) -> ()),
  },
}
"""

COLORS = '''--!strict
local first = { 0.2, 0.3, 0.4, 1 }
local second = { 0.5, 0.6, 0.7, 1 }
local clear = love.graphics.clear
return { first = first, second = second, clear = clear }
'''

MAIN = '''--!strict
local palette = require("colors")
local first = palette.first
local second = palette.second
local clear = palette.clear
love.graphics.clear()
love.graphics.clear(0.1, 0.2, 0.3)
love.graphics.clear(0.1, 0.2, 0.3, 1, false, true)
love.graphics.clear(false, true, false)
clear(first)
clear(first, second)
clear(first, second, false)
clear(first, second, false, true)
clear(first, second, nil, false)
clear(first, second, false, nil)
clear(first, second, 3, 0.5)
clear(first, second, 3)
local function screenshot(data: string): number
  return #data
end
love.graphics.captureScreenshot(screenshot)

local function colors(...: TuaLoveCatalogTable)
  clear(first, ...)
end
local function suffix()
  return second, true, nil
end
clear(first, suffix())

local function mixed(value: TuaLoveCatalogTable | boolean)
  clear(first, value, false)
  if type(value) == "table" then
    clear(first, value, second)
  end
end
local function dynamic(value: any)
  clear(first, value)
end
local function shadow()
  local love = {
    graphics = {
      clear = function(...: any)
        return 7
      end,
    },
  }
  return love.graphics.clear(first, false, second, true, false)
end
return { shadow = shadow, colors = colors, mixed = mixed, dynamic = dynamic }
'''

RUNTIME_CONF = """function love.conf(t)
  t.window.width = 64
  t.window.height = 64
  t.window.resizable = false
  t.modules.audio = false
  t.console = true
end
"""

# Only documented valid calls are executed. A static negative test need not
# invoke an invalid/unsafe native call (some C API variants may abort or crash).
RUNTIME_MAIN = '''local function run()
  print("LÖVE", love.getVersion())
  local first = love.graphics.newCanvas(2, 2)
  local second = love.graphics.newCanvas(2, 2)
  local c1 = { 0.2, 0.3, 0.4, 1 }
  local c2 = { 0.5, 0.6, 0.7, 1 }

  local function case(name, count, ...)
    print("START", name)
    io.stdout:flush()
    if count == 1 then
      love.graphics.setCanvas(first)
    else
      love.graphics.setCanvas({ first, second })
    end
    local ok, message = pcall(love.graphics.clear, ...)
    love.graphics.setCanvas()
    print(name, tostring(ok), tostring(message))
    io.stdout:flush()
    assert(ok, message)
  end

  case("one-color", 1, c1)
  case("two-colors", 2, c1, c2)
  case("bool-stencil", 2, c1, c2, false)
  case("bool-flags", 2, c1, c2, false, true)
  case("nil-stencil", 2, c1, c2, nil, false)
  case("nil-depth", 2, c1, c2, false, nil)
  case("numeric-flags", 2, c1, c2, 3, 0.5)
  case("numeric-stencil", 2, c1, c2, 3)
end

function love.load()
  local ok, message = pcall(run)
  if not ok then
    print("PROBE_ERROR", message)
  end
  io.stdout:flush()
  love.event.quit(ok and 0 or 1)
end
'''


def request(main=MAIN, definitions=DEFINITIONS):
    return {
        "version": 1, "revision": 1, "entry": "main.tua",
        "definitions": definitions, "sources": {"main.tua": main, "colors.luau": COLORS},
        "edges": [{"from": "main.tua", "literal": "colors", "to": "colors.luau"}],
        "queries": [], "metrics": True, "nativeDomains": ["love"],
    }


TAIL = '''--!strict
local palette = require("colors")
local first = palette.first
local second = palette.second
local clear = palette.clear
'''


def check(native, library):
    base = request()
    valid = native(base)
    assert valid["status"] == "checked" and not valid["diagnostics"], valid
    assert valid["metrics"]["checkedLoveClearCalls"]["main.tua"] >= 8, valid["metrics"]
    cases = {
        "tableAfterFlag": ("clear(first, false, second)\n", "color tables must precede"),
        "threeFlags": ("clear(first, true, false, nil)\n", "at most two"),
        "numericBeforeTable": ("clear(first, 3, second)\n", "color tables must precede"),
        "nilBeforeTable": ("clear(first, nil, second)\n", "color tables must precede"),
        "unionOrdering": ("local function run(v: TuaLoveCatalogTable | boolean) clear(first, v, second) end\n", "color tables must precede"),
        "unionCount": ("local function run(v: boolean | number | nil) clear(first, v, v, v) end\n", "at most two"),
        "unboundedFlags": ("local function run(...: boolean) clear(first, ...) end\n", "variadic color tables"),
        "tablesAfterFlag": ("local function run(...: TuaLoveCatalogTable) clear(first, true, ...) end\n", "variadic color tables"),
        "expandedOrder": ("local function suffix() return true, second end\nclear(first, suffix())\n", "color tables must precede"),
        "expandedCount": ("local function suffix() return false, true, nil end\nclear(first, suffix())\n", "at most two"),
    }
    negatives = {}
    for name, (suffix, expected) in cases.items():
        result = native(request(TAIL + suffix))
        assert result["status"] == "checked" and result["diagnostics"], (name, result)
        assert any(expected in error["message"] for error in result["diagnostics"]), (name, result)
        assert all(error["module"] == "main.tua" for error in result["diagnostics"]), (name, result)
        negatives[name] = result
    wrong_values = {}
    for name, call in {
        "wrongColor": 'clear("wrong")',
        "wrongSuffix": 'clear(first, "wrong")',
        "wrongFunction": 'clear(first, function() end)',
        "wrongCallback": "love.graphics.captureScreenshot(7)",
    }.items():
        wrong_value = native(request(TAIL + call + "\n"))
        assert wrong_value["diagnostics"], (name, wrong_value)
        assert not any("color tables must precede" in error["message"] or "at most two" in error["message"]
                       for error in wrong_value["diagnostics"]), wrong_value
        wrong_values[name] = wrong_value

    # The ordinary upstream overload resolver on this pin accepts one
    # dynamic suffix, but cannot establish some longer any-containing packs.
    # Keep its explicit conservative diagnostics rather than add an unsafe
    # universal any overload that would also accept invalid static shapes.
    dynamics = {}
    for name, code in {
        "middle": "local function run(v: any) clear(first, v, second) end\n",
        "afterFlag": "local function run(v: any) clear(first, true, v) end\n",
        "afterTwoFlags": "local function run(v: any) clear(first, false, true, v) end\n",
        "dynamicPack": "local function run(...: any) clear(first, ...) end\n",
    }.items():
        result = native(request(TAIL + code))
        assert result["status"] == "checked" and result["diagnostics"], (name, result)
        assert all("flags" not in error["message"] for error in result["diagnostics"]), (name, result)
        dynamics[name] = result

    # A true monomorphic resolved native function uses the pin's ordinary
    # MagicFunction::typeCheck path (no intersection post-pass needed).
    mono = """declare love: { graphics: { clear: (TuaLoveCatalogTable, ...(TuaLoveCatalogTable | boolean | number | nil)) -> () } }"""
    mono_bad = native(request(TAIL + "clear(first, true, second)\n", mono))
    assert any("color tables must precede" in error["message"] for error in mono_bad["diagnostics"]), mono_bad
    assert mono_bad["metrics"]["checkedLoveClearCalls"]["main.tua"] == 0, mono_bad["metrics"]

    # A same-named host declaration without the exact generated shape and
    # an authored shadow must not acquire this native rule.
    nonmatching = DEFINITIONS.replace("...(TuaLoveCatalogTable | boolean | number | nil)", "...unknown")
    control = native(request(TAIL + "clear(first, true, second, false, true)\n", nonmatching))
    assert control["status"] == "checked" and not control["diagnostics"], control
    assert "checkedLoveClearCalls" not in control["metrics"], control["metrics"]

    # Error locations and lifecycle use the actual retained Module. On a
    # warm revision no second call pass runs and cached errors stay identical.
    source = TAIL + "clear(first, true, second)\n"
    start = {
        "version": 2, "revision": 1, "baseRevision": None, "entry": "main.tua",
        "sourceChanges": {"main.tua": {"version": 1, "text": source},
                          "colors.luau": {"version": 1, "text": COLORS}},
        "removedSources": [], "edgeChanges": base["edges"], "queries": [],
        "definitions": DEFINITIONS, "nativeDomains": ["love"], "domainProjection": "",
        "strictness": "strict", "moduleStrictness": {},
    }
    with Session(library) as session:
        first = session(start)
        assert first["status"] == "checked" and first["diagnostics"], first
        error = next(item for item in first["diagnostics"] if "color tables must precede" in item["message"])
        begin, end = error["span"]["start"], error["span"]["end"]
        assert begin[0] == end[0] and source.splitlines()[begin[0]][begin[1]:end[1]] == "second", error
        empty = {
            "version": 2, "revision": 1, "baseRevision": 1, "entry": "main.tua",
            "sourceChanges": {}, "removedSources": [], "edgeChanges": [], "queries": [],
        }
        warm = session(empty)
        assert warm["diagnostics"] == first["diagnostics"], warm
        assert warm["metrics"]["checkedLoveClearCalls"] == {}, warm["metrics"]
        edit = copy.deepcopy(empty)
        edit.update({"revision": 2, "sourceChanges": {
            "main.tua": {"version": 2, "text": TAIL + "clear(first, second, true)\n"}
        }})
        changed = session(edit)
        assert changed["status"] == "checked" and not changed["diagnostics"], changed
        assert changed["metrics"]["checkedLoveClearCalls"] == {"main.tua": 1}, changed["metrics"]
    return {"valid": valid, "negative": negatives, "wrongOperands": wrong_values,
            "dynamicBoundary": dynamics, "monomorphicNative": mono_bad, "nonmatchingDeclaration": control, "initial": first, "warm": warm, "changed": changed}


def stock_runtime(executable, output):
    game = output / "stock-game"
    game.mkdir(parents=True, exist_ok=True)
    (game / "conf.lua").write_text(RUNTIME_CONF)
    (game / "main.lua").write_text(RUNTIME_MAIN)
    result = subprocess.run([str(executable.resolve()), str(game.resolve())], cwd=game,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=20)
    log = output / "stock-love.log"
    log.write_bytes(result.stdout)
    text = result.stdout.decode(errors="replace")
    assert result.returncode == 0 and text.count("\ttrue\tnil") == 8, text
    return {"exit": result.returncode, "logSha256": hashlib.sha256(result.stdout).hexdigest(),
            "love": str(executable.resolve())}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--love", type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    report = check(Native(args.library), args.library)
    report["librarySha256"] = hashlib.sha256(args.library.read_bytes()).hexdigest()
    if args.love:
        report["stockRuntime"] = stock_runtime(args.love, args.out)
    (args.out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("LÖVE clear ordered rows/flags native checking, actual alias identity and retained diagnostics passed")


if __name__ == "__main__":
    main()
