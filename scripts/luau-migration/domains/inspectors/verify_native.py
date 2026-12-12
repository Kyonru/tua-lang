#!/usr/bin/env python3
"""Pinned upstream static state-machine/behavior-tree preview proof."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
PINS = json.loads((ROOT / "scripts/luau-migration/analyzer/pins.json").read_text())

SOURCE = """local make = stateMachine
local menu = make({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "main" },
    { name = "back", from = { "settings", "credits" }, to = "main" },
    { name = "close", from = "*", to = "closed" },
    { name = "loop", from = "main", to = "main" },
  },
})
local config = { initial = "a", events = { { name = "go", from = "a", to = "b" } } }
local dynamic = stateMachine(config)
local BT = BehaviorTree
local leaf = BT.wait(1)
local tree = BT.new(BT.selector({
  BT.sequence({
    BT.condition(function() return true end),
    BT.action(function() return "success" end),
  }),
  leaf,
}))
local empty = BT.new()
local alias = empty
alias:setRoot(BT.repeatN(2, BT.invert(BT.wait(1))))
local replaced = BT.new(BT.wait(2))
replaced = BT.new(BT.wait(3))
replaced:setRoot(BT.wait(4))
local fake = { new = function(v) return v end }
local shadow = fake.new(1)
return { menu, tree, empty, dynamic, shadow, replaced }
"""
PROVIDER = "return { machine = stateMachine, new = BehaviorTree.new, wait = BehaviorTree.wait }\n"
IMPORTED = """local provider = require("provider")
local menu = provider.machine({
  events = { { name = "start", from = "none", to = "ready" } },
})
local tree = provider.new(provider.wait(1))
return { menu, tree }
"""


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def text(source, span):
    lines = source.encode().splitlines(keepends=True)
    def offset(pos):
        return sum(len(line) for line in lines[:pos[0]]) + pos[1]
    return source.encode()[offset(span["start"]):offset(span["end"])].decode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("luau", "luau-lsp", "native-libs", "context", "definitions", "output"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    assert PINS["luau"]["revision"] in args.luau.name
    assert PINS["luau_lsp"]["revision"] in args.luau_lsp.name
    archives = [args.native_libs / f"libLuau.{name}.a" for name in ("Analysis", "Ast", "Config", "Compiler", "VM", "Common")]
    command = ["c++", "-std=c++17", "-O1", "-frtti", "-Wall", "-Wextra", "-Werror",
        "-Wno-unused-parameter", "-Wno-missing-field-initializers", "-I", str(args.context),
        "-isystem", str(args.luau_lsp / "extern/json/include")]
    for name in ("Ast", "Analysis", "Common", "Config", "Compiler", "VM"):
        command += ["-isystem", str(args.luau / name / "include")]
    binary = out / "driver"
    subprocess.run(command + [str(HERE / "verify_native.cpp"), *map(str, archives), "-o", str(binary)], check=True)
    process = subprocess.Popen([str(binary), str(args.definitions)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    report = {"native": {archive.name: sha(archive) for archive in archives}, "definitions": sha(args.definitions), "cases": {}}

    def check(name, source, provider=None):
        request = {"entry": "main.tua", "sources": {"main.tua": source, "unrelated.luau": "return 1"}, "edges": []}
        if provider is not None:
            request["sources"]["provider.luau"] = provider
            request["edges"] = [{"from": "main.tua", "literal": "provider", "to": "provider.luau"}]
        process.stdin.write(json.dumps(request) + "\n")
        process.stdin.flush()
        result = json.loads(process.stdout.readline())
        assert "error" not in result and not result["diagnostics"], result
        report["cases"][name] = {"request": request, "result": result}
        return result

    try:
        cold = check("cold", SOURCE)
        assert cold["checked"] == ["main.tua"]
        machine, = cold["stateMachines"]
        assert machine["name"] == "menu" and machine["initial"] == "closed"
        assert text(SOURCE, machine["nameSpan"]) == "menu"
        assert {state["name"] for state in machine["states"]} == {"closed", "main", "settings", "credits"}
        transitions = machine["transitions"]
        assert [event["event"] for event in transitions] == ["open", "back", "close", "loop"]
        assert transitions[1]["from"] == ["settings", "credits"]
        assert transitions[2]["wildcardFrom"] and not transitions[2]["from"]
        assert transitions[3]["from"] == ["main"] and transitions[3]["to"] == "main"
        assert text(SOURCE, transitions[1]["eventSpan"]) == '"back"'
        tree, empty, replaced = cold["behaviorTrees"]
        assert [tree["name"], empty["name"], replaced["name"]] == ["tree", "empty", "replaced"]
        assert tree["root"]["kind"] == "selector"
        sequence, computed = tree["root"]["children"]
        assert sequence["kind"] == "sequence" and [node["kind"] for node in sequence["children"]] == ["condition", "action"]
        assert computed["kind"] == "dynamic" and text(SOURCE, computed["span"]) == "leaf"
        assert empty["root"]["kind"] == "repeatN" and empty["root"]["children"][0]["kind"] == "invert"
        assert text(SOURCE, replaced["root"]["span"]) == "BT.wait(2)"
        warm = check("warm", SOURCE)
        assert not warm["checked"] and warm["stateMachines"] == cold["stateMachines"] and warm["behaviorTrees"] == cold["behaviorTrees"]
        overlay = "-- 🧪 overlay\r\n" + SOURCE.replace('"main"', '"game"').replace("  leaf,", "  BT.wait(0.5),").replace("\n", "\r\n")
        edited = check("overlay", overlay)
        assert edited["checked"] == ["main.tua"]
        assert {state["name"] for state in edited["stateMachines"][0]["states"]} == {"closed", "game", "credits", "settings"}
        assert edited["behaviorTrees"][0]["root"]["children"][1]["kind"] == "wait"
        assert edited["stateMachines"][0]["nameSpan"]["start"][0] == machine["nameSpan"]["start"][0] + 1
        restored = check("restore", SOURCE)
        assert restored["stateMachines"] == cold["stateMachines"] and restored["behaviorTrees"] == cold["behaviorTrees"]
        imported = check("imported", IMPORTED, PROVIDER)
        assert set(imported["checked"]) == {"main.tua", "provider.luau"}
        assert imported["stateMachines"][0]["initial"] == "none"
        assert imported["behaviorTrees"][0]["root"]["kind"] == "wait"
    finally:
        process.stdin.close()
        assert process.wait() == 0
        path = out / "report.json"
        path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS exact upstream state/BT static preview identity and freshness:", sha(path))


if __name__ == "__main__":
    main()
