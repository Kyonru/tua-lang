#!/usr/bin/env python3
"""Actual read-only native model context and candidate validation transports."""
import argparse
import json
import os
from pathlib import Path
import sys

from verify_adopted import Session

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "analyzer"))
from verify_core import Client  # noqa: E402

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "lua51"\n'
SOURCE = "local score = 4\nlocal total: number = \nreturn total\n"
POSITION = {"line": 1, "character": len("local total: number = ")}


def checks(context, validate):
    first = context()
    assert first == context(), "context must be deterministic on the same revision"
    assert "Standard Luau syntax" in first["prompt"], first
    assert "score: number" in first["prompt"], first
    assert first["prompt"].endswith("local total: number = "), first
    assert "return total" in first["suffix"]
    keys = ("contextId", "analysisRevision", "contextBytes", "sourceFingerprint", "position")
    request = {key: first[key] for key in keys}
    def candidate(text):
        return validate(request | {"candidate": text})
    accepted = candidate("(score :: number) + 2")
    assert accepted["status"] == "accepted", accepted
    wrong = candidate('"wrong"')
    assert wrong["status"] == "rejected" and wrong["reason"] == "new_error", wrong
    invalid = candidate("buffer.create(4)")
    assert invalid["status"] == "rejected", invalid
    fence = candidate("```lua\n1\n```")
    assert fence["reason"] == "markdown_fence", fence
    stale = validate(request | {"analysisRevision": first["analysisRevision"] + 1, "candidate": "1"})
    assert stale["reason"] == "stale", stale
    return {"contextBytes": first["contextBytes"], "accepted": accepted,
            "wrong": wrong, "unsupported": invalid, "fence": fence, "stale": stale}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--evidence", required=True, type=Path)
    args = parser.parse_args()
    tua, root = args.tua.resolve(), args.evidence.resolve()
    root.mkdir(parents=True, exist_ok=False)
    project = root / "project"
    (project / "src").mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    source = project / "src/main.tua"
    source.write_text(SOURCE)
    report = {}
    params = {"path": "src/main.tua", "position": POSITION}
    for protocol in ("api", "mcp"):
        session = Session(tua, project, protocol, root)
        try:
            if protocol == "api":
                session.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
                session.error("tua.api/completionContext", params, -32010)
                session.result("tua.api/initialize", {"capabilities": {"sourceContext": True}})
                assert "standard Luau syntax" in session.result("tua.api/languageContract", {})["content"]
                report[protocol] = checks(
                    lambda: session.result("tua.api/completionContext", params),
                    lambda request: session.result("tua.api/validateCompletion", request | {"path": params["path"]}),
                )
            else:
                session.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "model-context-test", "version": "1"}})
                def tool(name, arguments):
                    result = session.result("tools/call", {"name": name, "arguments": arguments})
                    assert result["isError"] is False, result
                    return result["structuredContent"]
                assert "standard Luau syntax" in tool("tua_language_contract", {})["content"]
                report[protocol] = checks(
                    lambda: tool("tua_completion_context", params),
                    lambda request: tool("tua_validate_completion", request | {"path": params["path"]}),
                )
            session.close()
        except BaseException:
            session.abort()
            raise
    client = Client(tua, project, dict(os.environ))
    try:
        client.request("initialize", {"processId": None, "rootUri": project.as_uri(), "capabilities": {}})
        client.notify("initialized", {})
        doc = {"uri": source.as_uri()}
        client.notify("textDocument/didOpen", {"textDocument": doc | {"languageId": "tua", "version": 1, "text": SOURCE}})
        params = {"textDocument": doc, "documentVersion": 1, "position": POSITION, "contextBytes": 4096}
        report["lsp"] = checks(
            lambda: client.request("tua/inlineCompletionContext", params),
            lambda request: client.request("tua/validateInlineCompletion", request | {"textDocument": doc, "documentVersion": 1}),
        )
        client.close()
    except BaseException:
        if client.process.poll() is None:
            client.process.kill()
            client.process.wait(timeout=5)
        raise
    assert source.read_text() == SOURCE
    assert not (project / "build").exists()
    report["status"] = "pass"
    (root / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
