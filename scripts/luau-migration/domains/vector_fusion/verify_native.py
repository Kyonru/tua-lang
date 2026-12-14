#!/usr/bin/env python3
"""Actual checked Vec2 recipe provenance and stock runtime allocation/order proof."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
PINS = json.loads((ROOT / "scripts/luau-migration/analyzer/pins.json").read_text())
SOURCE = """local p = vec2(1, 2)
local v = vec2(3, 4)
local dt = 2
local result = p + v * dt
assert(result.x == 7 and result.y == 10)
local ctor = vec2
local mixed = ctor(1, 2) + 2 * ctor(3, 4)
assert(mixed.x == 7 and mixed.y == 10)
local trace = {}
local obj = setmetatable({}, {
  __index = function(_, key)
    table.insert(trace, key)
    if key == "late" then p.x = 100 end
    return v
  end,
})
-- The first intermediate pair must be computed before the late getter
-- changes the earlier vector's x component.
local staged = (p + obj.first) + obj.late
assert(staged.x == 7 and staged.y == 10)
assert(p.x == 100 and table.concat(trace, ",") == "first,late")
local target = { [1] = p, [2] = v }
local old = target
local index = 1
local getter = setmetatable({}, {
  __index = function(_, key)
    table.insert(trace, key)
    target = { [1] = v, [2] = p }
    index = 2
    return v
  end,
})
target[index] = target[index] + getter.value
assert(old[1].x == 100 and old[1].y == 2)
assert(target[1].x == 3 and target[2].x == 103 and target[2].y == 6)
assert(table.concat(trace, ",") == "first,late,value")
print("vectors-ok", result.x, staged.x, target[2].x, table.concat(trace, ","))
"""
COMPOUND = """local p = vec2(1, 2)
local v = vec2(3, 4)
local self = { p = p, v = v }
p += v * 2
self.p += self.v * 2
return p, self.p
"""
IMPORTED = """local api = require("provider")
local result = api.p + api.v * 2
return result
"""
PROVIDER = "return { p = vec2(1, 2), v = vec2(3, 4) }\n"
SHADOW = """type Vec2 = {x: number, y: number}
local a: Vec2 = {x = 1, y = 2}
local b: Vec2 = {x = 3, y = 4}
return a.x + b.x
"""
FACTORY_SHADOW = """local Stock = vec2
local function custom(x: number, y: number): Vec2
  return Stock(x + 1, y)
end
local f: typeof(Stock) = custom
return f(1, 2) + f(3, 4)
"""
CONTROLS = {
    "shadow": SHADOW,
    "disguisedFactory": FACTORY_SHADOW,
    "unknownDivision": "local a = vec2(1,2)\nlocal b = vec2(3,4)\nlocal n = 2\nreturn a/n, a/b, a/0\n",
    "comment": "local a = vec2(1,2)\nlocal b = vec2(3,4)\nreturn a + -- interior\n b\n",
    "unknownOperand": "local a = vec2(1,2)\nlocal b: any = vec2(3,4)\nreturn a + b\n",
}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def apply(source, facts):
    raw = source.encode()
    lines = raw.splitlines(keepends=True)
    def offset(pos):
        return sum(len(line) for line in lines[:pos[0]]) + pos[1]
    operations = facts["operations"]
    cursor = 0
    result = bytearray()
    for operation in operations:
        start, end = [offset(operation["span"][key]) for key in ("start", "end")]
        assert cursor <= start < end <= len(raw)
        result += raw[cursor:start]
        for segment in operation["segments"]:
            if "copy" in segment:
                a, b = [offset(segment["copy"][key]) for key in ("start", "end")]
                assert start <= a < b <= end
                result += raw[a:b]
            else:
                a, b = [offset(segment["anchor"][key]) for key in ("start", "end")]
                assert start <= a <= b <= end
                result += segment["text"].encode()
        cursor = end
    result += raw[cursor:]
    prefix = 'local vec2 = require("brinevector")\n'
    if operations:
        prefix += f'local {facts["constructor"]} = vec2\n'
    return prefix.encode() + result


def run_vm(vm, directory, script, instrumented, nojit=False):
    launcher = directory / "verify.lua"
    launcher.write_text(("if jit then jit.off() end\n" if nojit else "") +
        'local vector = require("brinevector")\nprint("mode=" .. type(vector(0, 0)))\n' +
        '_G.__tua_test_alloc_count = 0\nassert(loadfile(arg[1]))()\n' +
        ('print("alloc=" .. _G.__tua_test_alloc_count)\n' if instrumented else ""))
    result = subprocess.run([str(vm), str(launcher), str(script)], cwd=directory, text=True, capture_output=True, timeout=30)
    assert result.returncode == 0 and not result.stderr, result
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("luau", "luau-lsp", "native-libs", "context", "definitions", "lua51", "luajit", "output"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    assert PINS["luau"]["revision"] in args.luau.name
    assert PINS["luau_lsp"]["revision"] in args.luau_lsp.name
    archives = [args.native_libs / f"libLuau.{name}.a" for name in ("Analysis", "Ast", "Config", "Compiler", "VM", "Common")]
    command = ["c++", "-std=c++17", "-O1", "-frtti", "-Wall", "-Wextra", "-Werror",
        "-Wno-unused-parameter", "-Wno-missing-field-initializers", "-I", str(args.context),
        "-isystem", str(args.luau_lsp / "extern/json/include")]
    for name in ("Ast", "Analysis", "Common", "Config", "Compiler", "VM"):
        command += ["-isystem", str(args.luau / name / "include")]
    binary = out / "driver"
    subprocess.run(command + [str(HERE / "verify_native.cpp"), *map(str, archives), "-o", str(binary)], check=True)
    process = subprocess.Popen([str(binary), str(args.definitions)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    report = {"native": {archive.name: sha(archive) for archive in archives}, "definitions": sha(args.definitions), "cases": {}, "runtime": {}}

    def check(name, source, provider=None):
        request = {"entry": "main.tua", "sources": {"main.tua": source, "unrelated.luau": "return 1"}, "edges": []}
        if provider is not None:
            request["sources"]["provider.luau"] = provider
            request["edges"] = [{"from": "main.tua", "literal": "provider", "to": "provider.luau"}]
        process.stdin.write(json.dumps(request) + "\n")
        process.stdin.flush()
        response = json.loads(process.stdout.readline())
        report["cases"][name] = {"request": request, "result": response}
        assert "error" not in response and not response["diagnostics"], response
        return response

    try:
        cold = check("cold", SOURCE)
        facts = cold["fusions"]["main.tua"]
        assert cold["checked"] == ["main.tua"] and len(facts["operations"]) == 4, cold
        warm = check("warm", SOURCE)
        assert not warm["checked"] and warm["fusions"] == cold["fusions"]
        overlay = "-- 🧪 authored\r\n" + SOURCE.replace("local dt = 2", "local dt = 3").replace("\n", "\r\n")
        edited = check("overlay", overlay)
        assert edited["checked"] == ["main.tua"] and len(edited["fusions"]["main.tua"]["operations"]) == 4
        assert edited["fusions"]["main.tua"]["operations"][0]["span"]["start"][0] == facts["operations"][0]["span"]["start"][0] + 1
        restored = check("restore", SOURCE)
        assert restored["fusions"] == cold["fusions"]
        compound = check("compound", COMPOUND)["fusions"]["main.tua"]
        assert len(compound["operations"]) == 2
        compound_output = apply(COMPOUND, compound).decode()
        assert "+=" not in compound_output and "receiver" in compound_output
        imported = check("imported", IMPORTED, PROVIDER)
        assert set(imported["checked"]) == {"main.tua", "provider.luau"}
        assert len(imported["fusions"]["main.tua"]["operations"]) == 1 and not imported["fusions"]["provider.luau"]["operations"]
        for name, source in CONTROLS.items():
            assert not check(name, source)["fusions"]["main.tua"]["operations"], name
    finally:
        process.stdin.close()
        assert process.wait() == 0
        (out / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")

    original = ROOT / "vendor/runtime/brinevector.lua"
    stock = original.read_text()
    instrumented = stock.replace("function Vector.__call(t,x,y)\n", "function Vector.__call(t,x,y)\n    _G.__tua_test_alloc_count = (_G.__tua_test_alloc_count or 0) + 1\n")
    assert instrumented.count("__tua_test_alloc_count =") == 2
    report["runtimeSha256"] = sha(original)
    baseline = b'local vec2 = require("brinevector")\n' + SOURCE.encode()
    fused = apply(SOURCE, facts)
    for name, vm, nojit in (("lua51", args.lua51.resolve(), False), ("luajit", args.luajit.resolve(), False), ("luajit-off", args.luajit.resolve(), True)):
        evidence = report["runtime"][name] = {}
        for label, runtime in (("stock", stock), ("allocationCounter", instrumented)):
            directory = out / name / label
            directory.mkdir(parents=True, exist_ok=True)
            (directory / "brinevector.lua").write_text(runtime)
            first, second = directory / "baseline.lua", directory / "fused.lua"
            first.write_bytes(baseline)
            second.write_bytes(fused)
            a = run_vm(vm, directory, first, label != "stock", nojit)
            b = run_vm(vm, directory, second, label != "stock", nojit)
            evidence[label] = {"baseline": a, "fused": b, "baselineSha256": sha(first), "fusedSha256": sha(second)}
            assert "vectors-ok" in a and "vectors-ok" in b
            if label == "stock":
                assert a == b, (a, b)
            else:
                a_lines, b_lines = a.splitlines(), b.splitlines()
                assert a_lines[:-1] == b_lines[:-1]
                before, after = int(a_lines[-1].split("=")[1]), int(b_lines[-1].split("=")[1])
                assert before - after == 5, (before, after, a, b)
    path = out / "report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual checked Vec2 recipes and stock runtime allocation/order:", sha(path))


if __name__ == "__main__":
    main()
