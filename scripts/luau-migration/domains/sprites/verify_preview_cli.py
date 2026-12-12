#!/usr/bin/env python3
"""Actual adopted Sprite geometry diagnostics and source-linked preview transports."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from verify_native import DEP, ROOT

sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_core import Client
sys.path.insert(0, str(ROOT / "scripts/luau-migration/api"))
from verify_adopted import Session, position as api_position

MAIN = """local Hat = require("./hat")
local ranges = {
  { from = 0, to = 1, row = 0 },
  { column = 0, row = 1 },
}
local animations = {
  zeta = {
    frames = ranges,
    durations = { ["1-2"] = 0.1, [3] = 0.2 },
    markers = { { frame = 1, name = "step💥" } },
    origin = { x = -2, y = 3 },
    metadata = {
      { trimX = 1, sourceWidth = 10 },
      { trimY = 2 },
      { origin = { x = 4, y = 5 } },
    },
    onLoop = "pauseAtEnd",
  },
  alpha = { column = 1, row = 0, fps = 8 },
}
local Hero = spriteSheet {
  image = "assets/player.png",
  frame = { width = 0x08, height = 8, left = 1, top = 2, border = 1 },
  origin = { x = 2, y = 4 },
  animations = animations,
  children = {
    hat = { sheet = Hat, initial = "blink", x = 4, y = -8 },
  },
}
local player = Hero:player("zeta")
local current = player.animation
if current then
  current:pause()
end
player:on("step💥", function(sprite, marker, animation, frame)
  sprite:child("hat"):play("blink")
end)
return player
"""


def lsp_position(source: str, needle: str, offset: int = 0) -> dict:
    index = source.index(needle) + offset
    line = source[:index].rsplit("\n", 1)[-1]
    return {"line": source.count("\n", 0, index), "character": len(line.encode("utf-16-le")) // 2}


def run(tua: Path, project: Path, *args: str, expected: int = 0) -> dict:
    result = subprocess.run([str(tua), *args], cwd=project, text=True, capture_output=True, timeout=90)
    assert result.returncode == expected, result
    return {"stdout": result.stdout, "stderr": result.stderr}


def sprite(result: dict) -> dict:
    item, = result["items"]
    assert item["kind"] == "spriteSheet" and item["name"] == "Hero", item
    return item


def healthy(item: dict) -> None:
    assert item["image"]["status"] == "valid" and item["image"]["dimensions"] == {"width": 902, "height": 902}, item
    assert item["frame"]["width"] == 8 and item["frame"]["border"] == 1
    assert item["origin"] == {"x": 2, "y": 4}
    zeta, alpha = item["animations"]
    assert (zeta["name"], alpha["name"]) == ("zeta", "alpha")
    assert zeta["frames"] == [{"from": 0, "to": 1, "row": 0}, {"from": 0, "to": 0, "row": 1}]
    assert zeta["durationValues"] == [0.1, 0.1, 0.2] and alpha["durationValues"] == [0.125]
    assert zeta["markers"] == [{"frame": 1, "name": "step💥"}]
    assert zeta["origin"] == {"x": -2, "y": 3} and not zeta["loop"]
    assert zeta["metadata"][0]["trimX"] == 1 and zeta["metadata"][0]["sourceWidth"] == 10
    assert zeta["metadata"][2]["origin"] == {"x": 4, "y": 5}
    child, = item["children"]
    assert child["name"] == "hat" and child["sheet"] == "Hat" and child["initial"] == '"blink"'
    assert child["x"] == "4" and child["y"] == "-8"
    assert not item["diagnostics"], item


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    source = project / "src/main.tua"
    child = project / "src/hat.luau"
    assets = source.parent / "assets"
    assets.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
    source.write_text(MAIN)
    child.write_text(DEP)
    for name in ("player.png", "child.png"):
        shutil.copyfile(ROOT / "examples/features/src/assets/player.png", assets / name)
    report = {name: run(tua, project, *command) for name, command in (
        ("format", ["fmt"]), ("formatCheck", ["fmt", "--check"]), ("check", ["check"]), ("build", ["build"]),
    )}
    authored = source.read_text()
    child_authored = child.read_text()
    assert '"zeta", "alpha"' in (project / "build/main.lua").read_text()
    lsp = Client(tua, project, os.environ.copy())
    document = {"textDocument": {"uri": source.as_uri()}}
    try:
        lsp.request("initialize", {
            "processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "sprite-preview"}], "capabilities": {},
        })
        lsp.notify("initialized", {})
        for path, text in ((source, authored), (child, child_authored)):
            lsp.notify("textDocument/didOpen", {"textDocument": {
                "uri": path.as_uri(), "languageId": "tua", "version": 1, "text": text,
            }})
        report["preview"] = lsp.request("tua/inspect", {**document, "kind": "spriteSheet"})
        healthy(sprite(report["preview"]))
        assert report["preview"]["documentVersion"] == 1
        report["nestedSourceSelection"] = lsp.request("tua/inspect", {
            **document, "kind": "spriteSheet", "position": lsp_position(authored, "from = 0", 2)})
        healthy(sprite(report["nestedSourceSelection"]))
        name_pos = lsp_position(authored, 'play("blink")', len('play("b'))
        report["literalDefinition"] = lsp.request("textDocument/definition", {**document, "position": name_pos})
        definition = report["literalDefinition"]
        if isinstance(definition, list):
            definition, = definition
        assert definition["uri"] == child.as_uri(), definition
        line = child_authored.splitlines()[definition["range"]["start"]["line"]]
        start, end = definition["range"]["start"]["character"], definition["range"]["end"]["character"]
        assert line[start:end] == "blink", definition
        path_pos = lsp_position(authored, '"assets/player.png"', len('"assets/pla'))
        report["assetHover"] = lsp.request("textDocument/hover", {**document, "position": path_pos})
        assert "dimensions: 902x902" in report["assetHover"]["contents"]["value"], report["assetHover"]
        report["assetDefinition"] = lsp.request("textDocument/definition", {**document, "position": path_pos})
        assert report["assetDefinition"]["uri"] == (assets / "player.png").as_uri(), report["assetDefinition"]
        report["assetCompletion"] = lsp.request("textDocument/completion", {**document, "position": path_pos})
        assert "assets/player.png" in {item["label"] for item in report["assetCompletion"]["items"]}
        # Keep authored on disk untouched; edit geometry/timing/marker in an
        # unsaved CRLF overlay with UTF-8 names and exact versioned spans.
        overlay = authored.replace("0.2", "0.3").replace("step💥", "jump💥").replace("fps = 8", "fps = 4")
        overlay = "-- 🧪 unsaved\r\n" + overlay.replace("\n", "\r\n")
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": source.as_uri(), "version": 2}, "contentChanges": [{"text": overlay}]})
        report["overlay"] = lsp.request("tua/inspect", document)
        edited = sprite(report["overlay"])
        assert report["overlay"]["documentVersion"] == 2
        assert edited["animations"][0]["durationValues"] == [0.1, 0.1, 0.3]
        assert edited["animations"][0]["markers"] == [{"frame": 1, "name": "jump💥"}]
        assert edited["animations"][1]["durationValues"] == [0.25]
        assert edited["selectionRange"]["start"]["line"] == report["preview"]["items"][0]["selectionRange"]["start"]["line"] + 1
        broken = authored.replace("column = 1, row = 0, fps = 8", "column = 999, row = 0, fps = 0")
        broken = broken.replace('frame = 1, name = "step💥"', 'frame = 8, name = "step💥"')
        broken = broken.replace('["1-2"] = 0.1, [3] = 0.2', '["1-2"] = 0.1')
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": source.as_uri(), "version": 3}, "contentChanges": [{"text": broken}]})
        report["invalidGeometry"] = lsp.request("tua/inspect", document)
        invalid = sprite(report["invalidGeometry"])
        messages = "\n".join(error["message"] for error in invalid["diagnostics"])
        for fragment in ("outside", "fps must be greater", "durations must cover", "targets frame"):
            assert fragment in messages, messages
        missing = authored.replace("assets/player.png", "assets/missing.png")
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": source.as_uri(), "version": 4}, "contentChanges": [{"text": missing}]})
        report["missingAsset"] = lsp.request("tua/inspect", document)
        assert sprite(report["missingAsset"])["image"]["status"] == "missing"
        assert any("missing sprite image asset" in error["message"] for error in sprite(report["missingAsset"])["diagnostics"])
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": source.as_uri(), "version": 5}, "contentChanges": [{"text": authored}]})
        report["restored"] = lsp.request("tua/inspect", document)
        healthy(sprite(report["restored"]))
        assert source.read_text() == authored and child.read_text() == child_authored
    finally:
        lsp.close()

    api = Session(tua, project, "api", out)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        params = {"path": "src/main.tua", "position": api_position(authored, '"assets/player.png"', len('"assets/pla'))}
        report["apiAsset"] = api.result("tua.api/hover", params)
        assert "dimensions: 902x902" in report["apiAsset"]["documentation"]
        assert report["apiAsset"]["definitions"][0]["path"].endswith("assets/player.png")
        name_params = {"path": "src/main.tua", "position": api_position(authored, 'play("blink")', len('play("b'))}
        report["apiLiteralDefinition"] = api.result("tua.api/hover", name_params)
        assert report["apiLiteralDefinition"]["type"] == '"blink"'
        assert report["apiLiteralDefinition"]["definitions"][0]["path"].endswith("hat.luau")
        api.result("tua.api/setOverlay", {"path": "src/main.tua", "source": broken})
        report["apiDiagnostics"] = api.result("tua.api/diagnostics", {})
        assert any("outside" in error["message"] for error in report["apiDiagnostics"]["diagnostics"])
        api.result("tua.api/clearOverlay", {"path": "src/main.tua"})
        assert not api.result("tua.api/diagnostics", {})["diagnostics"]
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(tua, project, "mcp", out)
    try:
        mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                                 "clientInfo": {"name": "sprite-preview-proof", "version": "1"}})
        report["mcpLiteralDefinition"] = mcp.result("tools/call", {"name": "tua_hover", "arguments": name_params})
        hover = report["mcpLiteralDefinition"]
        assert not hover["isError"] and hover["structuredContent"]["definitions"][0]["path"].endswith("hat.luau"), hover
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    assert source.read_text() == authored
    report["candidateSha256"] = hashlib.sha256(tua.read_bytes()).hexdigest()
    path = out / "report.json"
    path.write_text(json.dumps(report, indent=2, ensure_ascii=False, sort_keys=True) + "\n")
    print("PASS actual adopted Sprite preview, geometry, asset navigation, overlay CLI/LSP/API:", hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
