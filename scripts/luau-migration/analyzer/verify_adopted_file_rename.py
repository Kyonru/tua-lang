#!/usr/bin/env python3
"""Actual adopted file-move preview, apply edits in fixture, then run stock runtimes."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from verify_core import Client

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\n'
MAIN = '''--!strict
local P = require("./game/player")
local Q = require('game.player')
local R = require([=[@Game/player]=])
local Legacy = require("legacy")
type Player = typeof(require("./game/player"))
print(P.hp + Q.hp + R.hp + Legacy.hp)
'''.replace("\n", "\r\n")
RAW = '''local Player = require("game.player")
return {hp = Player.hp}
'''

def byte_offset(source, position):
    # Fixture spans contain ASCII only. Preserve CRLF in all source bytes.
    lines = source.splitlines(keepends=True)
    return sum(map(len, lines[:position["line"]])) + position["character"]

def apply(source, edits):
    spans = [(byte_offset(source, edit["range"]["start"]),
              byte_offset(source, edit["range"]["end"]), edit["newText"])
             for edit in edits]
    for start, end, text in sorted(spans, reverse=True):
        source = source[:start] + text + source[end:]
    return source

def run(command, cwd):
    completed = subprocess.run(command, cwd=cwd, text=True, capture_output=True, timeout=50)
    assert completed.returncode == 0, completed
    return {"args": list(map(str, command)), "stdout": completed.stdout, "stderr": completed.stderr}

def verify(tua, puc51, luajit, project):
    src = project / "src"
    (src / "game").mkdir(parents=True, exist_ok=False)
    (project / "tua.toml").write_text(CONFIG)
    (project / ".luaurc").write_text('{"aliases":{"Game":"./src/game"}}')
    main = src / "main.tua"
    raw = src / "legacy.lua"
    old = src / "game/player.tua"
    new = src / "actors/player.luau"
    main.write_bytes(MAIN.encode())
    raw.write_text(RAW)
    old.write_text('print("loaded once")\nreturn {hp = 7}\n')
    (src / "legacy.d.luau").write_text("return {hp = 7}\n")
    (src / "game/keep.luau").write_text("return {}\n")
    env = dict(os.environ)
    env.pop("TUA_LUAU_MIGRATION_SPIKE", None)
    client = Client(tua, project, env)
    report = {}
    try:
        report["init"] = client.request("initialize", {"processId": None, "rootUri": project.as_uri(),
                                                      "capabilities": {}})
        assert report["init"]["capabilities"]["workspace"]["fileOperations"]["willRename"], report["init"]
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": main.as_uri(), "languageId": "tua", "version": 1, "text": MAIN
        }})
        # Overlay lexical shadow must not be edited, even if the literal
        # spelling happens to match an actual requirement.
        overlay = MAIN + 'do\r\n    local require = function(path: string) return path end\r\n    local shadow = require("./game/player")\r\nend\r\n'
        client.notify("textDocument/didChange", {
            "textDocument": {"uri": main.as_uri(), "version": 2},
            "contentChanges": [{"text": overlay}]
        })
        preview = client.request("workspace/willRenameFiles", {"files": [
            {"oldUri": old.as_uri(), "newUri": new.as_uri()}
        ]})
        report["preview"] = preview
        assert main.read_bytes() == MAIN.encode() and raw.read_bytes() == RAW.encode()
        assert old.exists() and not new.exists()
        changes = preview["changes"]
        assert set(changes) == {main.as_uri(), raw.as_uri()}, preview
        assert len(changes[main.as_uri()]) == 4 and len(changes[raw.as_uri()]) == 1, preview
        changed = apply(overlay, changes[main.as_uri()])
        assert 'require("./actors/player")' in changed
        assert "require('actors.player')" in changed
        assert "require([=[actors.player]=])" in changed
        assert 'local shadow = require("./game/player")' in changed
        changed_raw = apply(RAW, changes[raw.as_uri()])
        assert changed_raw == RAW.replace("game.player", "actors.player")
        # Apply preview only to this disposable, explicitly authored fixture.
        # The server remains live to prove a coherent rename/delete/add snapshot.
        main.write_bytes(changed.encode())
        raw.write_bytes(changed_raw.encode())
        new.parent.mkdir()
        old.rename(new)
        client.notify("workspace/didChangeWatchedFiles", {"changes": [
            {"uri": old.as_uri(), "type": 3},
            {"uri": new.as_uri(), "type": 1},
            {"uri": raw.as_uri(), "type": 2},
        ]})
        client.notify("textDocument/didChange", {
            "textDocument": {"uri": main.as_uri(), "version": 3},
            "contentChanges": [{"text": changed}]
        })
        links = client.request("textDocument/documentLink", {
            "textDocument": {"uri": main.as_uri()}
        })
        assert not any(link["target"] == old.as_uri() for link in links), links
        assert sum(link["target"] == new.as_uri() for link in links) == 4, links
        report["postMoveLinks"] = links
        line = next((index, text) for index, text in enumerate(changed.splitlines())
                    if text.startswith("print(P."))
        hover = client.request("textDocument/hover", {
            "textDocument": {"uri": main.as_uri()},
            "position": {"line": line[0], "character": line[1].index("P.hp") + 2}
        })
        assert "number" in hover["contents"]["value"], hover
        report["postMoveHover"] = hover
    finally:
        client.close()
    report["build"] = [run([tua, *args], project)
                       for args in (["fmt"], ["fmt", "--check"], ["check"], ["build"])]
    built = project / "build"
    assert not (built / "game/player.lua").exists()
    assert (built / "actors/player.lua").is_file()
    assert 'require("actors.player")' in (built / "main.lua").read_text()
    for runtime in [puc51, luajit]:
        execution = run([runtime, built / "main.lua"], built)
        assert execution["stdout"] == "loaded once\n28\n", execution
        report["build"].append(execution)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("tua", "puc51", "luajit", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = verify(args.tua.resolve(), args.puc51.resolve(), args.luajit.resolve(), output)
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS adopted read-only file-move preview, applied fixture and stock runtime module identity")


if __name__ == "__main__":
    main()
