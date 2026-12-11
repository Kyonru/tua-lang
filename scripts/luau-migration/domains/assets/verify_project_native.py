#!/usr/bin/env python3
"""Actual bounded asset project candidate checks, disconnected and alias facts."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial

QUERY = {"id": "assets", "line": 0, "column": 0, "complete": False, "operation": "asset-project"}
SHADER_ID = "/fixture/src/assets/effect.glsl"
SHADERS = {
    "assets/effect.glsl": {"id": SHADER_ID,
        "uniforms": [{"name": "intensity", "glslType": "float", "arraySuffix": "", "arrayLen": None, "read": True}]}
}
SOURCES = {
    "main.tua": "return 1\n",
    "factory.luau": "return image\n",
    "alias.luau": 'return require("factory")\n',
    "disconnected.tua": 'local load = require("alias")\nreturn load(("assets/a.png"))\n',
    "shader.luau": 'local make = love.graphics.newShader\nreturn make(("assets/effect.glsl"))\n',
    "sprite.tua": '''return spriteSheet {
  image = "assets/sprite.png",
  frame = { width = 8, height = 8 },
  animations = { idle = { column = 0, fps = 8 } },
}
''',
    "ordinary.lua": 'return love.audio.newSource(("assets/sound.wav"), ("stream"))\n',
    "type-only.luau": 'type T = typeof(image("assets/erased.png"))\nreturn 1\n',
    "shadow.luau": 'local function image(path: string) return path end\nreturn image("assets/fake.png")\n',
    "unrelated.luau": "return { number = 7 }\n",
}
EDGES = [
    {"from": "alias.luau", "literal": "factory", "to": "factory.luau"},
    {"from": "disconnected.tua", "literal": "alias", "to": "alias.luau"},
]


def request(sources, edges, definitions, queries):
    value = initial(sources, "main.tua", queries, definitions=definitions, edges=edges)
    value["nativeDomains"] = ["game", "love"]
    value["shaderAssets"] = SHADERS
    return value


def next_request(revision, base, queries):
    value = delta(revision, base)
    value.update({"entry": "main.tua", "queries": queries, "allowIncomplete": True})
    return value


def checked(response):
    assert response["status"] == "checked" and not response["diagnostics"], response
    return response


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--append-contract", action="store_true")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    definitions = args.definitions.read_text()
    if args.append_contract:
        definitions += "\n" + (ROOT / "vendor/runtime/tuaspritesheet.contract.d.luau").read_text()
    report = {}
    with Session(args.library) as session:
        cold = report["ordinaryCold"] = checked(session(request(SOURCES, EDGES, definitions, [])))
        assert cold["metrics"]["checkedModules"] == ["main.tua"] and not cold["assetProjectComplete"], cold
        assert not cold["assetProjectLoaders"] and not cold["shaderProjectLoaders"], cold
        project = next_request(1, 1, [QUERY])
        first = report["project"] = checked(session(project))
        assert first["assetProjectComplete"] and first["assetProjectCoverageComplete"], first
        targets = set(first["metrics"]["assetProjectModules"])
        assert targets == {"factory.luau", "alias.luau", "disconnected.tua", "shader.luau", "sprite.tua", "ordinary.lua", "type-only.luau"}, targets
        assert set(first["metrics"]["checkedModules"]) == targets, first
        assert set(first["assetProjectLoaders"]) == {"disconnected.tua", "sprite.tua", "ordinary.lua"}, first
        assert first["assetProjectLoaders"]["disconnected.tua"][0]["literal"] == "assets/a.png"
        assert first["assetProjectLoaders"]["ordinary.lua"][0]["kind"] == "music"
        assert first["assetProjectLoaders"]["sprite.tua"][0]["literal"] == "assets/sprite.png"
        assert first["shaderProjectLoaders"]["shader.luau"][0]["assets"] == [SHADER_ID]
        warm = report["warm"] = checked(session(project))
        assert not warm["metrics"]["checkedModules"] and warm["assetProjectComplete"]
        assert warm["assetProjectLoaders"] == first["assetProjectLoaders"]
        assert warm["shaderProjectLoaders"] == first["shaderProjectLoaders"]

        changed = next_request(2, 1, [QUERY])
        changed["sourceChanges"] = {"factory.luau": {"version": 40, "text": "return function(path: string) return path end\n"}}
        edited = report["providerShadow"] = checked(session(changed))
        assert edited["assetProjectComplete"] and "disconnected.tua" not in edited["assetProjectLoaders"]
        assert "disconnected.tua" not in edited["metrics"]["assetProjectModules"]
        restored = next_request(3, 2, [QUERY])
        restored["sourceChanges"] = {"factory.luau": {"version": 41, "text": SOURCES["factory.luau"]}}
        restored = report["providerRestored"] = checked(session(restored))
        assert set(restored["metrics"]["checkedModules"]) == {"factory.luau", "alias.luau", "disconnected.tua"}
        assert restored["assetProjectLoaders"] == first["assetProjectLoaders"]

        shader = next_request(4, 3, [QUERY])
        shader["sourceChanges"] = {"shader.luau": {"version": 50, "text": SOURCES["shader.luau"].replace("assets/effect.glsl", "assets/other.glsl")}}
        shader["shaderAssets"] = {**SHADERS, "assets/other.glsl": {"id": "/fixture/src/assets/other.glsl", "uniforms": []}}
        shader = report["disconnectedShaderOverlay"] = checked(session(shader))
        assert shader["metrics"]["checkedModules"] == ["shader.luau"], shader
        assert shader["shaderProjectLoaders"]["shader.luau"][0]["assets"] == ["/fixture/src/assets/other.glsl"]

        interface = next_request(5, 4, [QUERY])
        interface["sourceChanges"] = {"unqualified.lua": {"version": 60, "role": "luacats-interface", "text": "return {}\n"}}
        coverage = report["projectedLuaCoverage"] = checked(session(interface))
        assert coverage["assetProjectComplete"] and not coverage["assetProjectCoverageComplete"]

    large = {"main.tua": "return 1\n", **{
        f"asset{i:03}.luau": f'return image("assets/{i:03}.png")\n' for i in range(80)}}
    with Session(args.library) as session:
        first = report["chunk1"] = checked(session(request(large, [], definitions, [QUERY])))
        assert not first["assetProjectComplete"] and len(first["assetProjectLoaders"]) == 64, first
        second = report["chunk2"] = checked(session(next_request(1, 1, [QUERY])))
        assert second["assetProjectComplete"] and second["assetProjectCoverageComplete"]
        assert len(second["assetProjectLoaders"]) == 80 and len(second["metrics"]["checkedModules"]) == 16
        warm = report["chunkWarm"] = checked(session(next_request(1, 1, [QUERY])))
        assert not warm["metrics"]["checkedModules"] and warm["assetProjectLoaders"] == second["assetProjectLoaders"]

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual asset candidate closure, bounded chunks, warm/overlay/coverage:", hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
