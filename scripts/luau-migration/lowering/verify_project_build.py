#!/usr/bin/env python3
"""Exercise adopted build/check outputs on the actual CLI and both Lua targets."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


MAIN = """--!strict
type Only = typeof(require("./types"))
local first = require("./stats")
local second = require("@game/stats")
local third = if first.score > 0 then require("./stats") else require("./never")
assert(first == second and second == third)

local total = 0
for _, value in ipairs({ 1, 2, 3, 4 }) do
  if value == 2 then
    continue
  end
  total += value
end
local value: number = first.score :: number
local point = vec2(3, 4)
local state = store({ score = value })
local bus = signal()
bus:on("changed", function(payload)
  local numeric: number = payload
  assert(numeric == value)
end)
bus:emit("changed", value)
local selected = if false then nil elseif value > 0 then false else true
assert(selected == false)
local native = require("./legacy")
assert(native.number() == 7)
assert(total == 8)
print(`score={state:get().score} point={point.x} total={total}`)
"""

STATS = """--!strict
return { score = 7 }
"""

PLAIN = """local M = {}
function M.number()
  return 7
end
return M
"""


def run(argv, root, success=True):
    environment = dict(os.environ)
    for name in ("TUA_LUAU_MIGRATION_SPIKE", "TUA_LUAU_SPIKE_DOMAIN", "LUA_PATH", "LUA_CPATH"):
        environment.pop(name, None)
    result = subprocess.run([str(arg) for arg in argv], cwd=root, env=environment,
                            capture_output=True, text=True, timeout=60)
    assert (result.returncode == 0) == success, {
        "args": [str(arg) for arg in argv], "status": result.returncode,
        "stdout": result.stdout, "stderr": result.stderr,
    }
    return {"stdout": result.stdout, "stderr": result.stderr, "status": result.returncode}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_config(root, out="build"):
    (root / "tua.toml").write_text(
        'language = "luau"\nsource = "src"\n'
        f'out = "{out}"\nmain = "main.luau"\n'
        'target = "luajit"\nemit_maps = true\n'
    )


def verify(binary, lua51, luajit, root):
    write_config(root)
    src = root / "src"
    src.mkdir()
    out = root / "build"
    main = src / "main.luau"
    main.write_text(MAIN)
    (src / "stats.tua").write_text(STATS)
    (src / "never.luau").write_text('error("unused branch")\nreturn { score = 0 }\n')
    (src / "types.d.luau").write_text("export type Record = { score: number }\nreturn {}\n")
    (src / "legacy.lua").write_text(PLAIN)
    (root / ".luaurc").write_text(json.dumps({"languageMode": "strict", "aliases": {"game": "src"}}))
    result = {"check": run([binary, "check"], root)}
    result["build"] = run([binary, "build", "--no-cache"], root)
    assert (out / "legacy.lua").read_bytes() == (src / "legacy.lua").read_bytes()
    assert not (out / "types.d.lua").exists()
    assert not (out / ".luaurc").exists()
    lua = out / "main.lua"
    emitted = lua.read_text()
    assert "./stats" not in emitted and "@game/stats" not in emitted and "./types" not in emitted
    assert 'require("stats")' in emitted and 'require("brinevector")' in emitted
    assert 'require("tuastore")' in emitted and 'require("tuasignal")' in emitted
    assert not (out / "tuaecs.lua").exists(), "unused helper emitted"
    result["runtime"] = {}
    for name, vm in [("lua51", lua51), ("luajit", luajit)]:
        result["runtime"][name] = run([vm, "main.lua"], out)
        assert result["runtime"][name]["stdout"].strip() == "score=7 point=3 total=8"
    result["artifacts"] = {str(path.relative_to(out)): digest(path)
                           for path in out.rglob("*") if path.is_file()}
    original_output = lua.read_bytes()
    result["repeat"] = run([binary, "build", "--no-cache"], root)
    assert lua.read_bytes() == original_output
    for path in out.rglob("*"):
        if path.is_file():
            assert result["artifacts"][str(path.relative_to(out))] == digest(path), path

    # Optional LuaCATS is a source-backed comment projection, not a
    # second language checker or an extra runtime type import.
    config = root / "tua.toml"
    config.write_text(config.read_text() + '\n[emit]\nannotation_mode = "luacats"\n')
    result["annotatedBuild"] = run([binary, "build", "--no-cache"], root)
    annotated = lua.read_text()
    assert "---@type number" in annotated
    assert "-- Luau type alias: type Only = typeof(require(" in annotated
    result["annotatedRuntime"] = {}
    for name, vm in [("lua51", lua51), ("luajit", luajit)]:
        result["annotatedRuntime"][name] = run([vm, "main.lua"], out)
        assert result["annotatedRuntime"][name]["stdout"] == result["runtime"][name]["stdout"]
    write_config(root)
    result["plainRestore"] = run([binary, "build", "--no-cache"], root)
    assert lua.read_bytes() == original_output

    # Hard target errors cannot emit invalid Lua even in nocheck/emit-on-error.
    target_failures = {
        "unsupported_alias": '--!nocheck\nlocal lib = table\nlib.clone({})\n',
        "conditional_alias": '--!nocheck\nlocal lib = table\nif flag then lib = {} end\nlib.clone({})\n',
        "generalized_iteration": '--!nocheck\nlocal t = {1, 2}\nfor _, v in t do\n  print(v)\nend\n',
        "floor_zero": '--!nocheck\nreturn 1 // 0\n',
        "native_module_missing": '--!nocheck\nreturn require("utf8")\n',
    }
    result["targetFailures"] = {}
    for name, source in target_failures.items():
        main.write_text(source)
        result["targetFailures"][name] = {
            "check": run([binary, "check"], root, False),
            "build": run([binary, "build", "--emit-on-error", "--no-cache"], root, False),
        }
        assert lua.read_bytes() == original_output, name
    main.write_text(MAIN)
    (src / "stats.luau").write_text(STATS)
    result["collision"] = run([binary, "build", "--emit-on-error", "--no-cache"], root, False)
    assert lua.read_bytes() == original_output
    (src / "stats.luau").unlink()

    # In-place output ownership excludes only recorded unchanged generated
    # files and leaves ordinary authored Lua byte-identical.
    write_config(root, "src")
    result["inPlace"] = run([binary, "build", "--no-cache"], root)
    assert (src / "legacy.lua").read_text() == PLAIN
    result["inPlaceRepeat"] = run([binary, "build", "--no-cache"], root)
    generated = src / "main.lua"
    generated.write_text("-- user-edited generated output\n")
    result["editedOutput"] = run([binary, "build", "--emit-on-error", "--no-cache"], root, False)
    assert generated.read_text() == "-- user-edited generated output\n"
    return result


def verify_native_host(binary, luajit, root):
    root.mkdir()
    write_config(root)
    src = root / "src"
    src.mkdir()
    main = src / "main.luau"
    main.write_text("""--!strict
local Bit = require("bit")
local new = require("table.new")
local clear = require("table.clear")
local Buffer = require("string.buffer")
local Ffi = require("ffi")
local values = new(2, 0)
values[1] = Bit.bor(1, 2)
local value: number = values[1]
local buffer = Buffer.new()
local first, second = buffer:put("abc"):get(1, 2)
assert(first == "a" and second == "bc")
assert(Ffi.sizeof("int") == 4)
clear(values)
assert(value == 3)
print("native-host-ok")
""")
    result = {"check": run([binary, "check"], root),
              "build": run([binary, "build", "--no-cache"], root)}
    out = root / "build"
    assert sorted(path.name for path in out.iterdir()) == [
        ".tua-build-manifest.json", "main.lua", "main.lua.map", "main.lua.map.json"]
    result["runtime"] = run([luajit, "main.lua"], out)
    assert result["runtime"]["stdout"].strip() == "native-host-ok"
    collision = src / "bit.tua"
    collision.write_text("return { bor = function() return 0 end }\n")
    result["nativeCollision"] = run([binary, "check"], root, False)
    assert "stock runtime key" in result["nativeCollision"]["stderr"]
    collision.unlink()
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--lua51", type=Path, required=True)
    parser.add_argument("--luajit", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="adopted-build-", dir=args.out) as temporary:
        root = Path(temporary)
        report = verify(args.tua.resolve(), args.lua51.resolve(), args.luajit.resolve(), root)
        report["nativeHost"] = verify_native_host(args.tua.resolve(), args.luajit.resolve(), root / "native-host")
    path = args.out / "project-build.json"
    path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print(f"PASS {path} SHA256={digest(path)}")


if __name__ == "__main__":
    main()
