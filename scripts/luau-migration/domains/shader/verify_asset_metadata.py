#!/usr/bin/env python3
"""Actual native asset path diagnostics and source-owned API/MCP metadata."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts/luau-migration/api"))
from verify_adopted import Session, position

SOURCE = """local load = require("./loader")
local player = load("assets/player.png")
local theme = love.audio.newSource("assets/theme.ogg", "stream")
local font = love.graphics.newFont(18)
local function image(path: string): string
  return path
end
local shadow = image("assets/shadow.png")
return { player, theme, font, shadow }
"""
NEGATIVE = """local load = require("./loader")
local missing = load("assets/missing.png")
local wrong = load("assets/theme.ogg")
local unsupported = load("assets/unknown.txt")
local casing = load("assets/PLAYER.PNG")
local invalid = load("\\255")
return { missing, wrong, unsupported, casing, invalid }
"""


def run(tua, project, command, expected=0):
    result = subprocess.run([tua, *command], cwd=project, capture_output=True, text=True, timeout=40)
    assert result.returncode == expected, result
    return result.stdout + result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    assets = project / "src/assets"
    assets.mkdir(parents=True)
    shutil.copyfile(ROOT / "examples/features/src/assets/player.png", assets / "player.png")
    shutil.copyfile(ROOT / "examples/features/src/assets/player.png", assets / "spare.png")
    shutil.copyfile(ROOT / "examples/love/love-full/game/assets/sounds/sfx_bump.ogg", assets / "theme.ogg")
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n[shaders]\nvalidate = "off"\n')
    main_path = project / "src/main.tua"
    main_path.write_text(SOURCE)
    (project / "src/loader.luau").write_text("return love.graphics.newImage\n")
    for command in (["fmt"], ["fmt", "--check"], ["check"], ["build"]):
        run(tua, project, command)
    source = main_path.read_text()
    api = Session(tua, project, "api", out)
    try:
        init = api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        assert "assetMetadata" in init["capabilities"]["supportedMethods"], init
        path = "src/main.tua"
        point = {"path": path, "position": position(source, "assets/player.png", 8)}
        hover = api.result("tua.api/hover", point)
        assert "902x902" in hover["documentation"] and "LOVE type: Image" in hover["documentation"], hover
        assert hover["definitions"][0]["path"].endswith("assets/player.png"), hover
        inventory = api.result("tua.api/assetMetadata", {})
        assert inventory["coverage"] == "static-typed", inventory
        by_path = {asset["relativePath"]: asset for asset in inventory["assets"]}
        assert by_path["assets/player.png"]["dimensions"] == {"width": 902, "height": 902}, inventory
        assert len(by_path["assets/player.png"]["references"]) == 1, inventory
        assert len(by_path["assets/theme.ogg"]["references"]) == 1, inventory
        assert not by_path["assets/spare.png"]["references"], inventory
        assert any(diag["code"] == "TL2009" and "spare.png" in diag["message"] for diag in inventory["diagnostics"]), inventory
        # Source overlay changes actual checked constructor identity and
        # original asset-path facts; read-only requests never alter disk.
        partial = 'local load = require("./loader")\nlocal player = load("assets/pla'
        api.result("tua.api/setOverlay", {"path": path, "source": partial})
        completion = api.result("tua.api/completion", {"path": path, "position": position(partial, "assets/pla", 10)})
        assert any(item["label"] == "assets/player.png" for item in completion["items"]), completion
        api.result("tua.api/setOverlay", {"path": path, "source": NEGATIVE})
        diags = api.result("tua.api/diagnostics", {})["diagnostics"]
        codes = {diag["code"] for diag in diags}
        assert {"TL2004", "TL2005", "TL2006", "TL2008"} <= codes, diags
        assert any("UTF-8" in diag["message"] for diag in diags), diags
        api.result("tua.api/clearOverlay", {"path": path})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        assert main_path.read_text() == source
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(tua, project, "mcp", out)
    try:
        mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "asset-metadata-regression", "version": "1"}})
        tools = mcp.result("tools/list")["tools"]
        assert any(tool["name"] == "tua_asset_metadata" for tool in tools), tools
        result = mcp.result("tools/call", {"name": "tua_asset_metadata", "arguments": {}})
        assert not result["isError"], result
        model = result["structuredContent"]
        assert model["assets"] == inventory["assets"] and model["coverage"] == inventory["coverage"], model
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    report = {"tua": hashlib.sha256(tua.read_bytes()).hexdigest(),
              "api": hashlib.sha256((out / "api.jsonl").read_bytes()).hexdigest(),
              "mcp": hashlib.sha256((out / "mcp.jsonl").read_bytes()).hexdigest(),
              "inventory": inventory, "diagnosticCodes": sorted(codes)}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS actual asset metadata, cross-module constructor aliases, overlays and path diagnostics")


if __name__ == "__main__":
    main()
