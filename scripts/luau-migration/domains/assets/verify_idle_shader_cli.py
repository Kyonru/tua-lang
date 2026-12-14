#!/usr/bin/env python3
"""Stock LÖVE external shader worker, disconnected module and unsaved refresh."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import sys
import time

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_core import Client

BAD = """vec4 effect(vec4 c, Image t, vec2 uv, vec2 px) {
  float broken = ;
  return c;
}
"""
GOOD = """vec4 effect(vec4 c, Image t, vec2 uv, vec2 px) {
  return c;
}
"""


def wait_publications(client, uris, invalid, evidence):
    remaining = set(uris)
    deadline = time.monotonic() + 25
    while remaining and time.monotonic() < deadline:
        try:
            message = client.responses.get(timeout=max(0.001, deadline - time.monotonic()))
        except queue.Empty:
            break
        assert message is not None, "LSP exited before shader validation"
        evidence.append(message)
        if "method" in message and "id" in message:
            client.send({"id": message["id"], "result": None})
        if message.get("method") != "textDocument/publishDiagnostics":
            continue
        params = message["params"]
        has_error = any(diagnostic.get("code") == "TL2016" for diagnostic in params.get("diagnostics", []))
        if has_error == invalid:
            remaining.discard(params["uri"])
    assert not remaining, (remaining, invalid, evidence[-10:])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--love", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, love, out = args.tua.resolve(), args.love.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    src = project / "src"
    assets = src / "assets"
    assets.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
    anchor = src / "main.tua"
    detached = src / "detached.luau"
    shader = assets / "broken.glsl"
    anchor.write_text("return 1\n")
    detached.write_text('return shader("assets/broken.glsl")\n')
    shader.write_text(BAD)
    client = Client(tua, project, {**os.environ, "TUA_LOVE": str(love)})
    evidence = []
    try:
        client.request("initialize", {
            "processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"name": "idle-shader", "uri": project.as_uri()}],
            "initializationOptions": {"workspaceTrusted": True}, "capabilities": {},
        })
        client.notify("initialized", {})
        # No loader source is opened, imported or explicitly queried.
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": anchor.as_uri(), "languageId": "tua", "version": 1, "text": anchor.read_text()}})
        uris = {shader.as_uri(), detached.as_uri()}
        wait_publications(client, uris, True, evidence)
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": shader.as_uri(), "languageId": "glsl", "version": 1, "text": GOOD}})
        wait_publications(client, uris, False, evidence)
        assert shader.read_text() == BAD and detached.read_text() == 'return shader("assets/broken.glsl")\n'
    finally:
        client.close()
        (out / "lsp.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
    print("PASS stock LÖVE idle disconnected shader validation/overlay:", hashlib.sha256((out / "lsp.json").read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
