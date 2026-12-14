#!/usr/bin/env python3
"""Verify actual pinned LÖVE nominal Shader type identities and metadata invalidation.

The fixture writes known GLSL metadata; this is not claimed to qualify GLSL
extraction. Production must reuse the existing Rust GLSL/include model.
"""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
EVIDENCE = ROOT / "internal/luau-migration-evidence"
PIN = "54a2ea00831df4c791e6cfc896a98da75d1ae126"
LSP_PIN = "cfa5c378c6370f0eca852910e6fbdf8e4d8921c6"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def uniform(name, kind, length=None, read=True):
    return {"name": name, "glslType": kind, "arrayLen": length,
        "arraySuffix": "" if length is None else f"[{length}]", "read": read}


def request(source, models, producer=None):
    sources = {"main.tua": source, "unrelated.tua": "return 1\n"}
    edges = []
    if producer is not None:
        sources["producer.luau"] = producer
        edges.append({"from": "main.tua", "literal": "producer", "to": "producer.luau"})
    return {"entry": "main.tua", "sources": sources, "edges": edges, "shaderAssets": models, "queries": []}


def query(source, label, marker, offset=0, complete=False):
    before = source[:source.index(marker) + offset]
    return {"id": label, "line": before.count("\n"), "column": len(before.rsplit("\n", 1)[-1].encode()), "complete": complete}


def run(binary, defs, requests):
    process = subprocess.run([binary, defs], input="".join(json.dumps(r) + "\n" for r in requests),
        capture_output=True, text=True, timeout=90, check=True)
    results = [json.loads(row) for row in process.stdout.splitlines()]
    assert len(results) == len(requests), process
    return results


def checked_types(row, expected, shader_id):
    actual = {item["id"]: item for item in row["queries"]}
    for label, ty in expected.items():
        assert actual[label]["type"] == ty, row
    assert actual["effect"]["assets"] == shader_id, row


def verify(binary, defs):
    report = {}
    models = {
        "assets/wave.glsl": {"id": "wave.glsl", "uniforms": [
            uniform("time", "float"), uniform("tint", "vec4"), uniform("lights", "vec4", 2),
            uniform("matrix", "mat2"), uniform("unread", "bool", read=False),
        ]},
        "assets/other.glsl": {"id": "other.glsl", "uniforms": [uniform("time", "bool")]},
    }
    producer = """local new = love.graphics.newShader
local function load()
    return new("assets/wave.glsl")
end
return { nested = { effect = load() } }
"""
    main = """local assets = require("producer")
local effect = assets.nested.effect
love.graphics.setShader(effect)
effect:send("time", 1)
effect:send("tint", {1, 1, 1, 1})
effect:send("missing", 1)
effect:send("time", true)
effect:send("tint", {1, 2})
effect:sendColor("time", {1, 1, 1})
effect:sendColor("tint", {1, 1, 1, 1})
effect:send("lights", {1, 2, 3, 4}, {1, 2, 3, 4}, {1})
effect:send("lights", {1, 2, 3, 4}, {1})
effect:send("matrix", "row", {{1, 0}, {0, 1}})
effect:send("matrix", {1, 0, 0})
effect:send("unread", true)
effect:hasUniform("optional")
"""
    req = request(main, models, producer)
    req["queries"] = [
        query(main, "effect", "setShader(effect)", len("setShader(e")),
        query(main, "members", 'effect:send("time"', len("effect:"), True),
    ]
    overlay = copy.deepcopy(req)
    overlay["shaderAssets"]["assets/wave.glsl"]["uniforms"] = [
        uniform("time", "bool"), uniform("tint", "vec4"), uniform("missing", "float"),
        *models["assets/wave.glsl"]["uniforms"][2:],
    ]
    unrelated_asset = copy.deepcopy(req)
    unrelated_asset["shaderAssets"]["assets/other.glsl"]["uniforms"] = [uniform("time", "float")]
    unrelated_source = copy.deepcopy(req)
    unrelated_source["sources"]["unrelated.tua"] = "return 2\n"
    rows = report["nominal_overlay"] = run(binary, defs, [req, req, overlay, req, unrelated_asset, unrelated_source])
    initial, warm, edited, restored, isolated_asset, isolated_source = rows
    checked_types(initial, {"effect": "Shader"}, ["wave.glsl"])
    assert {"send", "sendColor", "release", "typeOf"} <= set(initial["queries"][1]["members"]), initial
    assert initial["checkedModules"] == ["producer.luau", "main.tua"] and initial["newHandles"] == 1, initial
    assert len(initial["diagnostics"]) == 7, initial
    assert {error["code"] for error in initial["diagnostics"]} == {"TL2013", "TL2014", "TL2015"}, initial
    assert all(error["module"] == "main.tua" for error in initial["diagnostics"]), initial
    assert any(error["span"] == {"start": [5, 12], "end": [5, 21]} and error["code"] == "TL2013"
        for error in initial["diagnostics"]), initial
    for row in (warm, isolated_asset, isolated_source):
        assert row["diagnostics"] == initial["diagnostics"] and not row["checkedModules"] and row["newHandles"] == 0, row
    assert edited["checkedModules"] == initial["checkedModules"] and edited["newHandles"] == 0, edited
    assert all(error["code"] != "TL2013" for error in edited["diagnostics"]), edited
    assert any(error["span"] == {"start": [3, 20], "end": [3, 21]} and "bool" in error["message"]
        for error in edited["diagnostics"]), edited
    assert restored["diagnostics"] == initial["diagnostics"] and restored["newHandles"] == 0, restored

    separate = """local wave = love.graphics.newShader("assets/wave.glsl")
local other = love.graphics.newShader("assets/other.glsl")
wave:send("time", 5)
other:send("time", true)
other:send("time", 5)
wave:send("time", false)
local combined = love.graphics.newShader("assets/wave.glsl", "assets/vertex.glsl")
combined:send("vertexOnly", 5)
combined:send("time", 5)
"""
    two = copy.deepcopy(models)
    two["assets/vertex.glsl"] = {"id": "vertex.glsl", "uniforms": [uniform("vertexOnly", "float")]}
    both = report["separate_and_combined"] = run(binary, defs, [request(separate, two)])
    assert len(both[0]["diagnostics"]) == 2 and both[0]["retainedHandles"] == 3, both
    assert both[0]["sends"][-1]["assets"] == ["wave.glsl", "vertex.glsl"], both

    missed = """local shader = love.graphics.newShader("assets/new.glsl")
shader:send("time", false)
"""
    add = copy.deepcopy(models)
    add["assets/new.glsl"] = {"id": "new.glsl", "uniforms": [uniform("time", "float")]}
    absent, added, removed = report["asset_create_delete"] = run(binary, defs, [
        request(missed, models), request(missed, add), request(missed, models),
    ])
    assert not absent["sends"] and not absent["diagnostics"], absent
    assert added["checkedModules"] == ["main.tua"] and added["newHandles"] == 1, added
    assert added["diagnostics"][0]["code"] == "TL2015", added
    assert removed["checkedModules"] == ["main.tua"] and not removed["sends"] and not removed["diagnostics"], removed

    shadows = """local love = { graphics = { newShader = function(_path: string)
    return { send = function(_self: any, _name: string, _value: boolean) end }
end } }
local custom = love.graphics.newShader("assets/wave.glsl")
custom:send("missing", true)
"""
    shadowed = report["shadow"] = run(binary, defs, [request(shadows, models)])
    assert not shadowed[0]["diagnostics"] and not shadowed[0]["sends"] and shadowed[0]["retainedHandles"] == 0, shadowed

    patterns = """local effect = love.graphics.newShader("assets/wave.glsl")
for i = 1, 3 do
    effect:send("ray" .. i, {1, 2, 3, 4})
    effect:send(string.format("ray%d", i), {1, 2, 3, 4})
end
local function dynamic(i: number)
    effect:send("ray" .. tostring(i), {1})
    effect:send("absent" .. i, {1, 2, 3, 4})
end
"""
    patterned = copy.deepcopy(models)
    patterned["assets/wave.glsl"]["uniforms"] += [uniform("ray1", "vec4"), uniform("ray2", "vec4")]
    result = report["patterns"] = run(binary, defs, [request(patterns, patterned)])
    errors = result[0]["diagnostics"]
    assert len(errors) == 4, result
    assert sum("ray3" in error["message"] for error in errors) == 2, result
    assert sum("absent" in error["message"] for error in errors) == 1, result
    assert sum(error["code"] == "TL2015" for error in errors) == 1, result
    assert result[0]["sends"][0]["prefix"] == "ray", result

    literal = "extern float time;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) { return c * time; }\n"
    inline = 'local effect = love.graphics.newShader([[\n' + literal + ']])\n' + \
        'local second = love.graphics.newShader([[\n' + literal + ']])\n' + \
        'effect:send("time", 5)\nsecond:send("time", 5)\n'
    inline_models = {}
    for index, (line, marker) in enumerate([(0, "local effect"), (4, "local second")]):
        row = inline.splitlines()[line]
        col = row.index("[[")
        id = f"@tua-inline/main.tua/{line}/{col}"
        inline_models[id] = {"id": id, "uniforms": [uniform("time", "float")],
            "inlineSite": {"module": "main.tua", "span": {"start": [line, col], "end": [line+3, 2]},
                "literal": literal}}
    inline_result = report["distinct_inline_sites"] = run(binary, defs, [request(inline, inline_models)])
    assert not inline_result[0]["diagnostics"], inline_result
    assert inline_result[0]["sends"][0]["assets"] != inline_result[0]["sends"][1]["assets"], inline_result
    assert inline_result[0]["retainedHandles"] == 2, inline_result
    assert len(inline_result[0]["loaders"]) == 2, inline_result
    assert all(loader["literals"][0]["raw"] and loader["literals"][0]["literal"] == literal
        for loader in inline_result[0]["loaders"]), inline_result

    absent_entry = """local effect = love.graphics.newShader("assets/no-entry.glsl")
local other = love.graphics.newShader("assets/no-such-file.glsl")
local unrelated = function(value: string) return value end
unrelated([[extern float fake;]])
"""
    invalid_models = copy.deepcopy(models)
    invalid_models["assets/no-entry.glsl"] = {"id": "no-entry", "uniforms": [uniform("time", "float")],
        "missingEntryPoint": True}
    missing = report["actual_loader_facts"] = run(binary, defs, [request(absent_entry, invalid_models)])
    assert len(missing[0]["loaders"]) == 2 and missing[0]["loaders"][1]["assets"] == [], missing
    assert missing[0]["diagnostics"][0]["code"] == "TL2017", missing

    color = """local effect = love.graphics.newShader("assets/wave.glsl", nil)
effect:sendColor("tint", {1, 1, 1, 1})
effect:sendColor("tint", {1, 1, 1})
effect:sendColor("rgb", {1, 1, 1})
"""
    color_models = copy.deepcopy(models)
    color_models["assets/wave.glsl"]["uniforms"].append(uniform("rgb", "vec3"))
    checked_color = report["stock_color_dimensions"] = run(binary, defs, [request(color, color_models)])
    assert len(checked_color[0]["diagnostics"]) == 1 and checked_color[0]["diagnostics"][0]["code"] == "TL2015", checked_color
    assert checked_color[0]["sends"][0]["assets"] == ["wave.glsl"], checked_color

    invalid = """local first = love.graphics.newShader("assets/wave.glsl", nil)
local second = love.graphics.newShader("assets/wave.glsl", 5)
local third = love.graphics.newShader()
"""
    wrong = report["ordinary_constructor_validation"] = run(binary, defs, [request(invalid, models)])
    assert len(wrong[0]["diagnostics"]) >= 2 and all(item["code"] == "upstream" for item in wrong[0]["diagnostics"]), wrong
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=EVIDENCE / "m5/shader-contract-spike")
    parser.add_argument("--definitions", type=Path, default=EVIDENCE / "m2/project-model/host-generated.d.luau")
    parser.add_argument("--libs", type=Path, default=EVIDENCE / "m2/native-libs/static")
    parser.add_argument("--context", type=Path, default=EVIDENCE / "m2/native-build/context/Analysis/include")
    parser.add_argument("--skip-build", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    binary = args.out / "shader-contract"
    luau = EVIDENCE / "m1/deps" / f"luau-{PIN}"
    json_headers = EVIDENCE / "m1/deps" / f"luau-lsp-{LSP_PIN}" / "extern/json/include"
    archives = [args.libs / f"libLuau.{name}.a" for name in ["Analysis", "Ast", "Config", "Compiler", "VM", "Common"]]
    command = ["c++", "-std=c++17", "-O1", "-frtti", "-Wall", "-Wextra", "-Werror",
        "-Wno-unused-parameter", "-Wno-missing-field-initializers", "-I", str(args.context), "-isystem", str(json_headers)]
    for name in ["Ast", "Analysis", "Common", "Config", "Compiler", "VM"]:
        command += ["-isystem", str(luau / name / "include")]
    command += [str(HERE / "shader_contract_spike.cpp"), *map(str, archives), "-o", str(binary)]
    if not args.skip_build:
        subprocess.run(command, check=True)
    report = {"luauPin": PIN, "luauLspJsonPin": LSP_PIN,
        "binarySha256": sha(binary), "definitionsSha256": sha(args.definitions),
        "archiveSha256": {path.name: sha(path) for path in archives},
        "controls": verify(binary, args.definitions)}
    path = args.out / "report.json"
    path.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n")
    print(f"PASS {len(report['controls'])} shader nominal controls; report SHA-256 {sha(path)}")


if __name__ == "__main__":
    main()
