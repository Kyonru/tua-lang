#!/usr/bin/env python3
"""Actual adopted Signal source-linked editor/graph/API/MCP qualification."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify_core import Client
sys.path.insert(0, str(HERE.parent / "api"))
from verify_adopted import Session, position
from verify_signal_editor import MAIN, PRODUCER, SCHEMA


def runtime_sources():
    return {"main.tua": MAIN.replace('require("bus")', 'require("./bus")'),
        "producer.luau": PRODUCER.replace('require("bus")', 'require("./bus")'),
        "schema.tua": SCHEMA.replace('require("bus")', 'require("./bus")'),
        "bus.luau": "return signal()\n", "disconnected.tua": 'local d = signal()\nd:emit("other.event", true)\n'}


def command(tua, project, out, name, *args):
    result = subprocess.run([str(tua), *args], cwd=project, capture_output=True, text=True, timeout=90)
    (out / f"{name}.stdout").write_text(result.stdout)
    (out / f"{name}.stderr").write_text(result.stderr)
    assert result.returncode == 0, result


def shared_event(result):
    events = result["events"]
    assert len(events) == 5, result
    assert len([event for event in events if event["name"] == "hit💥"]) == 2, result
    return next(event for event in events if event["name"] == "hit💥" and event["busUri"].endswith("bus.luau"))


def lsp_checks(tua, project, out, sources):
    client = Client(tua, project, os.environ.copy())
    files = {name: project / "src" / name for name in sources}
    main, producer = files["main.tua"], files["producer.luau"]
    evidence = {}
    try:
        client.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "signal-editor-proof"}], "capabilities": {}})
        client.notify("initialized", {})
        for name in ("main.tua", "producer.luau"):
            client.notify("textDocument/didOpen", {"textDocument": {
                "uri": files[name].as_uri(), "languageId": "tua", "version": 1, "text": sources[name]}})
        cursor = position(sources["main.tua"], '"hit💥"', 2)
        params = {"textDocument": {"uri": main.as_uri()}, "position": cursor}
        hover = evidence["hover"] = client.request("textDocument/hover", params)
        assert "SignalBus event" in hover["contents"]["value"] and "hp: number" in hover["contents"]["value"], hover
        definition = evidence["definition"] = client.request("textDocument/definition", params)
        assert definition["uri"] == producer.as_uri(), definition
        refs = evidence["references"] = client.request("textDocument/references", {**params, "context": {"includeDeclaration": True}})
        assert len(refs) == 3 and {ref["uri"] for ref in refs} == {main.as_uri(), producer.as_uri()}, refs
        prepared = evidence["prepareRename"] = client.request("textDocument/prepareRename", params)
        assert prepared["placeholder"] == "hit💥", prepared
        assert prepared["range"]["end"]["character"] - prepared["range"]["start"]["character"] == 5, prepared
        rename = evidence["rename"] = client.request("textDocument/rename", {**params, "newName": "player.hit"})
        assert set(rename["changes"]) == {main.as_uri(), producer.as_uri()}, rename
        edits = [edit for group in rename["changes"].values() for edit in group]
        assert len(edits) == 3 and all(edit["newText"] == "player.hit" for edit in edits), rename
        graph = evidence["graph"] = client.request("tua/signalGraph", {})
        event = shared_event(graph)
        assert event["adopted"] and event["eventLiteral"] == r'"hit\240\159\146\165"', event
        assert event["resolvedPayload"] == [{"name": "actor", "type": "{ hp: number }", "insertType": "{ hp: number }"},
                                            {"name": "amount", "type": "number", "insertType": "number"}], event
        assert {call["method"] for call in event["calls"]} == {"emit", "on", "has"}, event
        overlay = sources["producer.luau"].replace("hp = 12", 'hp = "bad"')
        client.notify("textDocument/didChange", {"textDocument": {"uri": producer.as_uri(), "version": 2},
            "contentChanges": [{"text": overlay}]})
        edited = evidence["overlay"] = client.request("tua/signalGraph", {})
        assert shared_event(edited)["resolvedPayload"][0]["type"] == "{ hp: string }", edited
        client.notify("textDocument/didClose", {"textDocument": {"uri": producer.as_uri()}})
        restored = evidence["restored"] = client.request("tua/signalGraph", {})
        assert shared_event(restored)["resolvedPayload"] == event["resolvedPayload"], restored
        incomplete = sources["main.tua"] + 'bus:on("pla'
        client.notify("textDocument/didChange", {"textDocument": {"uri": main.as_uri(), "version": 2},
            "contentChanges": [{"text": incomplete}]})
        completion = evidence["incomplete"] = client.request("textDocument/completion", {
            "textDocument": {"uri": main.as_uri()}, "position": position(incomplete, 'bus:on("pla', len('bus:on("pla'))})
        assert [item["label"] for item in completion["items"]] == ["player.move"], completion
        assert producer.read_text() == sources["producer.luau"] and main.read_text() == sources["main.tua"]
        (out / "lsp.json").write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n")
    finally:
        client.close()


def api_checks(tua, project, out, sources):
    params = {"path": "src/main.tua", "position": position(sources["main.tua"], '"hit💥"', 2)}
    api = Session(tua, project, "api", out)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        hover = api.result("tua.api/hover", params)
        assert "SignalBus event" in hover["documentation"] and "hp: number" in hover["documentation"], hover
        assert hover["definitions"][0]["path"].endswith("producer.luau"), hover
        refs = api.result("tua.api/references", {**params, "includeDeclaration": True})
        assert len(refs["references"]) == 3 and all(ref["kind"] == "SignalEvent" for ref in refs["references"]), refs
        incomplete = sources["main.tua"] + 'bus:on("pla'
        api.result("tua.api/setOverlay", {"path": "src/main.tua", "source": incomplete})
        completion = api.result("tua.api/completion", {"path": "src/main.tua",
            "position": position(incomplete, 'bus:on("pla', len('bus:on("pla'))})
        assert [item["label"] for item in completion["items"]] == ["player.move"], completion
        api.result("tua.api/clearOverlay", {"path": "src/main.tua"})
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(tua, project, "mcp", out)
    try:
        mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "signal-editor-proof", "version": "1"}})
        hover = mcp.result("tools/call", {"name": "tua_hover", "arguments": params})
        assert not hover["isError"] and "SignalBus event" in hover["structuredContent"]["documentation"], hover
        refs = mcp.result("tools/call", {"name": "tua_references", "arguments": {**params, "includeDeclaration": True}})
        assert not refs["isError"] and len(refs["structuredContent"]["references"]) == 3, refs
        mcp.close()
    except BaseException:
        mcp.abort()
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\n')
    sources = runtime_sources()
    for name, source in sources.items():
        (src / name).write_text(source)
    command(tua, project, out, "format", "fmt")
    command(tua, project, out, "format-check", "fmt", "--check")
    command(tua, project, out, "check", "check")
    sources = {name: (src / name).read_text() for name in sources}
    lsp_checks(tua, project, out, sources)
    api_checks(tua, project, out, sources)
    print("PASS actual adopted Signal graph, UTF-16 navigation/rename, overlays, completion, API/MCP",
          hashlib.sha256(tua.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
