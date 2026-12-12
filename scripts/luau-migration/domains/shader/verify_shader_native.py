#!/usr/bin/env python3
"""Persistent v2 shader metadata and exact authored source-map controls."""
import argparse
import copy
import ctypes
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "performance"))
from run import Engine
from verify_shader_contract_spike import uniform


def request(sources, entry, definitions, models, edges=(), queries=(), projection="", incomplete=False):
    return {
        "version": 2, "revision": 1, "baseRevision": None, "entry": entry,
        "sourceChanges": {module: {"version": 1, "text": source} for module, source in sources.items()},
        "removedSources": [], "edgeChanges": list(edges), "queries": list(queries),
        "definitions": definitions, "strictness": "strict", "moduleStrictness": {},
        "nativeDomains": ["love"], "domainProjection": projection, "shaderAssets": models,
        "allowIncomplete": incomplete,
    }


def run(engine, requests):
    with engine.session() as handle:
        return [engine.call(handle, value, str(i), []) for i, value in enumerate(requests)]


def check(engine, definitions):
    producer = """local make = love.graphics.newShader
local function load()
    return make("assets/wave.glsl")
end
return { nested = { effect = load() } }
"""
    source = """local assets = require("producer")
local effect = assets.nested.effect
love.graphics.setShader(effect)
effect:send("time", 7)
effect:send("tint", {1, 1})
effect:send("missing", 1)
"""
    models = {
        "assets/wave.glsl": {"id": "wave", "uniforms": [uniform("time", "float"), uniform("tint", "vec4")]},
        "assets/other.glsl": {"id": "other", "uniforms": [uniform("value", "float")]},
    }
    queries = [{"id": "effect", "line": 2, "column": 25, "complete": False}]
    base = request({"main.tua": source, "producer.luau": producer}, "main.tua", definitions, models,
        [{"from": "main.tua", "literal": "producer", "to": "producer.luau"}], queries)
    edited = copy.deepcopy(models)
    edited["assets/wave.glsl"]["uniforms"] = [uniform("time", "bool"), uniform("tint", "vec4"), uniform("missing", "float")]
    unrelated = copy.deepcopy(models)
    unrelated["assets/other.glsl"]["uniforms"] = [uniform("value", "bool")]
    requests = [base]
    for revision, metadata, entry in [(2, None, "main.tua"), (3, edited, "main.tua"),
            (4, models, "main.tua"), (5, unrelated, "main.tua"), (6, None, "producer.luau")]:
        delta = {"version": 2, "revision": revision, "baseRevision": revision - 1, "entry": entry,
            "sourceChanges": {}, "removedSources": [], "edgeChanges": [],
            "queries": queries if entry == "main.tua" else []}
        if metadata is not None:
            delta["shaderAssets"] = metadata
        requests.append(delta)
    cold, warm, overlay, restored, ordinary, constructor = rows = run(engine, requests)
    assert all(row["status"] == "checked" for row in rows), rows
    assert cold["queries"][0]["type"] == "Shader", cold
    assert cold["metrics"]["checkedModules"] == ["producer.luau", "main.tua"], cold
    assert {item["code"] for item in cold["diagnostics"]} == {"TL2013", "TL2015"}, cold
    assert cold["shaderSends"][0]["assets"] == ["wave"], cold
    assert cold["shaderSends"][0]["span"] == {"start": [3, 12], "end": [3, 18]}, cold
    for row in (warm, ordinary, constructor):
        assert not row["metrics"]["checkedModules"] and not row["metrics"]["frontendRebuilt"], row
    assert overlay["metrics"]["checkedModules"] == cold["metrics"]["checkedModules"], overlay
    assert not overlay["metrics"]["frontendRebuilt"], overlay
    assert all(item["code"] != "TL2013" for item in overlay["diagnostics"]), overlay
    assert any("(bool)" in item["message"] for item in overlay["diagnostics"]), overlay
    assert cold["diagnostics"] == restored["diagnostics"] == ordinary["diagnostics"], rows
    assert constructor["shaderLoaders"][0]["literals"][0]["literal"] == "assets/wave.glsl", constructor
    return {"metadataDelta": rows}


def projection_controls(engine, definitions):
    literal = "extern float intensity;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) { return c * intensity; }\n"
    source = 'local events = signal()\nevents:emit("ready", 1)\nevents:on("ready", function(v) print(v) end)\n'
    source += 'local effect = love.graphics.newShader([[\n' + literal + ']])\neffect:send("intensity", false)\n'
    col = source.splitlines()[3].index("[[")
    site = {"start": [3, col], "end": [6, 2]}
    identity = "@tua-inline/main.tua/3/" + str(col)
    metadata = {identity: {"id": identity, "uniforms": [uniform("intensity", "float")],
        "inlineSite": {"module": "main.tua", "span": site, "literal": literal}}}
    result = run(engine, [request({"main.tua": source}, "main.tua",
        definitions + "\ndeclare function signal(): {}\n", metadata, projection="signals-index")])[0]
    assert result["status"] == "checked" and result["domainProjection"], result
    assert result["shaderLoaders"][0]["assets"] == [identity], result
    assert result["shaderLoaders"][0]["literals"][0]["span"] == site, result
    assert result["shaderSends"][0]["span"] == {"start": [7, 12], "end": [7, 23]}, result
    assert any(item["code"] == "TL2015" and item["span"] == {"start": [7, 25], "end": [7, 30]}
        for item in result["diagnostics"]), result

    source = 'local effect = love.graphics.newShader("assets/wave.glsl")\neffect:send("ti'
    metadata = {"assets/wave.glsl": {"id": "wave", "uniforms": [uniform("time", "float")]}}
    recovery = run(engine, [request({"main.tua": source}, "main.tua", definitions, metadata, incomplete=True)])[0]
    assert recovery["status"] == "checked", recovery
    assert recovery["shaderSends"][0] == {"assets": ["wave"], "color": False,
        "name": None, "span": {"start": [1, 12], "end": [1, 15]}}, recovery
    return {"inlineProjection": result, "incomplete": recovery}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    engine = Engine(args.library, False)
    library = ctypes.CDLL(str(args.library.resolve()))
    engine.analyze = Engine.bind(library, "tua_luau_session_apply",
        [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p], ctypes.c_void_p)
    definitions = args.definitions.read_text()
    report = check(engine, definitions)
    report.update(projection_controls(engine, definitions))
    path = args.out / "report.json"
    path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print("PASS integrated v2 shader metadata, source maps and incomplete recovery")
    for item in (args.library, args.definitions, path):
        print(hashlib.sha256(item.read_bytes()).hexdigest(), item)


if __name__ == "__main__":
    main()
