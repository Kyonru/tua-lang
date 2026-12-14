#!/usr/bin/env python3
"""Source-backed AST outlines, folds, selection and actual inferred inlay hints."""

import argparse
import ctypes
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial, query

SOURCE = """--!strict
--#region model
export type Actor = {
    hp: number,
    name: string,
}
local actor: Actor = {
    hp = 10,
    name = "🧪",
}
--#endregion
local function move(target: Actor, amount: number)
    local nextHP = target.hp + amount
    return nextHP
end
local moved = move(actor, 2)
local function apply(callback: (number) -> number): number
    return callback(5)
end
local result = apply(function(value)
    local doubled = value * 2
    return doubled
end)
for index, item in ipairs({10,20}) do
    local observed = item + index
    print(observed)
end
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

CONTEXTUAL_FIELDS = """--!strict
type type = string
export type Fields = {
    type:
        type,
    export: number,
}
local fields: Fields = { type = "ready", export = 42 }
local label = fields.type
local count = fields.export
print(label, count)
"""


def document_queries(source):
    queries = [
        {"id": name, "line": 0, "column": 0, "complete": False, "operation": name}
        for name in ("document-symbols", "folding-ranges", "inlay-hints")
    ]
    queries.append(query(source, "selection-range", "target.hp", 8, "selection-range"))
    queries.append({
        "id": "narrow", "operation": "inlay-hints", "line": 0, "column": 0, "complete": False,
        "range": {"start": [15, 0], "end": [15, 27]},
    })
    return queries


def details(response):
    return {name: result["details"] for name, result in checked(response).items()}


def scan(session, source):
    scan = session.bind("tua_luau_scan_requires", [ctypes.c_char_p, ctypes.c_size_t], ctypes.c_void_p)
    data = source.encode()
    handle = scan(data, len(data))
    assert handle
    try:
        return json.loads(ctypes.string_at(handle))
    finally:
        session.free(handle)


def verify(library):
    report = {}
    with Session(library) as session:
        report["scan"] = scan(session, SOURCE)
        assert report["scan"]["symbolsStatus"] == "checked", report["scan"]
        queries = document_queries(SOURCE)
        report["ordinary"] = session(initial({"main.tua": SOURCE}, "main.tua", queries))
        reply = details(report["ordinary"])
        symbols = reply["document-symbols"]["symbols"]
        assert symbols == report["scan"]["symbols"], symbols
        assert symbols[0]["name"] == "Actor" and symbols[0]["children"][0]["name"] == "hp", symbols
        move = next(symbol for symbol in symbols if symbol["name"] == "move")
        assert {"target", "amount", "nextHP"} <= {child["name"] for child in move["children"]}, move
        assert any(item.get("kind") == "region" for item in reply["folding-ranges"]["ranges"])
        selection = reply["selection-range"]["ranges"]
        assert selection[0] == {"start": [12, 26], "end": [12, 28]}, selection
        assert len(selection) >= 4, selection
        hints = reply["inlay-hints"]["hints"]
        assert any(hint["label"] == ": number" and hint["position"] == [19, 35] for hint in hints), hints
        assert any(hint["label"] == "amount: " for hint in hints), hints
        narrow = reply["narrow"]["hints"]
        assert narrow and all(hint["position"][0] == 15 for hint in narrow), narrow
        warm = delta(1, 1)
        warm.update({"queries": queries, "allowIncomplete": True})
        report["warm"] = session(warm)
        assert details(report["warm"]) == reply
        assert not report["warm"]["metrics"]["checkedModules"], report["warm"]

    with Session(library) as session:
        queries = [
            {"id": name, "line": 0, "column": 0, "complete": False, "operation": name}
            for name in ("document-symbols", "folding-ranges", "inlay-hints")
        ]
        report["signal"] = session(initial(
            {"main.tua": SIGNAL}, "main.tua", queries,
            definitions="declare function signal(): {}\n", projection="signals-index",
        ))
        reply = details(report["signal"])
        symbols = reply["document-symbols"]["symbols"]
        register = next(symbol for symbol in symbols if symbol["name"] == "register")
        assert register["selectionRange"] == {"start": [3, 15], "end": [3, 23]}, register
        hints = reply["inlay-hints"]["hints"]
        assert any(hint["label"] == ": number" and hint["position"] == [4, 34] for hint in hints), hints
        assert not any("factory" in hint["label"] for hint in hints), hints

    with Session(library) as session:
        source = CONTEXTUAL_FIELDS
        queries = [query(source, "type", "fields.type", len("fields.ty")),
                   query(source, "export", "fields.export", len("fields.ex"))]
        contextual = session(initial({"main.tua": source}, "main.tua", queries))
        replies = checked(contextual)
        assert not contextual["diagnostics"], contextual
        assert replies["type"]["type"] == "string", replies
        assert replies["export"]["type"] == "number", replies
        report["contextualFieldNames"] = contextual

    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual native document AST/type queries, scan and warm reuse passed")


if __name__ == "__main__":
    main()
