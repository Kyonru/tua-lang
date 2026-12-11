#!/usr/bin/env python3
"""Source-exact lexical references and safe rename through V2 UsageFacts."""

import argparse
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial, query


def reference(source, query_id, needle, offset, include_declaration):
    value = query(source, query_id, needle, offset, "references")
    value["includeDeclaration"] = include_declaration
    return value


def rename(source, query_id, needle, offset, new_name):
    value = query(source, query_id, needle, offset, "rename")
    value["newName"] = new_name
    return value


def source_bytes(sources, location):
    span = location["span"]
    start, end = span["start"], span["end"]
    assert start[0] == end[0] and start[1] < end[1], location
    return sources[location["module"]].encode().splitlines()[start[0]][start[1]:end[1]]


def verify(library):
    source = '''--!strict
local Types = require("./dep")
type Record = Types.Record
local marker = "🧪"; local value: Record = { hp = 1 }
local unused = 0
local function shadow(value: number): number
    return value
end
print(value.hp)
local other = Types.value
'''
    dep = "--!strict\nexport type Record = { hp: number }\nreturn { value = 1 }\n"
    sources = {"main.tua": source, "dep.luau": dep}
    queries = [
        reference(source, "local", "print(value.hp)", 8, True),
        reference(source, "localUses", "print(value.hp)", 8, False),
        reference(source, "namespace", "Types.Record", 2, True),
        query(source, "prepare", "Types.Record", 2, "prepare-rename"),
        rename(source, "rename", "Types.Record", 2, "Library"),
        rename(source, "unusedConflict", "print(value.hp)", 8, "unused"),
        rename(source, "globalConflict", "print(value.hp)", 8, "print"),
        rename(source, "keywordConflict", "print(value.hp)", 8, "local"),
        rename(source, "propertyUnavailable", "Types.value", 8, "other"),
    ]
    request = initial(
        sources, "main.tua", queries,
        edges=[{"from": "main.tua", "literal": "./dep", "to": "dep.luau"}],
    )
    report = {}
    with Session(library) as session:
        report["initial"] = session(request)
        replies = checked(report["initial"])
        locals = replies["local"]["details"]["locations"]
        assert len(locals) == 2, locals
        assert {item["span"]["start"][0] for item in locals} == {3, 8}, locals
        assert all(source_bytes(sources, item) == b"value" for item in locals), locals
        assert len(replies["localUses"]["details"]["locations"]) == 1
        namespace = replies["namespace"]["details"]["locations"]
        assert len(namespace) == 3 and all(source_bytes(sources, item) == b"Types" for item in namespace), namespace
        prepare = replies["prepare"]["details"]
        assert prepare["placeholder"] == "Types" and source_bytes(sources, prepare["target"]) == b"Types", prepare
        edits = replies["rename"]["details"]
        assert edits["oldName"] == "Types" and len(edits["edits"]) == 3, edits
        assert all(item["newText"] == "Library" and source_bytes(sources, item["location"]) == b"Types" for item in edits["edits"]), edits
        for name in ("unusedConflict", "globalConflict", "keywordConflict", "propertyUnavailable"):
            rejected = replies[name]["details"]
            assert rejected["omission"] and not rejected["edits"], rejected

        warm = delta(1, 1)
        warm.update({"entry": "main.tua", "queries": queries, "allowIncomplete": True})
        report["warm"] = session(warm)
        assert checked(report["warm"]) == replies
        assert not report["warm"]["metrics"]["checkedModules"]
        bad = dict(warm)
        bad["queries"] = [query(source, "bad", "Types.Record", 2, "references")]
        report["missingOptions"] = session(bad)
        assert report["missingOptions"]["status"] != "checked" and not report["missingOptions"]["queries"]
        report["cancelled"] = session(warm, pre_cancel=True)
        assert report["cancelled"]["status"] == "cancelled" and not report["cancelled"]["queries"]

    signal = '''--!strict
local bus = signal()
bus:emit("score", 7)
bus:on("score", function(delta)
    local score: number = delta
    print(score)
end)
'''
    with Session(library) as session:
        report["signal"] = session(initial(
            {"main.tua": signal}, "main.tua",
            [rename(signal, "bus", "bus:emit", 1, "events")],
            definitions="declare function signal(): {}\n",
            projection="signals-index",
        ))
        edits = checked(report["signal"])["bus"]["details"]
        assert len(edits["edits"]) == 3, edits
        assert all(
            source_bytes({"main.tua": signal}, item["location"]) == b"bus"
            and item["newText"] == "events"
            for item in edits["edits"]
        ), edits

    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Native lexical reference, rename safety, warm/cancel and Signal controls passed")


if __name__ == "__main__":
    main()
