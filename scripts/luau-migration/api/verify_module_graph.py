#!/usr/bin/env python3
"""Qualify real native exports, topology, provenance and type inspection."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "analyzer"))
from verify_core import Client
from verify_adopted import Session, position


SOURCES = {
    "main.tua": """local Hero = require("./hero")
local bridge = require("./bridge")
local health: number = Hero.actor.hp
local result = bridge.actor.hp
return { result = result, health = health }
""",
    "hero.luau": """export type Actor = { hp: number }
local actor: Actor = { hp = 8 }
local function hit(amount: number): number
    return amount + 1
end
return { actor = actor, hit = hit }
""",
    "bridge.tua": 'return require("./hero")\n',
    "isolated.luau": 'return { independent = true }\n',
    # A real oversized Unicode singleton type: display bounds are not a type fallback.
    "large.luau": 'export type Token = "' + "é" * 4600 + '"\nreturn {}\n',
    "host.lua": '---@type number\nlocal score = 3\nreturn { score = score }\n',
    "cycle_a.luau": 'return require("./cycle_b")\n',
    "cycle_b.tua": 'return require("./cycle_a")\n',
    "missing.tua": 'local absent = require("./not_found")\nreturn absent\n',
}


def api_export(graph, suffix, name):
    module = next(item for item in graph["modules"] if item["path"].endswith(suffix))
    return next(item for item in module["exportDetails"] if item["name"] == name)


def lsp_export(graph, suffix, name):
    module = next(item for item in graph["graph"]["modules"] if item["uri"].endswith(suffix))
    return next(item for item in module["exports"] if item["name"] == name)


def assert_api(graph):
    actor = api_export(graph, "hero.luau", "Actor")
    assert actor["typeOnly"] and "hp: number" in actor["type"], actor
    large = api_export(graph, "large.luau", "Token")
    assert large["typeOnly"] and large["truncated"] and not large["invalid"]
    assert len(large["type"].encode()) <= 8192 and large["type"].endswith("..."), large
    hit = api_export(graph, "hero.luau", "hit")
    assert "number" in hit["type"] and hit["path"].endswith("hero.luau"), hit
    bridge_hit = api_export(graph, "bridge.tua", "hit")
    assert bridge_hit == hit, (bridge_hit, hit)
    assert api_export(graph, "host.lua", "score")["type"] == "number"
    assert api_export(graph, "isolated.luau", "independent")["type"] == "boolean"
    assert any({Path(path).name for path in cycle} == {"cycle_a.luau", "cycle_b.tua"}
               for cycle in graph["cycles"]), graph
    missing = next(item for item in graph["modules"] if item["path"].endswith("missing.tua"))
    assert missing["requires"][0]["status"] == "missing", missing


def verify_host_exports(exe, out):
    asset = Path(__file__).resolve().parents[3] / "examples/features/src/assets/player.png"
    results = {}
    for scope in ("ordinary", "projected"):
        root = out / scope
        src = root / "src"
        assets = src / "assets"
        assets.mkdir(parents=True)
        shutil.copyfile(asset, assets / "player.png")
        (root / "tua.toml").write_text(
            'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
        (src / "main.tua").write_text('return require("./sprites")\n')
        (src / "sprites.tua").write_text('''local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 128, height = 128, border = 1 },
  animations = {
    idle = { from = 0, to = 2, row = 0, fps = 8 },
    walk = { from = 3, to = 6, row = 0, fps = 12 },
  },
})
return Player
''')
        if scope == "projected":
            (src / "conf.tua").write_text('''function love.conf(config)
  local width = config.window.width
  config.window.width = width
end
''')
        client = Client(exe, root, dict(os.environ))
        try:
            client.request("initialize", {"rootUri": root.as_uri(), "capabilities": {},
                           "workspaceFolders": [{"uri": root.as_uri(), "name": scope}]})
            client.notify("initialized", {})
            graph = client.request("tua/moduleGraph", None)
            for suffix in ("sprites.tua", "main.tua"):
                animation = lsp_export(graph, suffix, "animations")
                assert "idle" in animation["type"] and "walk" in animation["type"], animation
                host_field = lsp_export(graph, suffix, "animationOrder")
                # A host definition's coordinates are not an authored source
                # link in the short Sprite specialization or its re-export.
                assert host_field["range"] is None and host_field["uri"] is None, host_field
            results[scope] = graph
        finally:
            client.close()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    exe = args.tua.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    root = out / "project"
    src = root / "src"
    src.mkdir(parents=True)
    (root / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\n')
    for filename, text in SOURCES.items():
        (src / filename).write_text(text)
    updated = SOURCES["hero.luau"].replace("hp: number", "hp: string").replace("hp = 8", 'hp = "eight"')
    api = Session(exe, root, "api", out)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        graph = api.result("tua.api/moduleGraph", {})
        assert_api(graph)
        assert api_export(graph, "main.tua", "result")["type"] == "number"
        api.result("tua.api/setOverlay", {"path": "src/hero.luau", "source": updated})
        edited = api.result("tua.api/moduleGraph", {})
        assert api_export(edited, "main.tua", "result")["type"] == "string"
        api.result("tua.api/clearOverlay", {"path": "src/hero.luau"})
        restored = api.result("tua.api/moduleGraph", {})
        assert api_export(restored, "main.tua", "result")["type"] == "number"
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(exe, root, "mcp", out)
    try:
        mcp.result("initialize", {"protocolVersion": "2025-11-25",
                                  "capabilities": {}, "clientInfo": {"name": "module-graph-test", "version": "1"}})
        result = mcp.result("tools/call", {"name": "tua_module_graph", "arguments": {}})
        assert not result["isError"], result
        assert_api(result["structuredContent"])
        assert result["structuredContent"]["modules"] == graph["modules"]
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    client = Client(exe, root, dict(os.environ))
    try:
        client.request("initialize", {"rootUri": root.as_uri(),
                       "workspaceFolders": [{"uri": root.as_uri(), "name": "graph"}],
                       "capabilities": {}})
        client.notify("initialized", {})
        for name in ("main.tua", "hero.luau"):
            client.notify("textDocument/didOpen", {"textDocument": {"uri": (src / name).as_uri(),
                          "version": 1, "languageId": "tua", "text": SOURCES[name]}})
        lsp = client.request("tua/moduleGraph", {})
        item = lsp_export(lsp, "bridge.tua", "hit")
        assert item["type"] == api_export(graph, "hero.luau", "hit")["type"], item
        assert item["uri"] == (src / "hero.luau").as_uri() and item["range"], item
        assert lsp_export(lsp, "hero.luau", "Actor")["typeOnly"]
        uri = (src / "main.tua").as_uri()
        params = {"textDocument": {"uri": uri},
                  "position": position(SOURCES["main.tua"], "bridge.actor.hp", 14)}
        explanation = client.request("tua/explainType", params)["explanation"]
        assert explanation["type"] == "number" and explanation["expression"] == "bridge.actor.hp", explanation
        assert any(step["uri"] == (src / "hero.luau").as_uri() for step in explanation["steps"]), explanation
        client.notify("textDocument/didChange", {"textDocument": {
            "uri": (src / "hero.luau").as_uri(), "version": 2},
            "contentChanges": [{"text": updated}]})
        overlay = client.request("tua/moduleGraph", {})
        assert lsp_export(overlay, "main.tua", "result")["type"] == "string"
        assert client.request("tua/explainType", params)["explanation"]["type"] == "string"
        client.notify("textDocument/didClose", {"textDocument": {"uri": (src / "hero.luau").as_uri()}})
        assert lsp_export(client.request("tua/moduleGraph", {}), "main.tua", "result")["type"] == "number"
    finally:
        client.close()
    assert all((src / name).read_text() == text for name, text in SOURCES.items())
    host_exports = verify_host_exports(exe, out)
    (out / "report.json").write_text(json.dumps({"api": graph, "edited": edited, "restored": restored,
                                               "lsp": lsp, "overlay": overlay,
                                               "explanation": explanation, "hostExports": host_exports}, indent=2) + "\n")
    print("PASS: native graph + type explanation, API/MCP/LSP, exact overlay provenance")


if __name__ == "__main__":
    main()
