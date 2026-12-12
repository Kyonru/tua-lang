#!/usr/bin/env python3
"""Actual v2 retained static game inspector cache and authored source facts."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import sys

from verify_native import ROOT, SOURCE, IMPORTED, PROVIDER, text
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial

QUERY = {"id": "inspect", "line": 0, "column": 0, "complete": False, "operation": "inspect"}


def checked(result):
    assert result["status"] == "checked" and not result["diagnostics"], result
    return result


def check_tree(tree):
    nodes = tree["nodes"]
    seen = set()
    def visit(index, depth=0):
        assert 0 <= index < len(nodes) and index not in seen and depth <= 64
        seen.add(index)
        node = nodes[index]
        for child in node["children"]:
            assert child > index
            visit(child, depth + 1)
        return node
    if tree["root"] is not None:
        assert tree["root"] == 0
        visit(0)
    assert seen == set(range(len(nodes)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    definitions = args.definitions.read_text()
    report = {}
    def query(revision, base, queries):
        request = delta(revision, base)
        request.update({"entry": "main.tua", "queries": queries})
        return request
    with Session(args.library) as session:
        cold = initial({"main.tua": SOURCE, "unrelated.luau": "return 1"}, "main.tua", [], definitions=definitions)
        cold["nativeDomains"] = ["game", "love"]
        result = report["diagnosticCold"] = checked(session(cold))
        assert result["metrics"]["checkedModules"] == ["main.tua"] and "gameInspections" not in result
        request = query(1, 1, [QUERY])
        first = report["first"] = checked(session(request))
        assert not first["metrics"]["checkedModules"] and first["metrics"]["inspectorCaptured"]
        assert first["queries"][0]["details"] == {"kind": "inspect"} and first["queries"][0]["type"] is None
        facts = first["gameInspections"]
        machine, = facts["stateMachines"]
        assert machine["name"] == "menu" and text(SOURCE, machine["nameSpan"]) == "menu"
        assert machine["transitions"][2]["wildcardFrom"]
        tree, empty, replaced = facts["behaviorTrees"]
        for item in facts["behaviorTrees"]:
            check_tree(item)
        assert tree["nodes"][0]["kind"] == "selector" and tree["nodes"][-1]["kind"] == "dynamic"
        assert empty["nodes"][0]["kind"] == "repeatN"
        assert text(SOURCE, replaced["nodes"][0]["span"]) == "BT.wait(2)"
        warm = report["warm"] = checked(session(request))
        assert not warm["metrics"]["checkedModules"] and "inspectorCaptured" not in warm["metrics"]
        assert warm["gameInspections"] == facts
        overlay = "-- 🧪 overlay\r\n" + SOURCE.replace('"main"', '"game"').replace("  leaf,", "  BT.wait(0.5),").replace("\n", "\r\n")
        edited_request = query(2, 1, [QUERY])
        edited_request["sourceChanges"] = {"main.tua": {"version": 20, "text": overlay}}
        edited = report["overlay"] = checked(session(edited_request))
        assert edited["metrics"]["checkedModules"] == ["main.tua"] and edited["metrics"]["inspectorCaptured"]
        inspection = edited["gameInspections"]
        assert inspection["behaviorTrees"][0]["nodes"][-1]["kind"] == "wait"
        assert {state["name"] for state in inspection["stateMachines"][0]["states"]} == {"closed", "game", "settings", "credits"}
        assert text(overlay, inspection["stateMachines"][0]["nameSpan"]) == "menu"
        restored_request = query(3, 2, [QUERY])
        restored_request["sourceChanges"] = {"main.tua": {"version": 21, "text": SOURCE}}
        restored = report["restored"] = checked(session(restored_request))
        assert restored["gameInspections"] == facts
        imported_request = query(4, 3, [QUERY])
        imported_request["sourceChanges"] = {"main.tua": {"version": 22, "text": IMPORTED}, "provider.luau": {"version": 23, "text": PROVIDER}}
        imported_request["edgeChanges"] = [{"from": "main.tua", "literal": "provider", "to": "provider.luau"}]
        imported = report["imported"] = checked(session(imported_request))
        assert set(imported["metrics"]["checkedModules"]) == {"main.tua", "provider.luau"}
        assert imported["gameInspections"]["behaviorTrees"][0]["nodes"][0]["kind"] == "wait"
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual v2 native game inspector cache/overlay:", hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
