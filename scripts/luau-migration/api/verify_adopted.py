#!/usr/bin/env python3
"""Actual stdio API/MCP adopted-project snapshot and privacy qualification.

Only inert fixture sources are created. The analyzer must not execute them.
No installed editor, network server or model service is needed.
"""

import argparse
import hashlib
import json
from pathlib import Path
import select
import subprocess


CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\n'
MAIN = """local dep = require("./dep")
local total: number = dep.score
local result = dep.score
return result
"""
DEP_NUMBER = 'return { score = 7, label = "disk" }\n'
DEP_STRING = 'return { score = "overlay", label = "unsaved", boost = true }\n'
DEP_BOOLEAN = 'return { score = true, label = "refreshed" }\n'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def position(source, needle, within=0, last=False):
    start = (source.rindex(needle) if last else source.index(needle)) + within
    prefix = source[:start]
    return {"line": prefix.count("\n"), "character": len(prefix.rsplit("\n", 1)[-1])}


class Session:
    def __init__(self, executable, project, protocol, evidence):
        self.name = protocol
        self.process = subprocess.Popen(
            [executable, protocol, "--stdio", "--workspace", project],
            cwd=project, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        self.log = (evidence / f"{protocol}.jsonl").open("w", encoding="utf-8")
        self.stderr = evidence / f"{protocol}.stderr"
        self.next_id = 0

    def call(self, method, params=None):
        self.next_id += 1
        request = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            request["params"] = params
        self.log.write(json.dumps({"request": request}, ensure_ascii=False) + "\n")
        self.log.flush()
        self.process.stdin.write((json.dumps(request) + "\n").encode())
        self.process.stdin.flush()
        if not select.select([self.process.stdout], [], [], 90)[0]:
            raise AssertionError(f"{self.name} request timed out: {method}")
        line = self.process.stdout.readline()
        if not line:
            raise AssertionError(f"{self.name} ended without a response to {method}")
        response = json.loads(line)
        self.log.write(json.dumps({"response": response}, ensure_ascii=False) + "\n")
        self.log.flush()
        assert response["jsonrpc"] == "2.0" and response["id"] == self.next_id
        return response

    def result(self, method, params=None):
        response = self.call(method, params)
        assert "error" not in response, (method, response)
        return response["result"]

    def error(self, method, params=None, code=None):
        response = self.call(method, params)
        assert "error" in response, (method, response)
        if code is not None:
            assert response["error"]["code"] == code, response
        return response["error"]

    def close(self):
        if self.process.poll() is None:
            self.result("shutdown")
        self.process.stdin.close()
        self.process.wait(timeout=30)
        self.stderr.write_bytes(self.process.stderr.read())
        self.log.close()
        assert self.process.returncode == 0

    def abort(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait(timeout=10)
        self.stderr.write_bytes(self.process.stderr.read())
        self.log.close()


def api_checks(executable, project, evidence):
    api = Session(executable, project, "api", evidence)
    dep = project / "src/dep.luau"
    main = project / "src/main.tua"
    queried = {"path": "src/main.tua", "position": position(MAIN, "dep.score", 5, last=True)}
    types = []

    def hover(expected):
        result = api.result("tua.api/hover", queried)
        assert result["type"] == expected, result
        types.append((result["analysisRevision"], expected))
        assert "prompt" not in result and "suffix" not in result

    def diagnostics():
        result = api.result("tua.api/diagnostics", {})
        assert result["coverage"] == "upstream-typed"
        return result["diagnostics"]

    def overlay(path, source):
        api.result("tua.api/setOverlay", {"path": path, "source": source})

    def clear(path):
        api.result("tua.api/clearOverlay", {"path": path})

    try:
        init = api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        caps = init["capabilities"]
        assert caps["language"] == "luau" and caps["readOnly"]
        assert {"diagnostics", "hover", "completion", "formatPreview"} <= set(caps["supportedMethods"])
        assert {"semanticFacts", "moduleGraph", "references", "codeActions"} <= set(caps["supportedMethods"])
        summary = api.result("tua.api/projectSummary")
        assert summary["language"] == "luau"
        assert any(path.endswith("dep.luau") for path in summary["files"])
        assert any(path.endswith("main.tua") for path in summary["files"])
        assert diagnostics() == []
        hover("number")

        overlay("src/dep.luau", DEP_STRING)
        hover("string")
        assert any("main.tua" in item["path"] for item in diagnostics())
        dep.write_text(DEP_BOOLEAN)
        hover("string")  # Disk mutation is invisible without refresh.
        api.result("tua.api/refresh")
        hover("string")  # Refresh preserves unsaved dependency overlay.
        clear("src/dep.luau")
        hover("boolean")  # Captured refreshed disk.
        dep.write_text(DEP_NUMBER)
        hover("boolean")
        clear("src/dep.luau")  # Clearing an absent overlay is not a disk scan.
        hover("boolean")
        api.result("tua.api/refresh")
        hover("number")

        incomplete = 'local dep = require("./dep")\nlocal value = dep.\n'
        overlay("src/main.tua", incomplete)
        overlay("src/dep.luau", DEP_STRING)
        completion = api.result("tua.api/completion", {
            "path": "src/main.tua",
            "position": position(incomplete, "dep.", 4),
        })
        items = {item["label"]: item["type"] for item in completion["items"]}
        assert items["score"] == "string" and items["boost"] == "boolean", completion
        clear("src/main.tua")
        clear("src/dep.luau")

        overlay("src/new.luau", 'local value: number = "bad"\nreturn value\n')
        assert any("new.luau" in item["path"] for item in diagnostics())
        clear("src/new.luau")
        assert not (project / "src/new.luau").exists()
        assert diagnostics() == []

        overlay("src/dep.luau", DEP_STRING)
        assert diagnostics()
        overlay(".luaurc", '{"languageMode":"nocheck"}')
        assert diagnostics() == []
        overlay(".luaurc", '{"languageMode":"invalid"}')
        assert any(".luaurc" in item["path"] for item in diagnostics())
        api.error("tua.api/hover", queried)
        clear(".luaurc")
        assert diagnostics()
        clear("src/dep.luau")
        assert diagnostics() == []

        api.error("tua.api/formatPreview", {"path": "src/main.tua"}, -32010)
        api.error("tua.api/completionContext", queried, -32010)
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": True}})
        original = main.read_bytes()
        overlay("src/main.tua", "local values:{number}={1,2}\nreturn values\n")
        preview = api.result("tua.api/formatPreview", {"path": "src/main.tua"})
        assert preview["formatted"] == "local values: { number } = { 1, 2 }\nreturn values\n"
        assert main.read_bytes() == original
        plain = api.result("tua.api/formatPreview", {"path": "src/host.lua"})
        assert plain["formatted"] == "local value = 0x1.fp3\nreturn value\n"
        clear("src/main.tua")
        # The adopted preview is the exact same diagnostic-qualified
        # native edit as LSP and never mutates authored/overlay text.
        typo = "local record = { health = 1 }\nreturn record.Health\n"
        overlay("src/main.tua", typo)
        actions = api.result("tua.api/codeActions", {"path": "src/main.tua"})
        assert actions["applied"] is False
        assert any(edit["newText"] == "health" for action in actions["actions"]
                   for change in action["preview"]["changes"] for edit in change["edits"]), actions
        assert main.read_bytes() == original
        clear("src/main.tua")
        inventory = api.result("tua.api/assetMetadata", {})
        assert "assets" in inventory and "diagnostics" in inventory, inventory
        facts = api.result("tua.api/semanticFacts", {"path": "src/main.tua"})
        assert any(binding["name"] == "total" and binding["type"] == "number" for binding in facts["bindings"]), facts
        graph = api.result("tua.api/moduleGraph", {})
        dep_module = next(module for module in graph["modules"] if module["path"].endswith("dep.luau"))
        assert set(dep_module["exports"]) == {"score", "label"}, graph
        main_module = next(module for module in graph["modules"] if module["path"].endswith("main.tua"))
        assert any(edge["module"] == "./dep" and edge["status"] == "resolved" for edge in main_module["requires"]), graph
        refs = api.result("tua.api/references", queried)
        assert len(refs["references"]) >= 3 and all(ref["kind"] == "TableField" for ref in refs["references"]), refs
        contract = api.result("tua.api/languageContract", {})
        assert "standard Luau syntax" in contract["content"]

        api.error("tua.api/hover", {"path": "../outside.luau", "position": {"line": 0, "character": 0}}, -32602)
        api.error("tua.api/setOverlay", {"path": "outside.luau", "source": "return 1"}, -32602)
        api.error("tua.api/diagnostics", {"path": 1}, -32602)
        api.error("tua.api/hover", {"path": "src/main.tua", "position": {"line": 2**64 - 1, "character": 0}}, -32602)
        api.error("tua.api/hover", {"path": "src/main.tua", "position": {"line": 0, "character": 9999}}, -32602)
        api.error("tua.api/setOverlay", {"path": "src/main.tua", "source": " " * (1024*1024 + 1)}, -32602)
        if (project / "src/link.luau").is_symlink():
            api.error("tua.api/setOverlay", {"path": "src/link.luau", "source": "return 1"}, -32602)
        hover("number")

        overlay("src/main.tua", "type function unsafe() return types.number end\nreturn 1\n")
        assert any("type function" in item["message"].lower() for item in diagnostics())
        api.error("tua.api/completion", {"path": "src/main.tua", "position": {"line": 1, "character": 0}})
        clear("src/main.tua")
        assert diagnostics() == []

        (project / "tua.toml").write_text('source = "src"\n')
        api.error("tua.api/refresh")
        hover("number")  # The active session never silently changes engine.
        (project / "tua.toml").write_text(CONFIG)
        api.close()
    except BaseException:
        api.abort()
        raise
    assert all(next_revision >= revision for (revision, _), (next_revision, _) in zip(types, types[1:]))
    assert main.read_text() == MAIN and dep.read_text() == DEP_NUMBER
    return {"hoverRevisions": types, "requests": api.next_id}


def mcp_checks(executable, project, evidence):
    mcp = Session(executable, project, "mcp", evidence)
    try:
        init = mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "migration-test", "version": "1"}})
        assert init["protocolVersion"] == "2025-11-25"
        tools = mcp.result("tools/list")["tools"]
        names = {tool["name"] for tool in tools}
        assert names == {"tua_project_summary", "tua_refresh", "tua_diagnostics",
                         "tua_format_preview", "tua_hover", "tua_completion", "tua_asset_metadata", "tua_code_actions",
                         "tua_semantic_facts", "tua_module_graph", "tua_references",
                         "tua_language_contract", "tua_completion_context", "tua_validate_completion"}

        def tool(name, arguments, error=False):
            result = mcp.result("tools/call", {"name": name, "arguments": arguments})
            assert result["isError"] == error, result
            return result.get("structuredContent")

        assert tool("tua_diagnostics", {})["diagnostics"] == []
        assert "assets" in tool("tua_asset_metadata", {})
        queried = {"path": "src/main.tua", "position": position(MAIN, "dep.score", 5, last=True)}
        assert tool("tua_hover", queried)["type"] == "number"
        # A completed field prefix still returns actual upstream candidates.
        completed = tool("tua_completion", {"path": "src/main.tua", "position": position(MAIN, "dep.score", 4, last=True)})
        assert any(item["label"] == "score" for item in completed["items"]), completed
        preview = tool("tua_format_preview", {"path": "src/host.lua"})
        assert "0x1.fp3" in preview["formatted"]
        assert any(binding["name"] == "total" and binding["type"] == "number"
                   for binding in tool("tua_semantic_facts", {"path": "src/main.tua"})["bindings"])
        assert tool("tua_module_graph", {})["modules"]
        assert tool("tua_references", queried)["references"]
        tool("tua_format_preview", {"path": "../outside.luau"}, error=True)
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    return {"tools": sorted(names), "requests": mcp.next_id}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    executable = args.tua.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    (src / "main.tua").write_text(MAIN)
    (src / "dep.luau").write_text(DEP_NUMBER)
    (src / "host.lua").write_text("local value=0x1.fp3\nreturn value\n")
    # Valid authored source that would throw if the API ran project Lua.
    (src / "noexecute.luau").write_text('error("TUA_ANALYSIS_MUST_NOT_EXECUTE")\nreturn 1\n')
    outside = out / "outside.luau"
    outside.write_text("return 99\n")
    try:
        (src / "link.luau").symlink_to(outside)
    except OSError:
        pass
    report = {
        "artifactSha256": sha(executable.read_bytes()),
        "api": api_checks(executable, project, out),
        "mcp": mcp_checks(executable, project, out),
    }
    assert outside.read_text() == "return 99\n"
    for protocol in ("api", "mcp"):
        stderr = (out / f"{protocol}.stderr").read_bytes()
        assert b"TUA_ANALYSIS_MUST_NOT_EXECUTE" not in stderr
        report[f"{protocol}LogSha256"] = sha((out / f"{protocol}.jsonl").read_bytes())
    report_path = out / "report.json"
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS adopted API/MCP actual stdio snapshot, capability, and confinement controls")
    print(f"Report SHA-256: {sha(report_path.read_bytes())}")


if __name__ == "__main__":
    main()
