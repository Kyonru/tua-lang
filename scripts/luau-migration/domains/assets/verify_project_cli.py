#!/usr/bin/env python3
"""Actual shared inventory, file rename and disconnected native shader facts."""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_core import Client
sys.path.insert(0, str(ROOT / "scripts/luau-migration/api"))
from verify_adopted import Session

SOURCES = {
    "main.tua": "return 1\n",
    "factory.luau": "return image\n",
    "disconnected.tua": 'local load = require("./factory")\nreturn load(\'assets/a.png\')\n',
    "shader.luau": 'return shader([=[assets/effect.glsl]=])\n',
    "sprite.tua": '''return spriteSheet {
  image = "assets/a.png",
  frame = { width = 8, height = 8 },
  animations = { idle = { column = 0, fps = 8 } },
}
''',
    "plain.lua": 'return love.graphics.newImage([=[assets/a.png]=])\n',
    "type-only.luau": 'type T = typeof(image("assets/erased.png"))\nreturn 1\n',
    "shadow.tua": 'local function image(path: string) return path end\nreturn image("assets/unused.png")\n',
}
SHADER = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return c; }\n"


def asset(inventory, filename):
    return next(item for item in inventory["assets"] if item.get("relativePath", item.get("path", "")).endswith(filename))


def verify_refs(inventory, expected):
    references = asset(inventory, "a.png")["references"]
    assert len(references) == expected, inventory
    assert not asset(inventory, "unused.png")["references"]
    assert not asset(inventory, "erased.png")["references"]
    assert len(asset(inventory, "effect.glsl")["references"]) == 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    src = project / "src"
    assets = src / "assets"
    assets.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
    for name, source in SOURCES.items():
        (src / name).write_text(source)
    for name in ("a.png", "unused.png", "erased.png", "b.png"):
        shutil.copyfile(ROOT / "examples/features/src/assets/player.png", assets / name)
    (assets / "effect.glsl").write_text(SHADER)
    (assets / "other.glsl").write_text(SHADER)
    report = {}
    for name, command in [("format", ["fmt"]), ("formatCheck", ["fmt", "--check"]), ("check", ["check"])]:
        result = subprocess.run([str(tua), *command], cwd=project, text=True, capture_output=True, timeout=90)
        assert result.returncode == 0, result
        report[name] = {"stdout": result.stdout, "stderr": result.stderr}
    sources = {name: (src / name).read_text() for name in SOURCES}
    # Formatter may prefer double quotes. Preserve the actual token form on
    # disk for this edit preview, with formatting already qualified above.
    lsp = Client(tua, project, os.environ.copy())
    try:
        lsp.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"name": "asset-project", "uri": project.as_uri()}], "capabilities": {}})
        lsp.notify("initialized", {})
        anchor = src / "main.tua"
        lsp.notify("textDocument/didOpen", {"textDocument": {"uri": anchor.as_uri(), "languageId": "tua", "version": 1, "text": sources["main.tua"]}})
        # No loader provider, importer, sprite or shader source is open.
        report["inventory"] = lsp.request("tua/assetInventory", {})
        assert report["inventory"]["coverage"] == "static-typed", report["inventory"]
        verify_refs(report["inventory"]["inventory"], 3)
        warm = report["warm"] = lsp.request("tua/assetInventory", {})
        assert warm["inventory"] == report["inventory"]["inventory"]
        rename = report["rename"] = lsp.request("workspace/willRenameFiles", {"files": [
            {"oldUri": (assets / "a.png").as_uri(), "newUri": (assets / "renamed.png").as_uri()}]})
        assert set(rename["changes"]) == {(src / filename).as_uri() for filename in ("disconnected.tua", "sprite.tua", "plain.lua")}, rename
        for filename in ("disconnected.tua", "sprite.tua", "plain.lua"):
            edit, = rename["changes"][(src / filename).as_uri()]
            assert "assets/renamed.png" in edit["newText"], edit
            assert not "unused.png" in edit["newText"]
        plain, = rename["changes"][(src / "plain.lua").as_uri()]
        assert plain["newText"] == "[=[assets/renamed.png]=]", plain
        shader_rename = report["shaderRename"] = lsp.request("workspace/willRenameFiles", {"files": [
            {"oldUri": (assets / "effect.glsl").as_uri(), "newUri": (assets / "renamed.glsl").as_uri()}]})
        assert set(shader_rename["changes"]) == {(src / "shader.luau").as_uri()}
        shader_edit, = shader_rename["changes"][(src / "shader.luau").as_uri()]
        assert "[=[assets/renamed.glsl]=]" == shader_edit["newText"], shader_edit
        factory = src / "factory.luau"
        fake = "return function(path: string) return path end\n"
        lsp.notify("textDocument/didOpen", {"textDocument": {"uri": factory.as_uri(), "languageId": "tua", "version": 1, "text": fake}})
        report["shadowedProvider"] = lsp.request("tua/assetInventory", {})
        verify_refs(report["shadowedProvider"]["inventory"], 2)
        lsp.notify("textDocument/didClose", {"textDocument": {"uri": factory.as_uri()}})
        report["restored"] = lsp.request("tua/assetInventory", {})
        verify_refs(report["restored"]["inventory"], 3)
    finally:
        lsp.close()
    api = Session(tua, project, "api", out)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        report["api"] = api.result("tua.api/assetMetadata", {})
        assert report["api"]["coverage"] == "static-typed", report["api"]
        verify_refs(report["api"], 3)
        api.result("tua.api/setOverlay", {"path": "src/factory.luau", "source": fake})
        report["apiOverlay"] = api.result("tua.api/assetMetadata", {})
        verify_refs(report["apiOverlay"], 2)
        api.result("tua.api/clearOverlay", {"path": "src/factory.luau"})
        verify_refs(api.result("tua.api/assetMetadata", {}), 3)
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(tua, project, "mcp", out)
    try:
        mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "asset-project-proof", "version": "1"}})
        report["mcp"] = mcp.result("tools/call", {"name": "tua_asset_metadata", "arguments": {}})
        assert not report["mcp"]["isError"], report["mcp"]
        verify_refs(report["mcp"]["structuredContent"], 3)
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    for name, source in sources.items():
        assert (src / name).read_text() == source
    report["candidateSha256"] = hashlib.sha256(tua.read_bytes()).hexdigest()
    path = out / "report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual shared asset inventory/rename/API/MCP overlay:", hashlib.sha256(path.read_bytes()).hexdigest())

if __name__ == "__main__":
    main()
