#!/usr/bin/env python3
"""Actual upstream semantic token/highlight identity and source-range checks."""

import argparse
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial, query

SOURCE = """--!strict
type Actor<T> = { hp: T, nested: { value: number }, optional: string? }
local actor: Actor<number> = { hp = 1, nested = { value = 2 } }
local function damage(amount: number): number
    local health = actor.hp
    actor.hp += amount
    actor["hp"] = actor.hp - 1
    local marker = "🧪"; local value = actor.nested.value
    print(health, value)
    return actor.hp
end
local result = damage(2)
local array: { number } = { result }
return array
""".replace("\n", "\r\n")

SIGNAL = """--!strict
local bus = signal()
bus:emit("score", 7)
local function register()
    bus:on("score", function(delta)
        local value = delta
        print(value)
    end)
end
"""


def text(source, span):
    first, last = span["start"], span["end"]
    assert first[0] == last[0], span
    return source.encode().split(b"\n")[first[0]][first[1]:last[1]].decode()


def verify(library):
    report = {}
    queries = [
        {"id": "tokens", "line": 0, "column": 0, "complete": False, "operation": "semantic-tokens"},
        query(SOURCE, "hp", "actor.hp +=", 7, "document-highlights"),
        query(SOURCE, "amount", "amount", 2, "document-highlights"),
        {
            "id": "range", "line": 0, "column": 0, "complete": False, "operation": "semantic-tokens",
            "range": {"start": [7, 33], "end": [7, 38]},
        },
    ]
    with Session(library) as session:
        report["ordinary"] = session(initial({"main.tua": SOURCE}, "main.tua", queries))
        result = checked(report["ordinary"])
        tokens = result["tokens"]["details"]["tokens"]
        by_name = [(text(SOURCE, token["span"]), token["kind"], token["modifiers"]) for token in tokens]
        assert ("Actor", "type-alias", ["declaration"]) in by_name, by_name
        assert ("damage", "function", ["declaration"]) in by_name, by_name
        assert ("amount", "parameter", ["declaration"]) in by_name, by_name
        assert ("value", "property", ["property-chain2"]) in by_name, by_name
        assert any(name == "hp" and "modification" in modifiers for name, _, modifiers in by_name), by_name
        assert all(name and name != "?" for name, _, _ in by_name), by_name
        assert all(left["span"]["end"] <= right["span"]["start"] for left, right in zip(tokens, tokens[1:]))
        highlights = result["hp"]["details"]["highlights"]
        assert len(highlights) == 7 and all(text(SOURCE, item["span"]) == "hp" for item in highlights), highlights
        assert [item["kind"] for item in highlights].count("write") == 4, highlights
        assert [item["kind"] for item in highlights].count("read") == 3, highlights
        local = result["amount"]["details"]["highlights"]
        assert len(local) == 2 and [item["kind"] for item in local] == ["write", "read"], local
        range_tokens = result["range"]["details"]["tokens"]
        assert len(range_tokens) == 1 and text(SOURCE, range_tokens[0]["span"]) == "value", range_tokens
        warm = delta(1, 1)
        warm.update({"queries": queries, "allowIncomplete": True})
        report["warm"] = session(warm)
        assert checked(report["warm"]) == result and not report["warm"]["metrics"]["checkedModules"]

    with Session(library) as session:
        report["signal"] = session(initial(
            {"main.tua": SIGNAL}, "main.tua", [queries[0]],
            definitions="declare function signal(): {}\n", projection="signals-index",
        ))
        tokens = checked(report["signal"])["tokens"]["details"]["tokens"]
        methods = [text(SIGNAL, token["span"]) for token in tokens if token["kind"] == "method"]
        assert methods == ["emit", "on"], methods
        assert any(text(SIGNAL, token["span"]) == "delta" and token["kind"] == "parameter" for token in tokens)
        assert not any("__TuaM1Domain" in text(SIGNAL, token["span"]) for token in tokens)

    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual semantic tokens/highlights, exact Signal methods and warm reuse passed")


if __name__ == "__main__":
    main()
