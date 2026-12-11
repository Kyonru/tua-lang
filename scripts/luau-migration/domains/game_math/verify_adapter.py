#!/usr/bin/env python3
"""Actual retained v2 game-math source facts, editor typing and invalidation."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import sys

from verify_native import ROOT, SOURCE, IMPORTED, PROVIDER, NEGATIVE, ALIAS, keys, text
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    definitions = args.definitions.read_text()
    if "export type __TuaGameMath" not in definitions:
        definitions += ALIAS
    report = {}
    def checked(result, clean=True):
        assert result["status"] == "checked" and bool(result["diagnostics"]) != clean, result
        return result
    def query(revision, base, queries=None):
        request = delta(revision, base)
        request.update({"entry": "main.tua", "queries": queries or []})
        return request
    with Session(args.library) as session:
        request = initial({"main.tua": SOURCE, "unrelated.luau": "return 1"}, "main.tua", [], definitions=definitions)
        request["nativeDomains"] = ["game", "love"]
        cold = report["cold"] = checked(session(request))
        expected = [("math", "tau"), ("math", "round"), ("math", "clamp"), ("love.math", "rgb"), ("love.math", "rgba"), ("math", "tau")]
        assert cold["metrics"]["checkedModules"] == ["main.tua"] and cold["metrics"]["gameMathCaptured"]
        facts = cold["mathHelpers"]
        assert keys(facts) == expected
        warm = report["warm"] = checked(session(query(1, 1)))
        assert not warm["metrics"]["checkedModules"] and "gameMathCaptured" not in warm["metrics"] and warm["mathHelpers"] == facts
        editor = report["editor"] = checked(session(query(1, 1, [{"id": "round", "line": 2, "column": 29, "complete": False}])))
        assert "mathHelpers" not in editor and not editor["metrics"]["checkedModules"]
        assert editor["queries"][0]["type"] is not None and "number?" in editor["queries"][0]["type"], editor
        overlay = "-- 🧪 overlay\r\n" + SOURCE.replace('local rounded: number = m.round(-2.25, 1)', 'local rounded: number = m.sign(-2.25)').replace("\n", "\r\n")
        overlay_request = query(2, 1)
        overlay_request["sourceChanges"] = {"main.tua": {"version": 20, "text": overlay}}
        edited = report["overlay"] = checked(session(overlay_request))
        assert edited["metrics"]["checkedModules"] == ["main.tua"] and edited["metrics"]["gameMathCaptured"]
        assert keys(edited["mathHelpers"])[1] == ("math", "sign") and text(overlay, edited["mathHelpers"][1]["span"]) == "sign"
        imported_request = query(3, 2)
        imported_request["sourceChanges"] = {"main.tua": {"version": 21, "text": IMPORTED}, "provider.luau": {"version": 22, "text": PROVIDER}}
        imported_request["edgeChanges"] = [{"from": "main.tua", "literal": "provider", "to": "provider.luau"}]
        imported = report["imported"] = checked(session(imported_request))
        assert set(imported["metrics"]["checkedModules"]) == {"main.tua", "provider.luau"}
        assert keys(imported["mathHelpers"]) == [("math", "round"), ("math", "tau"), ("love.math", "rgba")]
        negative_request = query(4, 3)
        negative_request["sourceChanges"] = {"main.tua": {"version": 23, "text": NEGATIVE}}
        negative_request["edgeChanges"] = [{"from": "main.tua", "literal": "provider", "to": None}]
        negative = report["negative"] = checked(session(negative_request), False)
        assert len({item["span"]["start"][0] for item in negative["diagnostics"]}) == 6, negative
        empty_request = query(5, 4)
        empty_request["sourceChanges"] = {"main.tua": {"version": 24, "text": "local m = math\nreturn m.cos(1)\n"}}
        empty = report["empty"] = checked(session(empty_request))
        assert "mathHelpers" not in empty
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual v2 game math signatures/source facts and cache:", hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
