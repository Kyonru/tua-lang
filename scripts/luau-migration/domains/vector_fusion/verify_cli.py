#!/usr/bin/env python3
"""Actual adopted Vec2 source-backed build, runtime, maps and custom override."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from verify_native import SOURCE, PROVIDER, SHADOW, FACTORY_SHADOW
from verify_adapter import COMPOSED, CONTINUE, ECS_VECTOR

IMPORTED = """local api = require("./provider")
local result = api.p + api.v * 2
assert(result.x == 7 and result.y == 10)
print("imported-vector-ok")
"""
LEGACY = """local vec2 = require("brinevector")
---@type Vec2
local p = vec2(2, 3)
---@type Vec2
local v = vec2(4, 5)
return { p = p, v = v }
"""
LEGACY_IMPORTED = """local api = require("./legacy")
local result = api.p + api.v * 2
assert(result.x == 10 and result.y == 13)
print("luacats-vector-ok")
"""
FACTORY_ONLY = """local result = vec2(1, 2) + vec2(3, 4)
assert(result.x == 4 and result.y == 6)
print("factory-only-ok")
"""
CUSTOM_RUNTIME = """local mt = {}
local function vector(x, y)
  return setmetatable({ x = x, y = y }, mt)
end
function mt.__add(a, b)
  return vector(a.x + b.x + 100, a.y + b.y)
end
return vector
"""
CUSTOM = """local p = vec2(1, 2)
local q = vec2(3, 4)
local result = p + q
assert(result.x == 104 and result.y == 6)
print("custom-vector-ok")
"""


def run(command, cwd):
    result = subprocess.run(list(map(str, command)), cwd=cwd, text=True, capture_output=True, timeout=90)
    assert result.returncode == 0, result
    return {"stdout": result.stdout, "stderr": result.stderr}


def project(root, tua, sources):
    source = root / "src"
    source.mkdir(parents=True)
    (root / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\nemit_maps = true\n\n[ecs]\nenabled = true\n')
    for name, content in sources.items():
        (source / name).write_text(content)
    return {name: run([tua, *args], root) for name, args in (
        ("format", ["fmt"]), ("formatCheck", ["fmt", "--check"]), ("check", ["check"]), ("build", ["build"]),
    )}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("tua", "lua51", "luajit", "out"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    tua, lua51, luajit, out = (getattr(args, name).resolve() for name in ("tua", "lua51", "luajit", "out"))
    out.mkdir(parents=True, exist_ok=False)
    report = {}
    root = out / "stock"
    report["stock"] = project(root, tua, {"main.tua": SOURCE, "compound.luau": COMPOSED, "continue.tua": CONTINUE,
        "provider.luau": PROVIDER, "imported.tua": IMPORTED, "legacy.lua": LEGACY,
        "legacy_imported.luau": LEGACY_IMPORTED, "shadow.luau": SHADOW, "factory.tua": FACTORY_SHADOW, "factory_only.luau": FACTORY_ONLY, "ecs_vector.tua": ECS_VECTOR})
    build = root / "build"
    for name in ("main", "compound", "continue", "imported", "legacy_imported", "factory_only", "ecs_vector"):
        emitted = (build / f"{name}.lua").read_text()
        assert "__tua_vecfusion_ctor_" in emitted and "+=" not in emitted, emitted
        assert emitted.count('require("brinevector")') == 1, emitted
        if name == "factory_only":
            assert "local vec2 =" not in emitted, emitted
        source_map = json.loads((build / f"{name}.lua.map.json").read_text())
        actual_fusion_lines = [line for line, text in enumerate(emitted.splitlines(), 1)
            if "__tua_vecfusion_ctor_" in text and "require(\"brinevector\")" not in text]
        assert actual_fusion_lines
        assert set(actual_fusion_lines) <= {mapping["generatedLine"] for mapping in source_map["lineMappings"]}, source_map
        report["stock"][f"{name}.sourceMap"] = source_map
        for vm in (lua51, luajit):
            result = report["stock"][f"{name}.{vm.name}"] = run([vm, f"{name}.lua"], build)
            assert "ok" in result["stdout"], result
    assert "__tua_vecfusion_" not in (build / "shadow.lua").read_text()
    assert "__tua_vecfusion_" not in (build / "factory.lua").read_text()
    assert "brinevector" not in (build / "shadow.lua").read_text()
    factory = build / "factory-probe.lua"
    factory.write_text('local result = require("factory")\nassert(result.x == 6 and result.y == 6)\nprint("factory-override-ok")\n')
    for vm in (lua51, luajit):
        report["stock"][f"factory.{vm.name}"] = run([vm, factory.name], build)
    custom = out / "custom"
    report["custom"] = project(custom, tua, {"main.tua": CUSTOM, "brinevector.lua": CUSTOM_RUNTIME})
    custom_build = custom / "build"
    assert "__tua_vecfusion_" not in (custom_build / "main.lua").read_text()
    assert (custom_build / "brinevector.lua").read_text() == CUSTOM_RUNTIME
    for vm in (lua51, luajit):
        result = report["custom"][vm.name] = run([vm, "main.lua"], custom_build)
        assert "custom-vector-ok" in result["stdout"]
    path = out / "report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual adopted Vec2 lowering, maps, imported vectors and custom override:", hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
