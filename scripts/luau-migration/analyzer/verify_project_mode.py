#!/usr/bin/env python3
"""Exercise the explicit M2 project marker through the actual Tua CLI."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import shutil


MAIN = """--!strict
local first = require("./stats")
local second = require("@game/stats")
local Feel = require("lib.feel")
local Jit = require("jitcalc")
local amount: number = Feel.amount("pulse")
local measurement, valid = Jit.measure()
local value: number = measurement
local flag: boolean = valid
local score = if first.score > 0 then first.score else 0
local width, height = love.graphics.getDimensions()
local point = vec2(width, height)
local state = store({ score = score })
state:watch("score", function(value, previous, current)
  local result: number = value + previous + current.score
  print(result)
end)
local component = ECS.component("Position", { x = "number", y = "number" })
local world = ECS.world()
local entity = world:create()
world:add(entity, component, { x = point.x, y = point.y })
local bus = signal()
bus:emit("changed", second.score)
bus:on("changed", function(value)
  local result: number = value
  print(result)
end)
return state
"""

STATS = """--!strict
local legacy = require("legacy")
return { score = legacy.score() }
"""

LEGACY = """local M = {}
function M.score()
  return 7
end
return M
"""

JIT_ONLY = """local M = {}
function M.measure()
  ::again::
  return 7, true
end
return M
"""


def command(binary, root, *args, success=True):
    env = dict(os.environ)
    env.pop("TUA_LUAU_MIGRATION_SPIKE", None)
    env.pop("TUA_LUAU_SPIKE_DOMAIN", None)
    result = subprocess.run(
        [str(binary.resolve()), *args],
        cwd=root,
        env=env,
        text=True,
        capture_output=True,
        timeout=60,
    )
    assert (result.returncode == 0) == success, {
        "args": args, "stdout": result.stdout, "stderr": result.stderr,
    }
    return {"status": result.returncode, "stdout": result.stdout, "stderr": result.stderr}


def verify(binary, root):
    src = root / "src"
    src.mkdir()
    config = root / "tua.toml"
    config.write_text(
        'language = "luau"\nsource = "src"\nout = "build"\nmain = "main.luau"\n'
        'target = "love11-luajit"\n'
        '\n[[asset_pipelines]]\nname = "never-run-during-analysis"\n'
        'inputs = ["source.asset"]\ncommand = ["./must-not-start"]\n'
        'output = "src/generated"\n'
        '\n[[type_libraries]]\npath = "types/feel"\n'
        'declaration_prefix = "feel"\nruntime_prefix = "lib.feel"\n'
    )
    (root / "source.asset").write_text("inert asset fixture\n")
    (root / ".luaurc").write_text(json.dumps({
        "languageMode": "strict", "aliases": {"game": "src"},
    }))
    main = src / "main.luau"
    stats = src / "stats.tua"
    main.write_text(MAIN)
    stats.write_text(STATS)
    (src / "legacy.lua").write_text(LEGACY)
    (src / "jitcalc.lua").write_text(JIT_ONLY)
    # Use the real existing LuaCATS declaration/runtime pair, not a guessed
    # interface or a rewritten runtime Lua asset.
    repo = Path(__file__).resolve().parents[3]
    feel = repo / "examples/love-tua/lib/feel"
    runtime = src / "lib/feel/init.lua"
    runtime.parent.mkdir(parents=True)
    declaration = root / "types/feel/feel.lua"
    declaration.parent.mkdir(parents=True)
    shutil.copyfile(feel / "init.lua", runtime)
    shutil.copyfile(feel / "types/feel.lua", declaration)
    runtime_bytes = runtime.read_bytes()
    result = {"positive": command(binary, root, "check")}
    assert "checked 2 file(s)" in result["positive"]["stdout"], result
    assert not (src / "generated").exists(), result
    assert runtime.read_bytes() == runtime_bytes, result
    assert (src / "jitcalc.lua").read_text() == JIT_ONLY, result

    # Both extensions are typed under the same durable project mode.
    peer = src / "main.tua"
    main.rename(peer)
    config.write_text(config.read_text().replace("main.luau", "main.tua"))
    result["peer"] = command(binary, root, "check")
    assert result["peer"]["stdout"] == result["positive"]["stdout"], result

    stats.write_text(STATS.replace("legacy.score()", '"wrong"'))
    result["type_negative"] = command(binary, root, "check", success=False)
    assert "TL1100" in result["type_negative"]["stderr"], result
    stats.write_text(STATS)
    peer.write_text(MAIN.replace('Feel.amount("pulse")', 'Feel.amount(7)'))
    result["luacats_negative"] = command(binary, root, "check", success=False)
    assert "TL1100" in result["luacats_negative"]["stderr"], result
    peer.write_text(MAIN)

    collision = src / "stats.luau"
    collision.write_text(STATS)
    result["output_collision"] = command(binary, root, "check", success=False)
    assert "stats.tua" in result["output_collision"]["stderr"] and "stats.luau" in result["output_collision"]["stderr"], result
    collision.unlink()

    declaration = src / "types.d.luau"
    declaration.write_text("export type Score = number\nreturn {}\n")
    peer.write_text('local Types = require("types")\nlocal score: Types.Score = 1\n' + MAIN)
    result["runtime_declaration_rejected"] = command(binary, root, "check", success=False)
    assert "analysis-only module" in result["runtime_declaration_rejected"]["stderr"], result
    # Unlike a runtime local require used only as a type namespace, this
    # expression is literally inside erased typeof syntax.
    peer.write_text('type ModuleShape = typeof(require("types"))\n' + MAIN)
    result["erased_type_require"] = command(binary, root, "check")
    peer.write_text(MAIN)
    declaration.unlink()

    (src / "nested").mkdir()
    (src / "nested/value.lua").write_text("return { value = 7 }\n")
    (src / "legacy.lua").write_text('local value = require("nested/value")\n' + LEGACY)
    peer.write_text('local same = require("nested.value")\n' + MAIN)
    result["runtime_key_conflict"] = command(binary, root, "check", success=False)
    assert "conflicting Lua runtime require keys" in result["runtime_key_conflict"]["stderr"], result
    (src / "legacy.lua").write_text(LEGACY)
    peer.write_text(MAIN)

    config_source = root / ".luaurc"
    original_config = config_source.read_text()
    config_source.write_text(json.dumps({"target": "roblox"}))
    result["config_target_rejected"] = command(binary, root, "check", success=False)
    config_source.write_text(original_config)

    # A config marker never opts in to typed plain .lua.
    config.write_text(config.read_text().replace('target = "love11-luajit"', 'target = "love11-luajit"\nextension = "lua"'))
    result["typed_lua_rejected"] = command(binary, root, "check", success=False)
    assert "Luau typed extensions" in result["typed_lua_rejected"]["stderr"], result
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="tua-m2-project-") as directory:
        report = verify(args.binary, Path(directory).resolve())
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("Explicit project marker, mixed suffixes, native contextual checking and configuration controls passed")
    print(hashlib.sha256(args.output.read_bytes()).hexdigest(), args.output)


if __name__ == "__main__":
    main()
