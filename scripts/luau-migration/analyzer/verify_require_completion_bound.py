#!/usr/bin/env python3
"""Bounded large-project native require completion; protocol timings, not visible UI."""
import argparse
import json
import os
from pathlib import Path
from verify_require_completion_transports import ApiSession, Client, CONFIG, measure

SOURCE = 'local broad = require("./modules/")\nlocal narrow = require("./modules/item109")\n'
COUNT = 1100
BROAD = {"line": 0, "character": SOURCE.splitlines()[0].rindex('"')}
NARROW = {"line": 1, "character": SOURCE.splitlines()[1].rindex('"')}


def verify_rows(call):
    broad = measure(lambda: call(BROAD))
    result = broad["result"]
    assert result["isIncomplete"] is True, result
    assert len(result["items"]) == 1024, len(result["items"])
    assert {item["label"] for item in result["items"]} == {
        f"./modules/item{number:04}" for number in range(1024)
    }
    narrow = call(NARROW)
    assert narrow["isIncomplete"] is False, narrow
    assert {item["label"] for item in narrow["items"]} == {
        f"./modules/item{number:04}" for number in range(1090, 1100)
    }
    # Keep reproducible timings and count, not ~1,000 repeated JSON items.
    broad.pop("result")
    return {"broad": broad, "itemCount": len(result["items"]),
            "narrow": narrow}


def verify(tua, project):
    src = project / "src"
    (src / "modules").mkdir(parents=True, exist_ok=False)
    (project / "tua.toml").write_text(CONFIG)
    (src / "main.tua").write_text(SOURCE)
    for number in range(COUNT):
        (src / "modules" / f"item{number:04}.luau").write_text("return {}\n")
    report = {"authoredModules": COUNT + 1, "candidateBound": 1024}
    for protocol in ("api", "mcp"):
        session = ApiSession(tua, project, protocol, project)
        try:
            if protocol == "api":
                session.result("tua.api/initialize", {})
                def call(position):
                    return session.result("tua.api/completion", {
                        "path": "src/main.tua", "position": position
                    })
            else:
                session.result("initialize", {"protocolVersion": "2025-11-25",
                               "capabilities": {}, "clientInfo": {"name": "require-bound-test", "version": "1"}})
                def call(position):
                    result = session.result("tools/call", {"name": "tua_completion", "arguments": {
                        "path": "src/main.tua", "position": position
                    }})
                    assert result["isError"] is False, result
                    return result["structuredContent"]
            report[protocol] = verify_rows(call)
            session.close()
        except BaseException:
            session.abort()
            raise

    env = dict(os.environ)
    env.pop("TUA_LUAU_MIGRATION_SPIKE", None)
    uri = (src / "main.tua").as_uri()
    client = Client(tua, project, env)
    try:
        client.request("initialize", {"processId": None, "rootUri": project.as_uri(), "capabilities": {}})
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": uri, "languageId": "tua", "version": 1, "text": SOURCE
        }})
        report["lsp"] = verify_rows(lambda position: client.request("textDocument/completion", {
            "textDocument": {"uri": uri}, "position": position
        }))
    finally:
        client.close()
    assert (src / "main.tua").read_text() == SOURCE
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = verify(args.tua.resolve(), output)
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS actual 1100-module require path cap and exact narrowed prefixes in all transports")


if __name__ == "__main__":
    main()
