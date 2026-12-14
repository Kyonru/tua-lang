#!/usr/bin/env python3
"""Actual fixed ObjectPool schema navigation and source-owned wrapping assist."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import sys

from verify_graph import ROOT, query, run
from verify_delta import Session
from verify_editor_intelligence import initial
from verify_core import Client
sys.path.insert(0, str(ROOT / "scripts/luau-migration/api"))
from verify_adopted import Session as ApiSession

SOURCE = '''local Bullet = {}
function Bullet.new()
  return {hp = 100}
end
local first = Bullet.new()
local second = Bullet.new()
local p = objectPool({
  create = function()
    return {hp = 20}
  end,
  reset = function(item)
    item.hp = 0
  end,
})
local config = {
  create = function()
    return {hp = 10}
  end,
  initial = 4,
}
local q = objectPool(config)
return {first = first, second = second, p = p, q = q}
'''

DYNAMIC_PROVIDER = '''local Tag = ECS.component("Tag")
local schema = {count = "number"}
local Dynamic = ECS.component("Dynamic", schema)
local Typed = ECS.component("Typed", {hp = "number"})
return {Tag = Tag, Dynamic = Dynamic, Typed = Typed}
'''
DYNAMIC_MAIN = '''local C = require("component")
local world = ECS.world()
local system = ECS.system(world, {C.Tag, C.Typed, C.Dynamic}, function(entity, tag, typed, dynamic)
  local hp: number = typed.hp
  local mustFail: number = tag
end)
return system
'''


def position(source, needle, occurrence=0):
    at = -1
    for _ in range(occurrence + 1):
        at = source.index(needle, at + 1)
    prefix = source[:at]
    return prefix.count("\n"), len(prefix.rsplit("\n", 1)[-1].encode())


def native(args, report):
    definitions = args.definitions.read_text()
    def check(source, queries, others=None, edges=None):
        with Session(args.library.resolve()) as session:
            request = initial({"main.tua": source, **(others or {})}, "main.tua", queries,
                definitions=definitions, edges=edges or [])
            request["nativeDomains"] = ["ecs", "game", "love"]
            response = session(request)
            assert response["status"] == "checked", response
            return response

    fields = [("create", 0), ("reset", 0), ("create", 1), ("initial", 0)]
    queries = []
    for i, (field, occurrence) in enumerate(fields):
        line, col = position(SOURCE, field + " =", occurrence)
        queries.append({"id": str(i), "operation": "definition", "line": line, "column": col + 1, "complete": False})
    queries.extend(query("code-actions"))
    response = report["native"] = check(SOURCE, queries)
    actual = [item["schemaField"] for item in response["queries"][:4]]
    assert [item["field"] for item in actual] == [field for field, _ in fields]
    assert "hp: number" in actual[0]["type"] and "hp: number" in actual[1]["type"]
    assert actual[3]["type"] == "number"
    wraps = response["queries"][-1]["details"]["poolWraps"]
    assert len(wraps) == 2 and all(item["constructor"] == "Bullet.new()" and item["poolName"] == "bulletPool" for item in wraps)
    negative = '''local objectPool = function(options) return options end
local fake = objectPool({create = function() return {} end})
local Bullet = {new = function() return {} end}
local first = Bullet.new()
local second = Bullet.new()
return fake
'''
    line, col = position(negative, "create =")
    shadow = report["shadow"] = check(negative,
        [{"id": "field", "operation": "definition", "line": line, "column": col, "complete": False}, *query("code-actions")])
    assert "schemaField" not in shadow["queries"][0] and not shadow["queries"][1]["details"]["poolWraps"], shadow
    line, col = position(DYNAMIC_MAIN, "typed.hp")
    dynamic = report["dynamic"] = check(DYNAMIC_MAIN,
        [*query("ecs-graph"), {"id": "typed", "line": line, "column": col + 6, "complete": False}],
        {"component.luau": DYNAMIC_PROVIDER}, [{"from": "main.tua", "literal": "component", "to": "component.luau"}])
    assert dynamic["queries"][1]["type"] == "number", dynamic
    errors = [item for item in dynamic["diagnostics"] if item.get("severity", "error") == "error"]
    assert any("unknown" in item["message"].lower() and "number" in item["message"].lower() for item in errors), errors
    components = {item["name"]: item for item in dynamic["ecsGraphs"]["component.luau"]["components"]}
    assert not components["Tag"]["fields"] and not components["Dynamic"]["fields"]
    uses = dynamic["ecsGraphs"]["main.tua"]["systems"][0]["components"]
    assert [item["identity"] for item in uses] == [components[name]["identity"] for name in ("Tag", "Typed", "Dynamic")]


def editor(args, report):
    root = args.out / "project"
    root.mkdir()
    src = root / "src"
    src.mkdir()
    path = src / "main.tua"
    path.write_text(SOURCE)
    (root / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\n')
    tua = args.tua.resolve()
    report["fmt"] = run([tua, "fmt"], root)
    report["fmtCheck"] = run([tua, "fmt", "--check"], root)
    text = path.read_text()
    lsp = Client(tua, root, os.environ.copy())
    start, col = position(text, "Bullet.new()", 1)
    selected = {"start": {"line": start, "character": col}, "end": {"line": start, "character": col + len("Bullet.new()")}}
    line, column = position(text, "create =", 1)
    query_params = {"textDocument": {"uri": path.as_uri()}, "position": {"line": line, "character": column + 1}}
    try:
        lsp.request("initialize", {"processId": os.getpid(), "rootUri": root.as_uri(),
            "workspaceFolders": [{"uri": root.as_uri(), "name": "pool-editor"}], "capabilities": {}})
        lsp.notify("initialized", {})
        lsp.notify("textDocument/didOpen", {"textDocument": {"uri": path.as_uri(), "languageId": "tua", "version": 1, "text": text}})
        hover = report["hover"] = lsp.request("textDocument/hover", query_params)
        assert "(field) create:" in hover["contents"]["value"] and "hp: number" in hover["contents"]["value"], hover
        definition = report["definition"] = lsp.request("textDocument/definition", query_params)
        assert definition["uri"] == "tua:/builtins/ObjectPoolOptions.create.luau", definition
        document = report["builtin"] = lsp.request("tua/builtinDocument", {"uri": definition["uri"]})
        assert "ObjectPoolOptions<T>" in document and "read create: () -> T" in document
        target = definition["range"]
        line_text = document.splitlines()[target["start"]["line"]]
        assert line_text[target["start"]["character"]:target["end"]["character"]] == "create"
        actions = report["actions"] = lsp.request("textDocument/codeAction", {"textDocument": {"uri": path.as_uri()},
            "range": selected, "context": {"diagnostics": [], "only": ["quickfix"]}})
        action = next(action for action in actions if action["title"] == "Create objectPool for repeated `Bullet.new()`")
        edits = action["edit"]["changes"][path.as_uri()]
        assert len(edits) == 2 and any(edit["newText"] == "bulletPool:acquire()" for edit in edits)
    finally:
        lsp.close()
    for protocol in ("api", "mcp"):
        api = ApiSession(str(tua), str(root), protocol, args.out)
        try:
            params = {"path": "src/main.tua", "position": {"line": line, "character": column + 1}}
            if protocol == "api":
                api.result("tua.api/initialize", {"capabilities": {"sourceContext": True}})
                result = report["apiHover"] = api.result("tua.api/hover", params)
                actions = report["apiActions"] = api.result("tua.api/codeActions", {"path": "src/main.tua"})
            else:
                api.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "pool-editor", "version": "1"}})
                result = report["mcpHover"] = api.result("tools/call", {"name": "tua_hover", "arguments": params})["structuredContent"]
                actions = report["mcpActions"] = api.result("tools/call", {"name": "tua_code_actions", "arguments": {"path": "src/main.tua"}})["structuredContent"]
            assert any(item.get("uri") == definition["uri"] for item in result["definitions"]), result
            assert any(action["title"].startswith("Create objectPool for repeated") for action in actions["actions"]), actions
        finally:
            api.close()
    assert path.read_text() == text
    # Apply only this inert fixture's proven edit, then check the actual
    # standard formatter/check/build pipeline.
    def offset(pos):
        lines = text.splitlines(keepends=True)
        return sum(map(len, lines[:pos["line"]])) + pos["character"]
    for edit in sorted(edits, key=lambda edit: offset(edit["range"]["start"]), reverse=True):
        a, b = offset(edit["range"]["start"]), offset(edit["range"]["end"])
        text = text[:a] + edit["newText"] + text[b:]
    path.write_text(text)
    report["editFmt"] = run([tua, "fmt", "--check"], root)
    report["editCheck"] = run([tua, "check"], root)
    report["editBuild"] = run([tua, "build"], root)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--definitions", type=Path, required=True)
    parser.add_argument("--tua", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=False)
    report = {"library": hashlib.sha256(args.library.read_bytes()).hexdigest()}
    native(args, report)
    if args.tua:
        editor(args, report)
    result = args.out / "report.json"
    result.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual pool schema/wrapper/dynamic ECS identity:", hashlib.sha256(result.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
