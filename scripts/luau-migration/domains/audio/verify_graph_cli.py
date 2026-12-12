#!/usr/bin/env python3
"""Actual adopted LSP Audio Workbench stable source links and overlay parity."""
import argparse
import json
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_core import Client  # noqa: E402


def excerpt(source, range_):
    lines = source.splitlines(keepends=True)
    offsets = []
    for endpoint in ("start", "end"):
        line, column = range_[endpoint]["line"], range_[endpoint]["character"]
        prefix = lines[line].encode("utf-16-le")[:column * 2].decode("utf-16-le")
        offsets.append(sum(map(len, lines[:line])) + len(prefix))
    return source[offsets[0]:offsets[1]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    out = args.evidence.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
    (src / "entry.tua").write_text("return 1\n")
    (src / "factory.luau").write_text("return audioSystem\n")
    source = (HERE / "fixtures/workbench.luau").read_text().replace("audioSystem(config)", "make(config)")
    source = source.replace("--!strict\n", '--!strict\nlocal make = require("factory")\n', 1)
    game = src / "game.tua"
    game.write_text(source)
    client = Client(args.tua.resolve(), project, os.environ.copy())
    report = {}
    try:
        client.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "audio-graph-proof"}], "capabilities": {}})
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": game.as_uri(), "languageId": "tua", "version": 1, "text": source}})
        first = report["graph"] = client.request("tua/audioGraph", {})
        systems = first["graph"]["systems"]
        assert len(systems) == 1, first
        system = systems[0]
        assert system["uri"] == game.as_uri() and excerpt(source, system["range"]) == "make(config)"
        bus = system["busItems"][0]
        assert excerpt(source, bus["range"]) == '"UI:🎵"'
        assert bus["range"]["end"]["character"] - bus["range"]["start"]["character"] == 7
        assert bus["properties"]["volume"] == {"kind": "dynamic", "value": None}
        cue = system["cueItems"][0]
        assert cue["source"]["assetPath"] == "assets/jump.wav" and cue["source"]["loader"] == "love.audio.newSource"
        assert "assets/jump.wav" in excerpt(source, cue["source"]["range"])
        assert system["cueItems"][1]["source"]["kind"] == "computed"
        assert system["cueItems"][1]["source"]["loader"] is None

        edited = "-- unrelated edit\n" + source.replace("assets/jump.wav", "assets/jump2.wav")
        client.notify("textDocument/didChange", {"textDocument": {"uri": game.as_uri(), "version": 2},
            "contentChanges": [{"text": edited}]})
        changed = report["overlay"] = client.request("tua/audioGraph", {})
        newer = changed["graph"]["systems"][0]
        assert newer["id"] == system["id"] and newer["cueItems"][0]["id"] == cue["id"]
        assert newer["cueItems"][0]["source"]["assetPath"] == "assets/jump2.wav"
        assert "assets/jump2.wav" in excerpt(edited, newer["cueItems"][0]["source"]["range"])
        assert changed["analysisRevision"] != first["analysisRevision"]
        client.notify("textDocument/didClose", {"textDocument": {"uri": game.as_uri()}})
        restored = report["restored"] = client.request("tua/audioGraph", {})
        assert restored["graph"] == first["graph"] and game.read_text() == source
    finally:
        client.close()
    (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print("Actual adopted LSP Audio Workbench ranges, stable IDs and overlays PASS")


if __name__ == "__main__":
    main()
