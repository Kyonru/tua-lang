#!/usr/bin/env python3
"""Bounded, offline Sprite proof against the exact downloaded native Luau."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
PINS = json.loads((ROOT / "scripts/luau-migration/analyzer/pins.json").read_text())
DEP = """local make = spriteSheet
local config = {
  image = "assets/child.png",
  frame = { width = 8, height = 8 },
  animations = {
    blink = { column = 0, row = 0, fps = 8 },
    rest = { column = 1, row = 0, fps = 8 },
  },
}
return make(config)
"""
MAIN = """local Hat = require("hat")
local make = spriteSheet
local sheet = make({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    zeta = {
      column = 0,
      row = 0,
      fps = 8,
      markers = { { frame = 0, name = "step" } },
      onLoop = function(animation, loops)
        local count: number = loops
        animation:pauseAtEnd()
      end,
    },
    alpha = { column = 1, row = 0, fps = 8 },
  },
  children = { hat = { sheet = Hat, initial = "blink" } },
})
local player = sheet:player("zeta")
local broad: SpritePlayer = player
local broadSheet: SpriteSheet = sheet
local animation = sheet.animations.alpha
player.animations.zeta = player.animations.zeta:clone()
player:on("step", function(sprite, marker, animation, frame)
  local event: "step" = marker
  local count: number = frame
  local name: "zeta" | "alpha" = animation
  sprite:play("alpha")
  sprite:child("hat"):play("rest")
end)
local hat = player:child("hat")
hat:play("blink")
local nested = player.children.hat.player
nested:gotoAndStop("rest", 1)
local nestedAnimation = nested.animations.blink
return player
"""
SHAPE = """local sheet = spriteSheet({
  image = 42,
  frame = { height = "wide", unknown = 7 },
  animations = {
    run = { column = 0, fps = "fast", typo = true, onLoop = "explode" },
  },
  invalid = {},
})
return sheet
"""
CONFIG = """{
  image = "x",
  frame = { width = 8, height = 8 },
  animations = { z = { column = 0, fps = 8 }, a = { column = 1, fps = 8 } },
}"""


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def query(source: str, needle: str, identifier: str, offset: int = 0, complete: bool = False) -> dict:
    index = source.index(needle) + offset
    return {
        "id": identifier,
        "line": source.count("\n", 0, index),
        "column": len(source[source.rfind("\n", 0, index) + 1:index].encode()),
        "complete": complete,
    }


def span_text(source: str, span: dict) -> str:
    lines = source.encode().splitlines(keepends=True)
    def offset(position: list[int]) -> int:
        return sum(len(line) for line in lines[:position[0]]) + position[1]
    return source.encode()[offset(span["start"]):offset(span["end"])].decode()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--luau", required=True, type=Path)
    parser.add_argument("--luau-lsp", required=True, type=Path)
    parser.add_argument("--native-libs", required=True, type=Path)
    parser.add_argument("--context", required=True, type=Path, help="Native pinned context/Analysis/include")
    parser.add_argument("--definitions", required=True, type=Path, help="Actual generated host catalog")
    parser.add_argument("--append-contract", action="store_true", help="Use pre-Sprite catalog and append the actual runtime contract")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    assert PINS["luau"]["revision"] in args.luau.name
    assert PINS["luau_lsp"]["revision"] in args.luau_lsp.name
    archives = [args.native_libs / f"libLuau.{name}.a" for name in ("Analysis", "Ast", "Config", "Compiler", "VM", "Common")]
    command = [
        "c++", "-std=c++17", "-O1", "-frtti", "-Wall", "-Wextra", "-Werror",
        "-Wno-unused-parameter", "-Wno-missing-field-initializers",
        "-I", str(args.context), "-isystem", str(args.luau_lsp / "extern/json/include"),
    ]
    for name in ("Ast", "Analysis", "Common", "Config", "Compiler", "VM"):
        command += ["-isystem", str(args.luau / name / "include")]
    binary = out / "driver"
    command += [str(HERE / "verify_native.cpp"), *map(str, archives), "-o", str(binary)]
    subprocess.run(command, check=True)
    definitions = out / "host.d.luau"
    definitions.write_text(args.definitions.read_text() + (
        "\n" + (ROOT / "vendor/runtime/tuaspritesheet.contract.d.luau").read_text() if args.append_contract else ""
    ))
    process = subprocess.Popen([str(binary), str(definitions)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    report = {
        "luau": PINS["luau"]["revision"],
        "luauLsp": PINS["luau_lsp"]["revision"],
        "archives": {archive.name: sha(archive) for archive in archives},
        "definitionSha256": sha(definitions),
        "headerSha256": sha(ROOT / "scripts/luau-migration/analyzer/sprite_magic.hpp"),
        "previewHeaderSha256": sha(ROOT / "scripts/luau-migration/analyzer/sprite_preview.hpp"),
        "executableSha256": sha(binary),
        "cases": {},
    }
    assert process.stdin and process.stdout

    def check(name: str, source: str, dependency: str | None = DEP, queries: list[dict] | None = None) -> dict:
        sources = {"main.luau": source, "unrelated.luau": "return 1"}
        edges = []
        if dependency is not None:
            sources["hat.luau"] = dependency
            edges = [{"from": "main.luau", "literal": "hat", "to": "hat.luau"}]
        request = {"entry": "main.luau", "sources": sources, "edges": edges, "queries": queries or []}
        process.stdin.write(json.dumps(request) + "\n")
        process.stdin.flush()
        result = json.loads(process.stdout.readline())
        assert "error" not in result, result
        report["cases"][name] = {"request": request, "result": result}
        return result

    try:
        queries = [
            query(MAIN, "animation:pauseAtEnd", "loop-animation"),
            query(MAIN, "= loops", "loop-count", 2),
            query(MAIN, "sheet.animations.alpha", "animation", len("sheet.animations."), True),
            query(MAIN, "= marker", "marker", 2),
            query(MAIN, "= frame", "frame", 2),
            query(MAIN, "= animation\n", "callback-animation", 2),
            query(MAIN, "nested.animations.blink", "child-origin", len("nested.animations.")),
            query(MAIN, 'player("zeta")', "player-name", len('player("z'), True),
            query(MAIN, 'on("step"', "marker-name", len('on("s'), True),
            query(MAIN, 'child("hat")', "child-name", len('child("h'), True),
            query(MAIN, 'initial = "blink"', "child-initial", len('initial = "b'), True),
            query(MAIN, "onLoop = function", "loop-signature", len("onLoop = ")),
            query(MAIN, "width = 16", "frame-fields", 1, True),
        ]
        good = check("good", MAIN, queries=queries)
        assert not good["diagnostics"], good
        assert set(good["checked"]) == {"main.luau", "hat.luau"}
        actual = {value["id"]: value for value in good["queries"]}
        assert actual["loop-animation"]["type"] == "SpriteAnimation"
        assert actual["loop-count"]["type"] == "number"
        assert actual["marker"]["type"] == '"step"'
        assert actual["frame"]["type"] == "number"
        assert actual["callback-animation"]["type"] == '"alpha" | "zeta"'
        assert actual["animation"]["type"] == actual["child-origin"]["type"] == "SpriteAnimation"
        assert actual["animation"]["origin"]["module"] == "main.luau"
        assert span_text(MAIN, actual["animation"]["origin"]["span"]) == "alpha"
        assert actual["child-origin"]["origin"]["module"] == "hat.luau"
        assert span_text(DEP, actual["child-origin"]["origin"]["span"]) == "blink"
        for name, expected in {
            "animation": {"zeta", "alpha"}, "player-name": {"zeta", "alpha"},
            "marker-name": {"step"}, "child-name": {"hat"}, "child-initial": {"blink", "rest"},
            "frame-fields": {"left", "top", "border"},
        }.items():
            assert set(actual[name]["completion"]) == expected, actual[name]
        assert actual["loop-signature"]["expected"] == "(SpriteAnimation, number) -> ()"
        fact = good["facts"]["main.luau"][0]
        assert fact["qualified"] and fact["parenthesized"] and fact["argumentSpan"] == fact["configSpan"]
        assert [key["name"] for key in fact["animationKeys"]] == ["zeta", "alpha"]
        assert [span_text(MAIN, key["span"]) for key in fact["animationKeys"]] == ["zeta", "alpha"]
        assert [key["name"] for key in fact["childKeys"]] == ["hat"]
        assert span_text(MAIN, fact["markers"][0]["span"]) == '"step"'
        dep = good["facts"]["hat.luau"][0]
        assert dep["qualified"] and dep["parenthesized"] and span_text(DEP, dep["argumentSpan"]) == "config"
        assert span_text(DEP, dep["configSpan"]).startswith("{")
        for use in good["nameUses"]["main.luau"]:
            assert span_text(MAIN, use["span"]) == json.dumps(use["name"])
            owner = good["facts"][use["ownerModule"]][0]
            assert use["ownerSpan"] == owner["callSpan"]
            keys = owner[{"animation": "animationKeys", "marker": "markers", "child": "childKeys"}[use["kind"]]]
            assert use["name"] in {key["name"] for key in keys}
        assert len(good["nameUses"]["main.luau"]) == 9
        def member(node: dict, key: str) -> dict:
            return next(entry["value"] for entry in reversed(node["items"])
                        if entry.get("key", {}).get("value") == key)
        preview, = good["previews"]["main.luau"]
        assert preview["name"] == "sheet" and span_text(MAIN, preview["nameSpan"]) == "sheet"
        assert not preview["truncated"] and member(preview["config"], "image")["value"] == "assets/player.png"
        assert member(member(preview["config"], "frame"), "width")["value"] == 16
        imported, = good["previews"]["hat.luau"]
        assert span_text(DEP, imported["config"]["expressionSpan"]) == "config"
        assert span_text(DEP, imported["config"]["span"]).startswith("{")
        image, = good["images"]["main.luau"]
        assert image["literal"] == "assets/player.png" and span_text(MAIN, image["span"]) == '"assets/player.png"'
        warm = check("warm", MAIN, queries=queries)
        assert not warm["checked"] and warm["facts"] == good["facts"] and warm["nameUses"] == good["nameUses"]
        assert warm["previews"] == good["previews"] and warm["images"] == good["images"]
        changed = check("childOverlay", MAIN, DEP.replace("blink =", "flash ="))
        assert set(changed["checked"]) == {"main.luau", "hat.luau"}
        assert any('"blink"' in error["message"] for error in changed["diagnostics"]), changed
        restored = check("childRestored", MAIN)
        assert not restored["diagnostics"] and restored["facts"] == good["facts"]
        assert restored["previews"] == good["previews"]
        geometry = """local frames = {
  { from = 0, to = 1, row = 0 },
  { column = 0, row = 1 },
}
local animations = {
  zeta = {
    frames = frames,
    durations = { ["1-2"] = 0.1, [3] = 0.2 },
    origin = { x = -2, y = 3 },
    markers = { { frame = 1, name = "step💥" } },
    onLoop = "pauseAtEnd",
  },
}
local sheet = spriteSheet {
  image = "assets/player.png",
  frame = { width = 0x08, height = 8, left = 1, top = 2, border = 1 },
  animations = animations,
}
return sheet
"""
        projected = check("geometry", geometry, None)
        assert not projected["diagnostics"], projected
        preview, = projected["previews"]["main.luau"]
        config = preview["config"]
        assert member(member(config, "frame"), "width")["value"] == 8
        animations = member(config, "animations")
        assert span_text(geometry, animations["expressionSpan"]) == "animations"
        row = member(animations, "zeta")
        ranges = member(row, "frames")
        assert span_text(geometry, ranges["expressionSpan"]) == "frames"
        assert member(member(row, "origin"), "x")["value"] == -2
        assert member(row, "onLoop")["value"] == "pauseAtEnd"
        assert member(member(row, "markers")["items"][0]["value"], "name")["value"] == "step💥"

        negative = {
            "wrongNames": MAIN.replace("return player", """player:play("missing")
sheet:player("missing")
player:on("unknown", function() end)
player:off("unknown")
player:child("missing")
hat:play("alpha")"""),
            "wrongInitial": MAIN.replace('initial = "blink"', 'initial = "zeta"'),
            "wrongShape": SHAPE,
            "badMarker": MAIN.replace('frame = 0, name = "step"', 'frame = "bad", name = "step"'),
            "loopBody": MAIN.replace("local count: number = loops", "local count: string = loops").replace("animation:pauseAtEnd()", 'animation:play("run")'),
            "loopAnnotation": MAIN.replace("function(animation, loops)", "function(animation: string, loops: boolean)").replace("local count: number = loops", "local count: boolean = loops").replace("animation:pauseAtEnd()", ""),
            "loopArity": MAIN.replace("function(animation, loops)", "function(animation, loops, extra: number)"),
            "computed": 'local function config() return ' + CONFIG + ' end\nreturn spriteSheet(config())',
            "reused": DEP.replace("return make(config)", "local first = make(config)\nreturn make(config)"),
        }
        expected_counts = dict(wrongNames=6, wrongInitial=1, wrongShape=8, badMarker=1, loopBody=2, loopAnnotation=1, loopArity=1, computed=1, reused=2)
        for name, source in negative.items():
            result = check(name, source)
            assert len(result["diagnostics"]) == expected_counts[name], (name, result)
        for name, source, parenthesized in [
            ("sugar", "return spriteSheet " + CONFIG, False),
            ("commented", "return spriteSheet(\n" + CONFIG + " -- before closing\n)", True),
            ("alias", "local a = spriteSheet\nlocal b = a\nreturn b " + CONFIG, False),
        ]:
            result = check(name, source, None)
            assert not result["diagnostics"], result
            fact, = result["facts"]["main.luau"]
            assert fact["qualified"] and fact["parenthesized"] == parenthesized
            assert [key["name"] for key in fact["animationKeys"]] == ["z", "a"]
            assert span_text(source, fact["argumentSpan"]) == CONFIG
        for name, source in [
            ("nocheckZero", "--!nocheck\nreturn spriteSheet()"),
            ("nocheckTwo", "--!nocheck\nreturn spriteSheet({}, {})"),
            ("colon", "local f = { make = spriteSheet }\nreturn f:make(" + CONFIG + ")"),
            ("escape", "return spriteSheet"),
            ("escapeAlias", "local make = spriteSheet\nreturn make"),
            ("typedAlias", "local make: (unknown) -> SpriteSheet = spriteSheet\nreturn make(" + CONFIG + ")"),
            ("mutateAlias", "local make = spriteSheet\nmake = function() end\nreturn make(" + CONFIG + ")"),
        ]:
            result = check(name, source, None)
            assert any(not fact["qualified"] for fact in result["facts"]["main.luau"]), result
        for name, source in [
            ("typeOnly", "type T = typeof(spriteSheet(" + CONFIG + "))\nreturn 1"),
            ("shadow", "local function spriteSheet(x) return x end\nreturn spriteSheet({})"),
        ]:
            result = check(name, source, None)
            assert not result["diagnostics"] and not result["facts"]["main.luau"], result
    finally:
        process.stdin.close()
        assert process.wait() == 0
        report_path = out / "report.json"
        report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(f"PASS exact pinned sprite config/context/order/ownership/overlay: {sha(report_path)}")


if __name__ == "__main__":
    main()
