#!/usr/bin/env python3
"""Upstream static function identities and bounded incremental call hierarchy."""

import argparse
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial, query

DEP = """--!strict
local function attack(amount: number): number
    return amount
end
local Actor = {}
function Actor:move(dx: number): number
    return attack(dx)
end
local apply = function(value: number): number
    return attack(value)
end
local exports = { callback = function(value: number): number
    return attack(value)
end }
return {attack=attack, Actor=Actor, apply=apply, callback=exports.callback}
"""

MAIN = """--!strict
local dep = require("./dep")
local function run(): number
    return dep.attack(1)+dep.apply(2)+dep.Actor:move(3)+dep.callback(4)
end
return run()
"""

SIBLING = """--!strict
local d = require("./dep")
local function callSibling(dynamic: any): number
    dynamic.attack(99)
    local marker = "🧪"; return d.attack(5)
end
local other = {attack = function(value: number) return value end}
local function unrelated(): number
    return other.attack(3)
end
return {callSibling, unrelated}
""".replace("\n", "\r\n")

EDGES = [
    {"from": "main.tua", "literal": "./dep", "to": "dep.tua"},
    {"from": "sibling.luau", "literal": "./dep", "to": "dep.tua"},
]


def text(source, span):
    start, end = span["start"], span["end"]
    assert start[0] == end[0], span
    return source.encode().split(b"\n")[start[0]][start[1]:end[1]].decode()


def details(response):
    return {name: reply["details"] for name, reply in checked(response).items()}


def verify(library):
    sources = {
        "dep.tua": DEP, "main.tua": MAIN, "sibling.luau": SIBLING,
        "other.tua": "local function attack(x: number) return x end\nreturn attack\n",
    }
    report = {}
    with Session(library) as session:
        prepare = query(MAIN, "prepare", "dep.attack(1)", 5, "call-hierarchy-prepare")
        report["initial"] = session(initial(sources, "main.tua", [prepare], edges=EDGES))
        item = details(report["initial"])["prepare"]["items"][0]
        assert item["module"] == "dep.tua" and item["name"] == "attack", item
        assert text(DEP, item["selectionRange"]) == "attack"
        assert set(report["initial"]["metrics"]["checkedModules"]) == {"dep.tua", "main.tua"}

        incoming = delta(1, 1)
        incoming.update({
            "entry": "dep.tua", "allowIncomplete": True,
            "queries": [
                query(DEP, "incoming", "attack(amount", 0, "call-hierarchy-incoming"),
                query(DEP, "method", "Actor:move", 7, "call-hierarchy-prepare"),
                query(DEP, "assigned", "apply = function", 1, "call-hierarchy-prepare"),
                query(DEP, "field", "callback = function", 1, "call-hierarchy-prepare"),
            ],
        })
        report["incoming"] = session(incoming)
        result = details(report["incoming"])
        calls = result["incoming"]["calls"]
        assert {call["item"]["name"] for call in calls} == {"Actor:move", "apply", "callback", "run", "callSibling"}, calls
        assert result["incoming"]["selected"] == item
        assert report["incoming"]["metrics"]["checkedModules"] == ["sibling.luau"], report["incoming"]
        assert sum(len(call["fromRanges"]) for call in calls) == 5
        for call in calls:
            assert all(text(sources[call["item"]["module"]], span) == "attack" for span in call["fromRanges"]), call
        method = result["method"]["items"][0]
        assert method["kind"] == "method" and method["name"] == "Actor:move"
        assert text(DEP, method["selectionRange"]) == "move"
        for name in ("assigned", "field"):
            target = result[name]["items"][0]
            assert text(DEP, target["selectionRange"]) in ("apply", "callback")
        report["warm"] = session(incoming)
        assert details(report["warm"]) == result and not report["warm"]["metrics"]["checkedModules"]

        outgoing = delta(1, 1)
        outgoing.update({
            "entry": "main.tua", "allowIncomplete": True,
            "queries": [query(MAIN, "outgoing", "run()", 1, "call-hierarchy-outgoing")],
        })
        report["outgoing"] = session(outgoing)
        calls = details(report["outgoing"])["outgoing"]["calls"]
        assert {call["item"]["name"] for call in calls} == {"attack", "Actor:move", "apply", "callback"}
        assert all(call["item"]["module"] == "dep.tua" for call in calls)
        assert {text(MAIN, span) for call in calls for span in call["fromRanges"]} == {"attack", "move", "apply", "callback"}
        assert not report["outgoing"]["metrics"]["checkedModules"]

        changed = delta(2, 1)
        changed.update({
            "entry": "dep.tua", "allowIncomplete": True,
            "sourceChanges": {"sibling.luau": {"version": 7, "text": SIBLING.replace("callSibling", "changedCaller")}},
            "queries": [incoming["queries"][0]],
        })
        report["overlay"] = session(changed)
        overlay = report["overlay"]
        assert overlay["status"] == "checked" and overlay["acceptedRevision"] == 2, overlay
        names = {call["item"]["name"] for call in overlay["queries"][0]["details"]["calls"]}
        assert "changedCaller" in names and "callSibling" not in names
        assert overlay["metrics"]["checkedModules"] == ["sibling.luau"], overlay

    signal = """--!strict
local d = require("./dep")
local bus = signal()
bus:emit("score", 7)
local function subscribe()
    bus:on("score", function(delta)
        local result = d.attack(delta)
        print(result)
    end)
end
return subscribe
"""
    with Session(library) as session:
        report["signal"] = session(initial(
            {"dep.tua": DEP, "main.tua": signal}, "dep.tua",
            [query(DEP, "incoming", "attack(amount", 0, "call-hierarchy-incoming")],
            definitions="declare function signal(): {}\n", projection="signals-index",
            edges=[EDGES[0]],
        ))
        calls = details(report["signal"])["incoming"]["calls"]
        callback = next(call for call in calls if call["item"]["module"] == "main.tua")
        assert callback["item"]["name"] == "<anonymous>", callback
        assert text(signal, callback["item"]["selectionRange"]) == "function", callback
        assert text(signal, callback["fromRanges"][0]) == "attack", callback
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual upstream call hierarchy, reverse checks, overlay and Signal callback identities passed")


if __name__ == "__main__":
    main()
