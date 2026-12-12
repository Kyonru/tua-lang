#!/usr/bin/env python3
"""Use the M1 development-only Tua binary through real CLI and LSP transports."""

import argparse
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import tempfile
import threading
import time

from verify import FIXTURES, query


class Client:
    def __init__(self, binary, cwd, env):
        self.process = subprocess.Popen(
            [str(binary), "lsp"], cwd=cwd, env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        )
        self.responses = queue.Queue()
        self.thread = threading.Thread(target=self.read, daemon=True)
        self.thread.start()
        self.next_id = 0

    def read(self):
        stream = self.process.stdout
        try:
            while True:
                headers = {}
                while line := stream.readline():
                    if line in (b"\r\n", b"\n"):
                        break
                    key, value = line.decode().split(":", 1)
                    headers[key.lower()] = value.strip()
                if not headers:
                    break
                self.responses.put(json.loads(stream.read(int(headers["content-length"]))))
        finally:
            self.responses.put(None)

    def send(self, message):
        data = json.dumps({"jsonrpc": "2.0", **message}).encode()
        self.process.stdin.write(f"Content-Length: {len(data)}\r\n\r\n".encode() + data)
        self.process.stdin.flush()

    def request(self, method, params):
        self.next_id += 1
        request_id = self.next_id
        self.send({"id": request_id, "method": method, "params": params})
        until = time.monotonic() + 30
        while True:
            item = self.responses.get(timeout=max(0.001, until - time.monotonic()))
            if item is None:
                raise RuntimeError("LSP exited while awaiting " + method)
            if "method" in item and "id" in item:
                # Existing client requests (configuration/registration) do
                # not participate in the probe. Return neutral results.
                self.send({"id": item["id"], "result": None})
            elif item.get("id") == request_id:
                assert "error" not in item, item
                return item["result"]

    def notify(self, method, params):
        self.send({"method": method, "params": params})

    def close(self):
        try:
            self.request("shutdown", None)
            self.notify("exit", None)
            self.process.wait(timeout=10)
        finally:
            if self.process.poll() is None:
                self.process.kill()
                self.process.wait(timeout=5)


def verify(binary, project):
    env = {**os.environ, "TUA_LUAU_MIGRATION_SPIKE": "1"}
    src = project / "src"
    src.mkdir()
    for name in ("main.tua", "stats.luau", "legacy.lua"):
        shutil.copyfile(FIXTURES / name, src / name)
    (project / "tua.toml").write_text(
        'source = "src"\nout = "build"\nmain = "main.tua"\n'
        'target = "love11-luajit"\nextension = "tua"\n'
        '\n[[asset_pipelines]]\nname = "never-run-during-analysis"\n'
        'inputs = ["source.asset"]\ncommand = ["./must-not-start"]\n'
        'output = "src/generated"\n',
    )
    # A real configured input and deliberately nonexistent program. The
    # static probe must not attempt to start an asset importer.
    (project / "source.asset").write_text("inert fixture\n")
    checked = subprocess.run(
        [str(binary), "check"], cwd=project, env=env,
        text=True, capture_output=True, timeout=30, check=True,
    )
    cli = json.loads(checked.stdout)
    assert cli["status"] == "checked" and not cli["diagnostics"], cli
    assert not (src / "generated").exists()
    assert cli["imports"]["Stats"] == cli["imports"]["AlsoStats"] == str(src / "stats.luau"), cli

    client = Client(binary, project, env)
    try:
        client.request("initialize", {
            "processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "spike"}],
            "capabilities": {},
        })
        client.notify("initialized", {})
        for name in ("main.tua", "stats.luau", "legacy.lua"):
            path = src / name
            client.notify("textDocument/didOpen", {"textDocument": {
                "uri": path.as_uri(), "languageId": "lua" if name.endswith(".lua") else "tua",
                "version": 1, "text": path.read_text(),
            }})
        main = src / "main.tua"
        field = query(main.read_text(), "field", "game:get().score", len("game:get().s"))
        params = {"textDocument": {"uri": main.as_uri()}, "position": {"line": field["line"], "character": field["column"]}}
        original = client.request("tua/luauMigrationProbe", params)
        assert original["status"] == "checked", original
        for key in ("diagnostics", "imports", "valueUses", "typeUses"):
            assert original[key] == cli[key], (key, original[key], cli[key])
        assert original["queries"][0]["type"] == "number", original
        assert original["queries"][0]["completions"]["score"] == "number", original

        stats = src / "stats.luau"
        disk = stats.read_text()
        revised = disk.replace("score: number", "score: string").replace("score = 7", 'score = "seven"')
        client.notify("textDocument/didChange", {
            "textDocument": {"uri": stats.as_uri(), "version": 2}, "contentChanges": [{"text": revised}],
        })
        overlay = client.request("tua/luauMigrationProbe", params)
        assert overlay["revision"] > original["revision"], overlay
        assert overlay["diagnostics"], overlay
        assert stats.read_text() == disk  # No disk change from analysis.

        # Inert type-function text on an unsaved imported file must never be
        # handed to Luau's semantic frontend, even on a completion request.
        client.notify("textDocument/didChange", {
            "textDocument": {"uri": stats.as_uri(), "version": 3},
            "contentChanges": [{"text": "type function Identity(t)\n  return t\nend\nreturn {}\n"}],
        })
        blocked = client.request("tua/luauMigrationProbe", params)
        assert blocked["status"] == "preflight-rejected", blocked
        assert any(item["origin"] == "target" for item in blocked["diagnostics"]), blocked

        client.notify("textDocument/didChange", {
            "textDocument": {"uri": stats.as_uri(), "version": 4}, "contentChanges": [{"text": disk}],
        })
        restored = client.request("tua/luauMigrationProbe", params)
        assert restored["revision"] > blocked["revision"], restored
        assert restored["status"] == "checked" and not restored["diagnostics"], restored
        assert restored["queries"] == original["queries"], restored
        return {"cli": cli, "lsp": original, "overlay": overlay, "preflight": blocked, "restored": restored}
    finally:
        client.close()


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--binary", type=Path, required=True)
    args.add_argument("--output", type=Path, required=True)
    args = args.parse_args()
    with tempfile.TemporaryDirectory(prefix="tua-luau-core-slice-") as directory:
        report = verify(args.binary.resolve(), Path(directory).resolve())
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("Shared Tua CLI/LSP VFS query, bindings, type uses, diagnostics, overlay and type-function preflight passed")


if __name__ == "__main__":
    main()
