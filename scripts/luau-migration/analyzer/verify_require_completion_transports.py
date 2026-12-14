#!/usr/bin/env python3
"""Actual adopted read-only API/MCP and LSP require completion through one resolver."""
import argparse
import json
import os
from pathlib import Path
import sys
import time
from statistics import median
from verify_core import Client

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "api"))
from verify_adopted import Session as ApiSession

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\n'
SOURCE = 'local player = require("./p")\n'
CASE = [
    ("relative", SOURCE, "./p", "./player", '"./player"'),
    ("alias", 'local stats = require("@data/")\n', "@data/", "@Data/stats", '"@Data/stats"'),
    ("type-only", 'type Player = typeof(require("./c"))\n', "./c", "./contracts", '"./contracts"'),
    ("empty", 'local player = require("")\n', "", "player", '"player"'),
    ("broken", 'local player = require("./p\n', "./p", "./player", '"./player"'),
]


def cursor(source, prefix):
    quote = source.index('require("') + len("require(")
    return {"line": 0, "character": quote + 1 + len(prefix)}


def source_range(source, span):
    assert span["start"]["line"] == span["end"]["line"] == 0, span
    return source[span["start"]["character"]:span["end"]["character"]]


def verify_items(items, source, prefix, expected, spelling, lsp=False):
    fact = next(item for item in items if item["label"] == expected)
    token = '"' + prefix
    if source[cursor(source, prefix)["character"]:].startswith('"'):
        token += '"'
    if lsp:
        assert fact["textEdit"]["newText"] == spelling, fact
        assert source_range(source, fact["textEdit"]["range"]) == token, fact
    else:
        assert fact["kind"] == "require-path" and fact["type"] is None, fact
        assert fact["insertText"] == spelling, fact
        assert source_range(source, fact["range"]) == token, fact


def measure(call):
    values = []
    last = None
    for _ in range(7):
        start = time.monotonic_ns()
        result = call()
        values.append((time.monotonic_ns() - start) / 1_000_000)
        if last is not None:
            assert result == last, result
        last = result
    return {"firstMs": values[0], "warmMedianMs": median(values[1:]),
            "samplesMs": values, "result": last}


def verify(tua, project):
    src = project / "src"
    (src / "data").mkdir(parents=True, exist_ok=False)
    (project / "tua.toml").write_text(CONFIG)
    (project / ".luaurc").write_text('{"aliases":{"Data":"./src/data"}}')
    (src / "player.tua").write_text("return {hp = 7}\n")
    (src / "data/stats.luau").write_text("return {score = 7}\n")
    (src / "contracts.d.luau").write_text("export type Actor = {hp: number}\nreturn {}\n")
    (src / "main.tua").write_text(SOURCE)
    # Separate paths let read-only MCP verify all source contexts without
    # assuming a mutation or overlay capability it does not expose.
    paths = {}
    for name, source, prefix, expected, spelling in CASE:
        path = "src/" + name + ".tua"
        (project / path).write_text(source)
        paths[name] = path
    # The project intentionally contains multiple incomplete literal sites.
    # This is normal editor recovery, not a strict-build claim.
    originals = {path: (project / path).read_bytes() for path in paths.values()}
    report = {}
    for protocol in ("api", "mcp"):
        session = ApiSession(tua, project, protocol, project)
        try:
            if protocol == "api":
                session.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
                def completion(params):
                    return session.result("tua.api/completion", params)
            else:
                session.result("initialize", {"protocolVersion": "2025-11-25",
                               "capabilities": {}, "clientInfo": {"name": "require-path-test", "version": "1"}})
                def completion(params):
                    result = session.result("tools/call", {"name": "tua_completion", "arguments": params})
                    assert result["isError"] is False, result
                    return result["structuredContent"]
            rows = {}
            for name, source, prefix, expected, spelling in CASE:
                params = {"path": paths[name], "position": cursor(source, prefix)}
                result = completion(params)
                assert result["isIncomplete"] is False, result
                verify_items(result["items"], source, prefix, expected, spelling)
                rows[name] = result
            rows["warm"] = measure(lambda: completion({
                "path": paths["relative"], "position": cursor(SOURCE, "./p")
            }))
            report[protocol] = rows
            session.close()
        except BaseException:
            session.abort()
            raise

    env = dict(os.environ)
    env.pop("TUA_LUAU_MIGRATION_SPIKE", None)
    client = Client(tua, project, env)
    try:
        init = client.request("initialize", {"processId": None, "rootUri": project.as_uri(),
                                             "capabilities": {}})
        client.notify("initialized", {})
        rows = {"init": init}
        for name, source, prefix, expected, spelling in CASE:
            uri = (project / paths[name]).as_uri()
            client.notify("textDocument/didOpen", {"textDocument": {
                "uri": uri, "languageId": "tua", "version": 1, "text": source
            }})
            params = {"textDocument": {"uri": uri}, "position": cursor(source, prefix)}
            result = client.request("textDocument/completion", params)
            assert result["isIncomplete"] is False, result
            verify_items(result["items"], source, prefix, expected, spelling, lsp=True)
            rows[name] = result
        # Warm protocol comparison only; does not measure visible UI time.
        params = {"textDocument": {"uri": (project / paths["relative"]).as_uri()},
                  "position": cursor(SOURCE, "./p")}
        rows["warm"] = measure(lambda: client.request("textDocument/completion", params))
        report["lsp"] = rows
    finally:
        client.close()
    for path, original in originals.items():
        assert (project / path).read_bytes() == original
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = verify(args.tua.resolve(), output)
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS actual adopted require completion API/MCP/LSP exact read-only token edits")


if __name__ == "__main__":
    main()
