#!/usr/bin/env python3
"""Actual adopted game-math lowering on PUC Lua5.1, LuaJIT and stock LÖVE."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

MAIN = """local provider = require("./provider")
local library = provider.math
local function use(view: { round: (number, number?) -> number }): number
  return view.round(-2.25, 1)
end
local rounded = use(math)
local clamped: number = library.clamp(3, 0, 2)
local rgb = math.rgb(255, 0, 128)
local amount: number = provider.round(10.946, 2)
local color: number = rgb[3]
assert(rounded == -2.3)
assert(clamped == 2)
assert(math.abs(color - 128 / 255) < 0.000001)
assert(amount == 10.95)
type Erased = typeof(math.remap)
local function unrelated()
  local math = { lerp = function(v: string): string return v end }
  return math.lerp("shadow")
end
assert(unrelated() == "shadow")
print("game-math-ok")
"""
PROVIDER = "return { math = math, round = math.round }\n"
OVERRIDE = "return math.round(4, 2)\n"
ORDINARY = "local m = math\nreturn m.sin(m.pi)\n"
LOVE_MAIN = """function love.load()
  local lm = love.math
  local color: {number} = lm.rgba(255, 128, 0, 64)
  local rounded: number = lm.round(-2.25, 1)
  assert(rounded == -2.3)
  assert(color[1] == 1 and math.abs(color[4] - 64 / 255) < 0.000001)
  print("love-game-math-ok")
  love.event.quit()
end
"""
LOVE_CONF = """function love.conf(t)
  t.window = false
  t.modules.graphics = false
  t.modules.audio = false
end
"""


def run(command, cwd):
    result = subprocess.run(list(map(str, command)), cwd=cwd, text=True, capture_output=True, timeout=90)
    assert result.returncode == 0, result
    return {"stdout": result.stdout, "stderr": result.stderr}


def create(root, target, sources, tua):
    src = root / "src"
    src.mkdir(parents=True)
    (root / "tua.toml").write_text(f'language = "luau"\nsource = "src"\nout = "build"\ntarget = "{target}"\n')
    for path, text in sources.items():
        (src / path).write_text(text)
    return {name: run([tua, *command], root) for name, command in (
        ("format", ["fmt"]), ("formatCheck", ["fmt", "--check"]), ("check", ["check"]), ("build", ["build"]),
    )}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("tua", "lua51", "luajit", "love", "out"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    tua, lua51, luajit, love, out = (getattr(args, name).resolve() for name in ("tua", "lua51", "luajit", "love", "out"))
    out.mkdir(parents=True, exist_ok=False)
    report = {}
    for target, vm in (("lua51", lua51), ("luajit", luajit)):
        root = out / target
        result = report[target] = create(root, target, {"main.tua": MAIN, "provider.luau": PROVIDER, "override.tua": OVERRIDE, "ordinary.tua": ORDINARY}, tua)
        build = root / "build"
        main_lua = (build / "main.lua").read_text()
        provider_lua = (build / "provider.lua").read_text()
        assert all(f"math.{helper} = math.{helper} or" in main_lua for helper in ("round", "clamp", "rgb")), main_lua
        assert "math.remap =" not in main_lua and "math.lerp =" not in main_lua
        assert "math.round = math.round or" in provider_lua and "math.clamp =" not in provider_lua
        assert " = math." not in (build / "ordinary.lua").read_text() or "or function" not in (build / "ordinary.lua").read_text()
        result["runtime"] = run([vm, "main.lua"], build)
        assert "game-math-ok" in result["runtime"]["stdout"]
        (build / "override-probe.lua").write_text('math.round = function(v, p) return 900 + v + p end\nassert(require("override") == 906)\nprint("override-ok")\n')
        result["override"] = run([vm, "override-probe.lua"], build)
        assert "override-ok" in result["override"]["stdout"]
    root = out / "love"
    result = report["love"] = create(root, "love11-luajit", {"main.tua": LOVE_MAIN, "conf.tua": LOVE_CONF}, tua)
    main_lua = (root / "build/main.lua").read_text()
    assert "love.math.rgba = love.math.rgba or" in main_lua and "love.math.round = love.math.round or" in main_lua
    assert "math.clamp =" not in main_lua and "love.math.clamp =" not in main_lua
    result["runtime"] = run([love, root / "build"], root)
    assert "love-game-math-ok" in result["runtime"]["stdout"]
    path = out / "report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual game math Lua51/LuaJIT/stock LÖVE lowering:", hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
