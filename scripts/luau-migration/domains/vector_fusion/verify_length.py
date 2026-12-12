#!/usr/bin/env python3
"""Actual native and adopted CLI/LSP/API Vec2 length diagnostics and fixes."""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from verify_native import ROOT
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session as NativeSession, delta
from verify_editor_intelligence import initial
from verify_core import Client
sys.path.insert(0, str(ROOT / "scripts/luau-migration/api"))
from verify_adopted import Session as ApiSession

SOURCE = """local v = vec2(3, 4)
local a = #v
local b = #-v
local c = #(v + v)
local d = # -- preserve authored note
  v
type Erased = typeof(#v)
local count = #{ 1, 2, 3 }
local text = #"plain"
type Vec2 = { number }
local shadow: Vec2 = { 1, 2 }
local shadowCount = #shadow
return a, b, c, d, count, text, shadowCount
"""


def run(command, cwd):
    result = subprocess.run(list(map(str, command)), cwd=cwd, text=True, capture_output=True, timeout=90)
    assert result.returncode == 0, result
    return {"stdout": result.stdout, "stderr": result.stderr}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--tua", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    report = {}
    definitions = args.definitions.read_text()
    with NativeSession(args.library) as session:
        facts = initial({"main.tua": SOURCE}, "main.tua", [], definitions=definitions)
        facts["nativeDomains"] = ["game", "love"]
        checked = report["native"] = session(facts)
        assert checked["status"] == "checked", checked
        warnings = [warning for warning in checked["diagnostics"] if warning.get("code") == "TuaVectorLength"]
        assert len(warnings) == 4 and all(warning["severity"] == "warning" for warning in warnings), checked
        query = delta(1, 1)
        query.update({"entry": "main.tua", "queries": [{"id": "actions", "line": 1, "column": 10, "complete": False, "operation": "code-actions"}]})
        actions = report["nativeActions"] = session(query)
        assert actions["status"] == "checked" and not actions["metrics"]["checkedModules"], actions
        fixes = [action for action in actions["queries"][0]["details"]["actions"] if action["category"] == "vector-length"]
        assert [fix["edits"][0]["newText"] for fix in fixes] == ["v.length", "(-v).length", "(v + v).length"], fixes
        overlay = delta(2, 1)
        overlay.update({"entry": "main.tua", "queries": query["queries"], "sourceChanges": {"main.tua": {"version": 20,
            "text": "-- 🧪 overlay\r\n" + SOURCE.replace("local a = #v", "local a = v.length").replace("\n", "\r\n")}}})
        changed = report["nativeOverlay"] = session(overlay)
        warnings = [item for item in changed["diagnostics"] if item.get("code") == "TuaVectorLength"]
        assert len(warnings) == 3 and changed["metrics"]["checkedModules"] == ["main.tua"], changed
    with NativeSession(args.library) as session:
        imported = initial({"main.tua": 'local v = require("provider")\nreturn #v\n', "provider.luau": "return vec2(3,4)\n"},
            "main.tua", [], definitions=definitions, edges=[{"from": "main.tua", "literal": "provider", "to": "provider.luau"}])
        imported["nativeDomains"] = ["game", "love"]
        result = report["imported"] = session(imported)
        assert len([warning for warning in result["diagnostics"] if warning.get("code") == "TuaVectorLength"]) == 1
    if args.tua:
        tua = args.tua.resolve()
        root = out / "project"
        src = root / "src"
        src.mkdir(parents=True)
        config = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n'
        (root / "tua.toml").write_text(config)
        path = src / "main.tua"
        path.write_text(SOURCE)
        report["format"] = run([tua, "fmt"], root)
        report["formatCheck"] = run([tua, "fmt", "--check"], root)
        report["check"] = run([tua, "check"], root)
        assert (report["check"]["stdout"] + report["check"]["stderr"]).count("TL4060") == 4, report["check"]
        source = path.read_text()
        def range_for(text, spelling):
            index = text.index(spelling)
            prefix = text[:index]
            line, column = prefix.count("\n"), len(prefix.rsplit("\n", 1)[-1].encode("utf-16-le")) // 2
            return {"start": {"line": line, "character": column}, "end": {"line": line, "character": column + len(spelling)}}
        lsp = Client(tua, root, os.environ.copy())
        uri = path.as_uri()
        try:
            lsp.request("initialize", {"processId": os.getpid(), "rootUri": root.as_uri(), "workspaceFolders": [{"uri": root.as_uri(), "name": "vector-length"}], "capabilities": {}})
            lsp.notify("initialized", {})
            lsp.notify("textDocument/didOpen", {"textDocument": {"uri": uri, "languageId": "tua", "version": 1, "text": source}})
            def code_actions(text):
                return lsp.request("textDocument/codeAction", {"textDocument": {"uri": uri}, "range": range_for(text, "#-v"), "context": {"diagnostics": [], "only": ["quickfix"]}})
            first = report["lspActions"] = code_actions(source)
            assert any(edit["newText"] == "(-v).length" for action in first for edits in action.get("edit", {}).get("changes", {}).values() for edit in edits), first
            ignored = source.replace("local b =", "-- tua-ignore-next-line TL4060\nlocal b =")
            lsp.notify("textDocument/didChange", {"textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": ignored}]})
            suppressed = report["lspIgnored"] = code_actions(ignored)
            assert not any("length" in action["title"] for action in suppressed), suppressed
        finally:
            lsp.close()
        api = ApiSession(str(tua), str(root), "api", out)
        try:
            api.result("tua.api/initialize", {"capabilities": {"sourceContext": True}})
            actions = report["apiActions"] = api.result("tua.api/codeActions", {"path": "src/main.tua"})
            assert actions["applied"] is False
            assert any(edit["newText"] == "(-v).length" for action in actions["actions"] for change in action["preview"]["changes"] for edit in change["edits"]), actions
        finally:
            api.close()
        mcp = ApiSession(str(tua), str(root), "mcp", out)
        try:
            mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "vector-length-fixture", "version": "1"}})
            response = report["mcpActions"] = mcp.result("tools/call", {"name": "tua_code_actions", "arguments": {"path": "src/main.tua"}})
            assert not response["isError"]
            actions = response["structuredContent"]
            assert any(edit["newText"] == "(-v).length" for action in actions["actions"] for change in action["preview"]["changes"] for edit in change["edits"]), actions
        finally:
            mcp.close()
        assert path.read_text() == source
        (root / "tua.toml").write_text(config + "\n[diagnostics]\nrules = false\n")
        disabled = report["disabled"] = run([tua, "check"], root)
        assert "TL4060" not in disabled["stdout"] + disabled["stderr"], disabled
    result = out / "report.json"
    result.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS vector length nominal diagnostic/config/quickfix:", hashlib.sha256(result.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
