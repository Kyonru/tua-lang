#!/usr/bin/env python3
"""Pinned DCR generic propagation through late typeof/type-function aliases.

The actual returned field remains the type authority. No source projections,
runtime import loads, added annotations/casts or replacement general checker.
"""
import argparse
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import initial, query, checked

TAIL = """local arr: { Meteor } = {}
local function first<T>(values: {T}): T
    return values[1]
end
local function identity<T>(value: T): T
    return value
end
local function unwrap<T>(value: {value: T}): T
    return value.value
end
local wrapped: {value: Meteor} = {value = {x = 7}}
local x: number = first(arr).x
local y: number = identity(arr[1]).x
local z: number = arr[1].x
local prop: number = unwrap(wrapped).x
for _, value in pairs(arr) do
    local observed: number = value.x
end
for _, value in ipairs(arr) do
    local observed: number = value.x
end
"""

VARIANTS = {
    "plain": "type Meteor = {x: number}",
    "index-local": 'type Meteor = index<{Meteor: {x: number}}, "Meteor">',
    "index-alias-local": 'type Record = {Meteor: {x: number}}\ntype Meteor = index<Record, "Meteor">',
    "typeof-local": "local dummy: {Meteor: {x: number}} = {Meteor = {x = 0}}\ntype Meteor = typeof(dummy.Meteor)",
    "typeof-local-direct": "local dummy: {x: number} = {x = 0}\ntype Meteor = typeof(dummy)",
    "index-require": 'type Meteor = index<typeof(require("./types")), "Meteor">',
    "index-require-alias": 'type Record = typeof(require("./types"))\ntype Meteor = index<Record, "Meteor">',
    "typeof-require-prop": 'type Meteor = typeof(require("./types").Meteor)',
    "typeof-require-return": 'type Meteor = typeof(require("./meteor"))',
    "import-runtime": 'local Types = require("./types")\ntype Meteor = Types.Meteor',
    "typeof-runtime-value": 'local Types = require("./types")\ntype Meteor = typeof(Types.Meteor)',
    "index-runtime-value": 'local Types = require("./types")\ntype Meteor = index<typeof(Types), "Meteor">',
}

DEP = """export type Meteor = {x: number}
local sample: Meteor = {x = 1}
return {Meteor = sample}
"""
METEOR = """export type Meteor = {x: number}
local sample: Meteor = {x = 1}
return sample
"""
EDGES = [
    {"from": "main.tua", "literal": "./types", "to": "types.d.luau"},
    {"from": "main.tua", "literal": "./meteor", "to": "meteor.d.tua"},
]


def errors(response):
    assert response["status"] == "checked", response
    return [diagnostic["message"] for diagnostic in response["diagnostics"] if diagnostic["origin"] == "type"]


def verify(library):
    report = {}
    for name, alias in VARIANTS.items():
        main = "--!strict\n" + alias + "\n" + TAIL
        sources = {"main.tua": main, "types.d.luau": DEP, "meteor.d.tua": METEOR}
        with Session(library) as session:
            result = session(initial(sources, "main.tua", [], edges=EDGES))
            assert not errors(result), (name, result)
            report[name] = result
        wrong = main.replace("local x: number = first(arr).x", "local x: string = first(arr).x")
        wrong = wrong.replace("local prop: number = unwrap(wrapped).x", "local prop: string = unwrap(wrapped).x")
        with Session(library) as session:
            result = session(initial({**sources, "main.tua": wrong}, "main.tua", [], edges=EDGES))
            diagnostics = errors(result)
            assert len(diagnostics) == 2 and all("number" in text and "string" in text for text in diagnostics), (name, result)
            report[name + "-negative"] = result

    main = "--!strict\n" + VARIANTS["index-require"] + "\n" + TAIL
    # Recursive aliases preserve their actual shape inside the array.
    with Session(library) as session:
        result = session(initial({"main.tua": main, "types.d.luau": DEP.replace("{x: number}", "{x: number, next: Meteor?}")},
                                 "main.tua", [], edges=EDGES[:1]))
        assert not errors(result), result
        report["recursive"] = result

    # The returned field is the standard type expression's actual
    # authority, even if a same-name exported alias has another type.
    mismatch = """export type Meteor = {x: string}
return {Meteor = {x = 7}}
"""
    with Session(library) as session:
        result = session(initial({"main.tua": main, "types.d.luau": mismatch}, "main.tua", [], edges=EDGES[:1]))
        assert not errors(result), result
        report["actual-return-field"] = result

    higher_order = main + """local function observe<T>(value: T, callback: (T) -> ())
    callback(value)
end
observe(arr[1], function(item)
    local observed: number = item.x
end)
local function unpackValues<T...>(source: () -> T...): T...
    return source()
end
local meteor, active = unpackValues(function()
    return first(arr), true
end)
local position: number = meteor.x
local enabled: boolean = active
"""
    with Session(library) as session:
        result = session(initial({"main.tua": higher_order, "types.d.luau": DEP}, "main.tua", [], edges=EDGES[:1]))
        assert not errors(result), result
        report["callback-and-packs"] = result

    # Record an independent upstream limitation without passing it off as
    # success or requiring it to stay broken: this pin's generic map
    # contextual inference can reject a field-return callback identically
    # for ordinary local types and late aliases. The narrow patch is not a
    # new general solver. Domain hook callback gates are separate.
    map_tail = """local function map<T, U>(values: {T}, callback: (T) -> U): {U}
    return {callback(values[1])}
end
local mapped = map(arr, function(item)
    return item.x
end)
local total: number = mapped[1]
"""
    for name, alias in [("map-local-observation", VARIANTS["plain"]),
                        ("map-late-observation", VARIANTS["index-require"])]:
        source = "--!strict\n" + alias + "\n" + TAIL + map_tail
        with Session(library) as session:
            result = session(initial({"main.tua": source, "types.d.luau": DEP}, "main.tua", [], edges=EDGES[:1]))
            errors(result)
            report[name] = result

    # Retained frontend invalidation: only the dependency and consumer are
    # checked when the actual late element type changes.
    queries = [
        query(main, "field", "first(arr).x", len("first(arr).")),
        query(main, "iterated", "value.x", len("value.")),
    ]
    sources = {"main.tua": main, "types.d.luau": DEP, "unrelated.tua": "return 1\n"}
    with Session(library) as session:
        result = session(initial(sources, "main.tua", queries, edges=EDGES[:1]))
        assert not errors(result), result
        assert all(item["type"] == "number" for item in checked(result).values()), result
        report["overlay-initial"] = result
        request = delta(1, 1)
        request.update({"entry": "main.tua", "allowIncomplete": True, "queries": queries})
        result = session(request)
        assert not result["metrics"]["checkedModules"] and not errors(result)
        report["overlay-warm"] = result
        changed = DEP.replace("x: number", "x: string").replace("x = 1", 'x = "now"')
        request = delta(2, 1)
        request.update({"entry": "main.tua", "allowIncomplete": True, "queries": queries,
                        "sourceChanges": {"types.d.luau": {"version": 5, "text": changed}}})
        result = session(request)
        assert errors(result) and result["acceptedRevision"] == 2
        assert all(item["type"] == "string" for item in result["queries"]), result
        assert set(result["metrics"]["checkedModules"]) == {"main.tua", "types.d.luau"}, result
        report["overlay-edited"] = result

    with Session(library) as session:
        invalid = """--!strict
type M = index<{A: number}, "Missing">
local values: {M} = {}
local function first<T>(items: {T}): T
    return items[1]
end
print(first(values))
"""
        result = session(initial({"main.tua": invalid}, "main.tua", []))
        assert errors(result), result
        report["invalid-type-function"] = result
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("PASS pinned late generic bounds, type-only imports, callback, packs, recursive, overlay and negative controls")


if __name__ == "__main__":
    main()
