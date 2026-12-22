#!/usr/bin/env python3
"""Exact-pinned native game math type/provenance proof, no project execution."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
PINS = json.loads((ROOT / "scripts/luau-migration/analyzer/pins.json").read_text())
# Mirrors the ordinary generated catalog alias; production generation uses
# the authoritative existing GameMathHelper catalog, not this test string.
ALIAS = """
export type __TuaGameMath = {
    tau: number,
    clamp: (value: number, minimum: number, maximum: number) -> number,
    lerp: (from: number, to: number, amount: number) -> number,
    inverseLerp: (from: number, to: number, value: number) -> number,
    remap: (value: number, inputMinimum: number, inputMaximum: number, outputMinimum: number, outputMaximum: number) -> number,
    sign: (value: number) -> number,
    round: (value: number, places: number?) -> number,
    smoothstep: (edge0: number, edge1: number, value: number) -> number,
    damp: (current: number, target: number, rate: number, dt: number) -> number,
    rgb: (red: number, green: number, blue: number) -> {number},
    rgba: (red: number, green: number, blue: number, alpha: number) -> {number},
    hsvToRgb: (hue: number, saturation: number, value: number) -> (number, number, number),
    rgbToHsv: (red: number, green: number, blue: number) -> (number, number, number),
}
"""
SOURCE = """local tau: number = math.tau
local m = math
local rounded: number = m.round(-2.25, 1)
local f = m["clamp"]
local limited: number = f(3, 0, 2)
local l = love.math
local color = l.rgb(255, 0, 128)
local component: number = color[3]
local alpha: number = l["rgba"](1, 2, 3, 4)[4]
type Erased = typeof(math.remap)
local ordinary: number = math.sin(tau)
do
    local math = { round = function(value: string): string return value end }
    local shadow: string = math.round("shadow")
end
math.round = function(value: number, places: number?): number
    return value + (places or 0)
end
math.tau += 1
return rounded, limited, component, alpha, ordinary
"""
PROVIDER = "return { stock = math, love = love.math, own = { round = math.round } }\n"
IMPORTED = """local api = require("provider")
local number: number = api.stock.round(3.12, 1)
local tau: number = api.stock.tau
local color: {number} = api.love.rgba(1, 2, 3, 4)
local alias: number = api.own.round(2.3, 1)
return number, tau, color, alias
"""
NEGATIVE = """local bad1 = math.round("no", 2)
local bad2 = love.math.round(2, "no")
local bad3 = math.clamp(3, 0)
local bad4: string = math.tau
local bad5: string = love.math.rgb(1, 2, 3)[1]
local unrelated = math.unavailableFeature(1)
"""


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def text(source, span):
    lines = source.encode().splitlines(keepends=True)
    def offset(pos):
        return sum(len(line) for line in lines[:pos[0]]) + pos[1]
    return source.encode()[offset(span["start"]):offset(span["end"])].decode()


def keys(facts):
    return [(fact["namespace"], fact["name"]) for fact in facts]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("luau", "luau-lsp", "native-libs", "context", "definitions", "output"):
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
    defs = out / "host.d.luau"
    definitions = args.definitions.read_text()
    defs.write_text(definitions if "export type __TuaGameMath" in definitions else definitions + ALIAS)
    process = subprocess.Popen([str(binary), str(defs)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    report = {"native": {archive.name: sha(archive) for archive in archives}, "definitions": sha(defs), "cases": {}}

    def check(name, source, provider=None, valid=True):
        request = {"entry": "main.tua", "sources": {"main.tua": source, "unrelated.luau": "return 1"}, "edges": []}
        if provider is not None:
            request["sources"]["provider.luau"] = provider
            request["edges"] = [{"from": "main.tua", "literal": "provider", "to": "provider.luau"}]
        process.stdin.write(json.dumps(request) + "\n")
        process.stdin.flush()
        result = json.loads(process.stdout.readline())
        report["cases"][name] = {"request": request, "result": result}
        assert "error" not in result, result
        assert bool(result["diagnostics"]) != valid, result
        return result

    try:
        cold = check("cold", SOURCE)
        assert cold["checked"] == ["main.tua"]
        facts = cold["uses"]["main.tua"]
        assert keys(facts) == [("math", "tau"), ("math", "round"), ("math", "clamp"), ("love.math", "rgb"), ("love.math", "rgba"), ("math", "tau")], facts
        assert [text(SOURCE, fact["span"]) for fact in facts] == ["tau", "round", '"clamp"', "rgb", '"rgba"', "tau"]
        warm = check("warm", SOURCE)
        assert not warm["checked"] and warm["uses"] == cold["uses"]
        imported = check("imported", IMPORTED, PROVIDER)
        assert set(imported["checked"]) == {"main.tua", "provider.luau"}
        assert keys(imported["uses"]["main.tua"]) == [("math", "round"), ("math", "tau"), ("love.math", "rgba")], imported
        assert keys(imported["uses"]["provider.luau"]) == [("math", "round")]
        exposure_sources = {
            "localExposure": ('local m: {round: (number, number?) -> number} = math\nreturn m.round(2.31, 1)\n', ("math", "round"), "math"),
            "argumentExposure": ('local function f(m: {round: (number, number?) -> number}) return m.round(2.31, 1) end\nreturn f(math)\n', ("math", "round"), "math"),
            "loveExposure": ('local m: {rgb: (number, number, number) -> {number}} = love.math\nreturn m.rgb(1, 2, 3)\n', ("love.math", "rgb"), "love.math"),
            "returnCast": ('return math :: {round: (number, number?) -> number}\n', ("math", "round"), "math"),
        }
        for label, (source, expected, spelling) in exposure_sources.items():
            facts = check(label, source)["uses"]["main.tua"]
            assert keys(facts) == [expected] and text(source, facts[0]["span"]) == spelling, facts
        for label, source in {
            "unusedAlias": "local m = math\nreturn 1\n",
            "ordinarySubset": "local m: {sin: (number) -> number} = math\nreturn m.sin(1)\n",
            "shadowExposure": "local math = { round = function(v: number, p: number?) return v end }\nlocal m: {round: (number, number?) -> number} = math\nreturn m.round(3, 1)\n",
            "overrideOnly": "math.round = function(v: number, p: number?): number return v end\nreturn 1\n",
            "reassignedAlias": "local m = math\nm = {round = function(v: number, p: number?) return v end} :: any\nreturn m.round(3, 1)\n",
        }.items():
            assert not check(label, source)["uses"]["main.tua"], label
        negative = check("negative", NEGATIVE, valid=False)
        assert len({diag["span"]["start"][0] for diag in negative["diagnostics"]}) == 6
        ordinary = check("ordinary", "return math.cos(1), math.pi\n")
        assert not ordinary["uses"]["main.tua"]
        restored = check("restore", SOURCE)
        assert restored["uses"] == cold["uses"]
    finally:
        process.stdin.close()
        assert process.wait() == 0
        path = out / "report.json"
        path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS exact upstream game math signatures and actual property provenance:", sha(path))


if __name__ == "__main__":
    main()
