#!/usr/bin/env python3
"""Qualified cross-module type/property references and bounded reverse checks."""

import argparse
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial
from verify_editor_references import reference, rename, source_bytes


def verify(library):
    sources = {
        "dep.tua": """--!strict
export type Actor = { hp: number }
local actor: Actor = { hp = 1 }
return actor
""",
        "main.tua": """--!strict
local Dep = require("./dep")
local main: Dep.Actor = Dep
local current = main.hp
main.hp = 2
local function id<Actor>(value: Actor): Actor
    return value
end
return current
""",
        "sibling.luau": """--!strict
local D = require("./dep")
local sibling: D.Actor = D
local current = sibling["hp"]
local unrelated = { hp = "string" }
local other = unrelated.hp
return {current, other}
""",
        "unrelated.tua": """--!strict
type Actor = { hp: boolean }
return { hp = false }
""",
    }
    source = sources["main.tua"]
    edges = [
        {"from": "main.tua", "literal": "./dep", "to": "dep.tua"},
        {"from": "sibling.luau", "literal": "./dep", "to": "dep.tua"},
    ]
    queries = [
        reference(source, "type", "Dep.Actor", 6, True),
        rename(source, "typeRename", "Dep.Actor", 6, "Player"),
        reference(source, "property", "main.hp", 6, True),
        rename(source, "propertyRename", "main.hp", 6, "health"),
    ]
    report = {}
    with Session(library) as session:
        # Ordinary hover never checks reverse dependents.
        request = initial(sources, "main.tua", [], edges=edges)
        report["initial"] = session(request)
        assert checked(report["initial"]) == {}
        assert set(report["initial"]["metrics"]["checkedModules"]) == {"main.tua", "dep.tua"}, report["initial"]

        reverse = delta(1, 1)
        reverse.update({"entry": "main.tua", "queries": queries, "allowIncomplete": True})
        report["reverse"] = session(reverse)
        replies = checked(report["reverse"])
        assert report["reverse"]["metrics"]["checkedModules"] == ["sibling.luau"], report["reverse"]

        for name, count, spelling, replacement in (
            ("type", 4, b"Actor", "Player"),
            ("property", 5, b"hp", "health"),
        ):
            references = replies[name]["details"]
            assert not references["omittedTargets"] and len(references["locations"]) == count, references
            assert {location["module"] for location in references["locations"]} == {"dep.tua", "main.tua", "sibling.luau"}, references
            assert all(source_bytes(sources, location) == spelling for location in references["locations"]), references
            edits = replies[name + "Rename"]["details"]
            assert len(edits["edits"]) == count, edits
            assert all(
                item["newText"] == replacement and source_bytes(sources, item["location"]) == spelling
                for item in edits["edits"]
            ), edits

        report["warm"] = session(reverse)
        assert checked(report["warm"]) == replies and not report["warm"]["metrics"]["checkedModules"], report["warm"]

        changed = delta(2, 1)
        changed.update({
            "entry": "main.tua",
            "allowIncomplete": True,
            "sourceChanges": {"sibling.luau": {
                "version": 5,
                "text": sources["sibling.luau"].replace(
                    "return {current, other}",
                    'local key: string = "hp"\nlocal dynamic = sibling[key]\nreturn {current, other, dynamic}',
                ),
            }},
            "queries": [rename(source, "dynamicRejected", "main.hp", 6, "health")],
        })
        report["computedRejected"] = session(changed)
        changed_result = report["computedRejected"]
        assert changed_result["status"] == "checked", changed_result
        details = changed_result["queries"][0]["details"]
        assert details["omission"] and not details["edits"], details
        assert "computed" in details["omission"].lower(), details
        assert "unrelated.tua" not in changed_result["metrics"]["checkedModules"], changed_result

    # A lazily checked importer can have its own inferred Signal callback.
    # References use the final domain-aware upstream type, never a provisional
    # raw Frontend check or a generated helper occurrence.
    signal_sources = {
        "dep.tua": sources["dep.tua"],
        "main.tua": '--!strict\nlocal actor = require("./dep")\nlocal hp = actor.hp\nreturn hp\n',
        "sibling.luau": """--!strict
local actor = require("./dep")
local direct = actor.hp
local bus = signal()
bus:emit("hit", actor)
bus:on("hit", function(payload)
    local observed: number = payload.hp
    print(observed)
end)
return direct
""",
    }
    with Session(library) as session:
        report["signalInitial"] = session(initial(
            signal_sources, "main.tua", [], definitions="declare function signal(): {}\n",
            projection="signals-index", edges=edges,
        ))
        signal_query = delta(1, 1)
        signal_query.update({
            "entry": "main.tua", "allowIncomplete": True,
            "queries": [reference(signal_sources["main.tua"], "signalProperty", "actor.hp", 7, True)],
        })
        report["signalReverse"] = session(signal_query)
        result = checked(report["signalReverse"])["signalProperty"]["details"]
        assert not result["omittedTargets"] and len(result["locations"]) == 5, result
        assert report["signalReverse"]["metrics"]["checkedModules"] == ["sibling.luau"], report["signalReverse"]
        assert any(location["module"] == "sibling.luau" and location["span"]["start"][0] == 6
                   and source_bytes(signal_sources, location) == b"hp" for location in result["locations"]), result

    # The imported Actor seed crosses an intra-file event SCC in a lazy
    # reverse importer. The final checked callback property must keep its
    # original Actor declaration identity, not a provisional invented shape.
    cyclic_sources = dict(signal_sources)
    cyclic_sources["sibling.luau"] = """--!strict
local actor = require("./dep")
local direct = actor.hp
local bus = signal()
bus:on("start", function(payload)
    bus:emit("next", payload)
end)
bus:on("next", function(payload)
    bus:emit("start", payload)
    local observed: number = payload.hp
    print(observed)
end)
bus:emit("start", actor)
return direct
"""
    with Session(library) as session:
        report["signalCycleInitial"] = session(initial(
            cyclic_sources, "main.tua", [], definitions="declare function signal(): {}\n",
            projection="signals-index", edges=edges,
        ))
        cycle_query = delta(1, 1)
        cycle_query.update({
            "entry": "main.tua", "allowIncomplete": True,
            "queries": [reference(cyclic_sources["main.tua"], "cycleProperty", "actor.hp", 7, True)],
        })
        report["signalCycleReverse"] = session(cycle_query)
        cycle = report["signalCycleReverse"]
        result = checked(cycle)["cycleProperty"]["details"]
        assert not result["omittedTargets"] and len(result["locations"]) == 5, result
        assert set(cycle["metrics"]["checkedModules"]) == {"sibling.luau"}, cycle
        assert not cycle["domainProjectionStats"]["unqualifiedEvents"], cycle
        assert not cycle["domainProjectionStats"]["inferredConflicts"], cycle
        assert any(location["module"] == "sibling.luau" and location["span"]["start"][0] == 9
                   and source_bytes(cyclic_sources, location) == b"hp" for location in result["locations"]), result
        report["signalCycleWarm"] = session(cycle_query)
        assert checked(report["signalCycleWarm"]) == checked(cycle)
        assert not report["signalCycleWarm"]["metrics"]["checkedModules"]

    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual cross-module alias/property refs + rename and reverse-check controls passed")


if __name__ == "__main__":
    main()
