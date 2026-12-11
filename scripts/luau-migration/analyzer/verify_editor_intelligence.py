#!/usr/bin/env python3
"""Owned upstream definition/signature operations and retained-session controls."""

import argparse
import json
from pathlib import Path

from verify_delta import Session, delta


def query(source, query_id, needle, offset, operation=None):
    prefix = source.encode()[:source.encode().index(needle.encode()) + offset]
    result = {
        "id": query_id,
        "line": prefix.count(b"\n"),
        "column": len(prefix.rsplit(b"\n", 1)[-1]),
        "complete": False,
    }
    if operation is not None:
        result["operation"] = operation
    return result


def initial(sources, entry, queries, definitions="", projection="", edges=None):
    result = delta(1, None)
    result.update({
        "entry": entry,
        "sourceChanges": {
            path: {"version": version, "text": text}
            for version, (path, text) in enumerate(sources.items(), 1)
        },
        "edgeChanges": edges or [],
        "queries": queries,
        "definitions": definitions,
        "strictness": "strict",
        "moduleStrictness": {},
        "nativeDomains": [],
        "domainProjection": projection,
        "allowIncomplete": True,
    })
    return result


def checked(response):
    assert response["status"] == "checked", response
    assert response["acceptedRevision"] == 1, response
    return {item["id"]: item for item in response["queries"]}


def verify(library):
    dependency = '''--!strict
export type Actor = { hp: number }
local function attack(amount: number, reason: string): number
    return amount
end
local actor: Actor = { hp = 10 }
return { caption = "🧪", attack = attack, actor = actor }
'''
    source = '''--!strict
local dep = require("./dep")
local actor: dep.Actor = dep.actor
local value = dep.attack(1, "enemy")
local hp = actor.hp
local function id<T>(value: T): T
    return value
end
local n = id(3)
local Actor = {}
function Actor:move(dx: number, dy: number): number
    return dx + dy
end
local moved = Actor:move(1, 2)
local chosen = choose("x")
local incomplete = choose("y",
'''
    queries = [
        query(source, "require", "./dep", 2, "definition"),
        query(source, "alias", "dep.Actor", 5, "type-definition"),
        query(source, "property", "dep.attack", 6, "definition"),
        query(source, "field", "actor.hp", 7, "definition"),
        query(source, "generic", "id(3)", 3, "signature"),
        query(source, "method", "Actor:move(1, 2)", 14, "signature"),
        query(source, "overload", 'choose("x")', 8, "signature"),
        query(source, "incomplete", 'choose("y",', 11, "signature"),
        query(source, "ordinary", "actor.hp", 7),
    ]
    request = initial(
        {"main.tua": source, "dep.luau": dependency}, "main.tua", queries,
        definitions="declare choose: ((value: number) -> number) & ((value: string) -> string)\n",
        edges=[{"from": "main.tua", "literal": "./dep", "to": "dep.luau"}],
    )
    report = {}
    with Session(library) as session:
        report["initial"] = session(request)
        replies = checked(report["initial"])
        module = replies["require"]["details"]["locations"]
        assert module == [{
            "module": "dep.luau", "moduleEntry": True,
            "span": {"start": [0, 0], "end": [0, 0]},
        }], module
        alias = replies["alias"]["details"]["locations"]
        assert alias[0]["module"] == "dep.luau" and alias[0]["span"]["start"] == [1, 0], alias
        prop = replies["property"]["details"]["locations"][0]
        assert prop["module"] == "dep.luau", prop
        start, end = prop["span"]["start"], prop["span"]["end"]
        assert start[0] == end[0] == 6, prop
        assert dependency.encode().splitlines()[6][start[1]:end[1]] == b"attack", prop
        field = replies["field"]["details"]["locations"][0]
        assert field["module"] == "dep.luau" and field["span"]["start"][0] == 1, field

        generic = replies["generic"]["details"]
        assert len(generic["signatures"]) == 1 and "<T>" in generic["signatures"][0]["label"], generic
        assert generic["signatures"][0]["parameters"] == [{"label": "value: T"}], generic
        method = replies["method"]["details"]
        assert len(method["signatures"]) == 1 and method["activeParameter"] == 1, method
        assert method["signatures"][0]["parameters"] == [
            {"label": "dx: number"}, {"label": "dy: number"},
        ], method
        assert "self" not in method["signatures"][0]["label"], method
        for name in ("overload", "incomplete"):
            overload = replies[name]["details"]
            assert len(overload["signatures"]) == 2, overload
            active = overload["signatures"][overload["activeSignature"]]
            assert active["parameters"] == [{"label": "value: string"}], overload
        assert "details" not in replies["ordinary"], replies["ordinary"]

        warm = delta(1, 1)
        warm.update({"entry": "main.tua", "queries": queries, "allowIncomplete": True})
        report["warm"] = session(warm)
        assert checked(report["warm"]) == replies
        assert not report["warm"]["metrics"]["checkedModules"], report["warm"]
        assert not report["warm"]["metrics"]["frontendRebuilt"], report["warm"]

        report["cancelled"] = session(warm, pre_cancel=True)
        assert report["cancelled"]["status"] == "cancelled" and not report["cancelled"]["queries"], report["cancelled"]
        bad = dict(warm)
        bad["queries"] = [query(source, "bad", "actor.hp", 7, "unknown-editor-operation")]
        report["invalidOperation"] = session(bad)
        assert report["invalidOperation"]["status"] != "checked" and not report["invalidOperation"]["queries"], report["invalidOperation"]

    # Actual upstream expression selection, not a token guessed from the
    # hover text. Re-export and lexical shadow preserve distinct types;
    # the authored Unicode prefix changes byte versus scalar columns.
    hover_source = '''local relay = require("./relay")
local mark = "🧪"; local observed = relay.create(1)
local function shadow(relay: { create: (string) -> string })
    return relay.create("text")
end
'''
    with Session(library) as session:
        report["hoverSelection"] = session(initial(
            {"main.tua": hover_source,
             "relay.luau": 'return require("./dep")\n',
             "dep.luau": 'return { create = function(value: number): number return value end }\n'},
            "main.tua",
            [query(hover_source, "reexport", "local observed = relay.cre", len("local observed = relay.cre")),
             query(hover_source, "shadow", "return relay.cre", len("return relay.cre"))],
            edges=[{"from": "main.tua", "literal": "./relay", "to": "relay.luau"},
                   {"from": "relay.luau", "literal": "./dep", "to": "dep.luau"}],
        ))
        selections = checked(report["hoverSelection"])
        for label, line, expected in [("reexport", 1, "number"), ("shadow", 3, "string")]:
            fact = selections[label]
            assert expected in fact["type"], fact
            assert ("string" if expected == "number" else "number") not in fact["type"], fact
            selection = fact["hoverSelection"]
            spelling = hover_source.encode().splitlines()[line]
            column = spelling.index(b"create")
            assert selection == {"start": [line, column], "end": [line, column + 6]}, fact

    signal_source = '''--!strict
local bus = signal()
bus:emit("score", 7)
bus:on("score", function(delta)
    local score: number = delta
    print(score)
end)
'''
    with Session(library) as session:
        report["signal"] = session(initial(
            {"main.tua": signal_source}, "main.tua",
            [query(signal_source, "signal", 'bus:on("score", ', len('bus:on("score", '), "signature")],
            definitions="declare function signal(): {}\n",
            projection="signals-index",
        ))
        signal = checked(report["signal"])["signal"]["details"]
        assert signal["activeParameter"] == 1, signal
        parameters = signal["signatures"][0]["parameters"]
        assert len(parameters) == 2 and "score" in parameters[0]["label"] and "number" in parameters[1]["label"], signal
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Owned native navigation/signature, warm/cancel/invalid and Signal controls passed")


if __name__ == "__main__":
    main()
