#!/usr/bin/env python3
"""Actual upstream diagnostic-qualified safe edit proposals."""

import argparse
import json
from pathlib import Path
from verify_delta import Session, delta
from verify_editor_intelligence import initial, checked

SOURCE = """--!strict
local unused = 1
local sideEffect = print("keep")
local dep = require("./dep")
local function unusedFunction(): number
    return 1
end
local actor = { health = 10 }
local value = actor.Health
print(value)
local clash = 1
local _clash = 2
print(_clash)
"""
POLICY = {"enabled": (1 << 7) | (1 << 8) | (1 << 9), "fatal": 0,
          "lintErrors": False, "typeErrors": True, "globals": []}
QUERY = {"id": "actions", "line": 0, "column": 0, "complete": False, "operation": "code-actions"}


def byte_offset(source, position):
    line, column = position
    lines = source.encode().splitlines(keepends=True)
    return sum(len(line) for line in lines[:line]) + column


def text(source, span):
    return source.encode()[byte_offset(source, span["start"]):byte_offset(source, span["end"])].decode()


def apply(source, edit):
    data = source.encode()
    first = byte_offset(source, edit["span"]["start"])
    last = byte_offset(source, edit["span"]["end"])
    return (data[:first] + edit["newText"].encode() + data[last:]).decode()


def verify(library):
    sources = {"main.tua": SOURCE, "dep.tua": 'print("module side effect")\nreturn {}\n'}
    request = initial(sources, "main.tua", [QUERY], edges=[{"from": "main.tua", "literal": "./dep", "to": "dep.tua"}])
    request["diagnosticPolicy"] = POLICY
    report = {}
    with Session(library) as session:
        report["initial"] = session(request)
        actions = checked(report["initial"])["actions"]["details"]["actions"]
        titles = {action["title"]: action for action in actions}
        typo = titles["Change 'Health' to 'health'"]["edits"][0]
        assert text(SOURCE, typo["span"]) == "Health" and typo["newText"] == "health"
        assert "Remove unused local 'sideEffect'" not in titles
        assert "Prefix 'clash' with '_'" not in titles
        pure = titles["Remove unused local 'unused'"]["edits"][0]
        assert text(SOURCE, pure["span"]) == "local unused = 1"
        require = titles["Remove unused import binding 'dep' (keep require)"]["edits"][0]
        assert text(SOURCE, require["span"]) == "local dep = "
        assert 'require("./dep")' in apply(SOURCE, require)
        assert 'print("keep")' in apply(SOURCE, require)
        assert all(action["category"] == "unused-prefix" for action in actions if action["safeForFixAll"])
        warm=delta(1,1)
        warm.update({"entry":"main.tua","queries":[QUERY],"allowIncomplete":True})
        report["warm"]=session(warm)
        assert checked(report["warm"]) == checked(report["initial"]) and not report["warm"]["metrics"]["checkedModules"]

        changed = delta(2,1)
        changed.update({"entry":"main.tua","queries":[QUERY],"allowIncomplete":True,
                        "sourceChanges":{"main.tua":{"version":3,"text":apply(SOURCE,typo)}}})
        report["afterFix"]=session(changed)
        after=report["afterFix"]
        assert after["status"]=="checked" and after["acceptedRevision"]==2
        assert not any(action["category"]=="property-typo" for action in after["queries"][0]["details"]["actions"])
        assert not any("Health" in diagnostic["message"] for diagnostic in after["diagnostics"])

    with Session(library) as session:
        disabled=dict(request)
        disabled["diagnosticPolicy"]={**POLICY,"enabled":0,"typeErrors":False}
        report["disabled"]=session(disabled)
        assert not checked(report["disabled"])["actions"]["details"]["actions"]
    return report


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True)
    args=parser.parse_args()
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library),indent=2)+"\n")
    print("Actual native lint/type edits preserve runtime require calls and warm policy qualification")


if __name__=="__main__":
    main()
