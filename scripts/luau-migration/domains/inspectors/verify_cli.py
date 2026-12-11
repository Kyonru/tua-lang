#!/usr/bin/env python3
"""Actual adopted static state-machine/behavior-tree LSP inspector preview."""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from verify_native import ROOT, SOURCE, IMPORTED, PROVIDER
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_core import Client


def position(source: str, needle: str, offset: int = 0) -> dict:
    index = source.index(needle) + offset
    line = source[:index].rsplit("\n", 1)[-1]
    return {"line": source.count("\n", 0, index), "character": len(line.encode("utf-16-le")) // 2}


def run(tua: Path, project: Path, *args: str):
    result = subprocess.run([str(tua), *args], cwd=project, text=True, capture_output=True, timeout=90)
    assert result.returncode == 0, result
    return {"stdout": result.stdout, "stderr": result.stderr}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    source_path = project / "src/main.tua"
    provider = project / "src/provider.luau"
    source_path.parent.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
    source_path.write_text(SOURCE)
    provider.write_text(PROVIDER)
    report = {"fmt": run(tua, project, "fmt"), "fmtCheck": run(tua, project, "fmt", "--check"), "check": run(tua, project, "check")}
    source = source_path.read_text()
    uri = source_path.as_uri()
    lsp = Client(tua, project, os.environ.copy())
    try:
        lsp.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(), "workspaceFolders": [{"uri": project.as_uri(), "name": "game-inspector"}], "capabilities": {}})
        lsp.notify("initialized", {})
        lsp.notify("textDocument/didOpen", {"textDocument": {"uri": uri, "languageId": "tua", "version": 1, "text": source}})
        def preview(**params):
            return lsp.request("tua/inspect", {"textDocument": {"uri": uri}, **params})
        first = report["all"] = preview()
        assert first["documentVersion"] == 1 and not first["fallbackApplied"]
        assert [item["name"] for item in first["items"]] == ["menu", "tree", "empty", "replaced"], first
        machine, tree, empty, replaced = first["items"]
        assert machine["kind"] == "stateMachine" and machine["initial"] == "closed"
        assert machine["transitions"][1]["from"] == ["settings", "credits"] and machine["transitions"][2]["wildcardFrom"]
        assert tree["kind"] == "behaviorTree" and tree["root"]["kind"] == "selector"
        assert tree["root"]["children"][1]["kind"] == "dynamic"
        assert empty["root"]["kind"] == "repeatN" and replaced["root"]["kind"] == "wait"
        machine_only = report["machineOnly"] = preview(kind="stateMachine")
        assert machine_only["items"] == [machine]
        tree_use = report["treeUse"] = preview(kind="behaviorTree", position=position(source, "menu, tree, empty", len("menu, tr")))
        assert tree_use["items"] == [tree], tree_use
        set_root = report["setRoot"] = preview(kind="behaviorTree", position=position(source, "BT.repeatN", 4))
        assert set_root["items"] == [empty], set_root
        fallback = report["fallback"] = preview(kind="stateMachine", position=position(source, "local fake", 2), fallbackToAll=True)
        assert fallback["fallbackApplied"] and fallback["items"] == [machine]
        overlay = "-- 🧪 overlay\r\n" + source.replace('"main"', '"game"').replace("  leaf,", "  BT.wait(0.5),").replace("\n", "\r\n")
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": overlay}]})
        edited = report["overlay"] = preview()
        assert edited["documentVersion"] == 2 and edited["analysisRevision"] > first["analysisRevision"]
        assert {state["name"] for state in edited["items"][0]["states"]} == {"closed", "game", "settings", "credits"}
        assert edited["items"][1]["root"]["children"][1]["kind"] == "wait"
        assert edited["items"][0]["selectionRange"]["start"]["line"] == machine["selectionRange"]["start"]["line"] + 1
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": uri, "version": 3}, "contentChanges": [{"text": source}]})
        restored = report["restore"] = preview()
        assert restored["documentVersion"] == 3 and restored["items"] == first["items"]
        imported = IMPORTED.replace('require("provider")', 'require("./provider")')
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": uri, "version": 4}, "contentChanges": [{"text": imported}]})
        imported_facts = report["imported"] = preview()
        assert imported_facts["documentVersion"] == 4 and [item["name"] for item in imported_facts["items"]] == ["menu", "tree"]
        assert imported_facts["items"][1]["root"]["kind"] == "wait"
    finally:
        lsp.close()
    path = out / "report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual adopted static game inspector LSP overlay:", hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
