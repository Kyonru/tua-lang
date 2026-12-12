#!/usr/bin/env python3
"""Reference and hierarchy facts share actual AST-backed function value origins."""
import argparse
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial, query
from verify_editor_references import reference, source_bytes

DEP = """--!strict
export type Actor = {hp: number}
local function attack(amount: number): number
    return amount
end
local fake: typeof(attack) = function(amount)
    return amount + 1
end
local alias = attack
local function localCaller(cb: typeof(attack)): number
    local changed = attack
    changed = fake
    changed(8)
    cb(9)
    return fake(1) + alias(2)
end
local Actor = {move = attack}
local copied: typeof(Actor) = {move = fake}
local function other(): number
    return copied.move(1)
end
return {attack=attack, fake=fake, alias=alias, Actor=Actor, copied=copied}
"""

MAIN = """--!strict
local dep = require("./dep")
local function run(): number
    local marker = "🧪"
    return dep.attack(1) + dep.fake(2) + dep.alias(3) + dep.Actor.move(4) + dep.copied.move(5)
end
return run
""".replace("\n", "\r\n")

EDGES = [{"from": "main.tua", "literal": "./dep", "to": "dep.tua"}]


def main_occurrences(sources, result):
    assert result["category"] == "function", result
    assert not result["omittedTargets"], result
    return [
        source_bytes(sources, location).decode()
        for location in result["locations"] if location["module"] == "main.tua"
    ]


def verify(library):
    sources = {"dep.tua": DEP, "main.tua": MAIN, "unrelated.luau": "return 42\n"}
    report = {}
    with Session(library) as session:
        report["lenses"] = session(initial(sources, "dep.tua", [
            query(DEP, "lenses", "export type", 0, "code-lenses")
        ], edges=EDGES))
        lenses = checked(report["lenses"])["lenses"]["details"]["lenses"]
        assert [(lens["name"], lens["kind"]) for lens in lenses] == [
            ("Actor", "type-alias"), ("attack", "exported-function"), ("fake", "exported-function")
        ], lenses
        assert report["lenses"]["metrics"]["checkedModules"] == ["dep.tua"]

        request = delta(1, 1)
        request.update({"entry": "dep.tua", "allowIncomplete": True, "queries": [
            reference(DEP, "attack", "attack(amount", 1, False),
            reference(DEP, "fake", "fake: typeof", 1, False),
            reference(DEP, "type", "Actor = {hp", 1, True),
            reference(DEP, "parameter", "amount: number", 1, True),
            reference(DEP, "local", "changed = attack", 1, True),
            reference(DEP, "function", "localCaller(cb", 1, True),
            query(DEP, "incoming", "attack(amount", 1, "call-hierarchy-incoming"),
            query(DEP, "fakeIncoming", "fake: typeof", 1, "call-hierarchy-incoming"),
            query(DEP, "mutable", "changed(8)", 1, "call-hierarchy-prepare"),
            query(DEP, "parameterCall", "cb(9)", 1, "call-hierarchy-prepare"),
        ]})
        report["refs"] = session(request)
        results = {name: reply["details"] for name, reply in checked(report["refs"]).items()}
        assert main_occurrences(sources, results["attack"]) == ["attack", "alias", "move"], results
        assert main_occurrences(sources, results["fake"]) == ["fake", "move"], results
        assert report["refs"]["metrics"]["checkedModules"] == ["main.tua"], report["refs"]
        assert results["type"]["category"] == "type-alias", results["type"]
        assert results["parameter"]["category"] == "parameter", results["parameter"]
        assert results["local"]["category"] == "local", results["local"]
        assert results["function"]["category"] == "function", results["function"]
        assert not results["mutable"]["items"] and not results["parameterCall"]["items"], results
        attack_calls = [call for call in results["incoming"]["calls"] if call["item"]["module"] == "main.tua"]
        fake_calls = [call for call in results["fakeIncoming"]["calls"] if call["item"]["module"] == "main.tua"]
        assert len(attack_calls) == len(fake_calls) == 1
        assert len(attack_calls[0]["fromRanges"]) == 3 and len(fake_calls[0]["fromRanges"]) == 2

        report["warm"] = session(request)
        assert not report["warm"]["metrics"]["checkedModules"]
        assert checked(report["warm"]) == checked(report["refs"])

        changed_dep = DEP.replace("local copied: typeof(Actor) = {move = fake}", "local copied: typeof(Actor) = {move = attack}")
        request = delta(2, 1)
        request.update({"entry": "dep.tua", "allowIncomplete": True, "sourceChanges": {
            "dep.tua": {"version": 5, "text": changed_dep}
        }, "queries": [
            reference(changed_dep, "attack", "attack(amount", 1, False),
            reference(changed_dep, "fake", "fake: typeof", 1, False),
        ]})
        report["overlay"] = session(request)
        assert report["overlay"]["acceptedRevision"] == 2
        results = {reply["id"]: reply["details"] for reply in report["overlay"]["queries"]}
        assert main_occurrences(sources, results["attack"]) == ["attack", "alias", "move", "move"], results
        assert main_occurrences(sources, results["fake"]) == ["fake"], results
        assert "unrelated.luau" not in report["overlay"]["metrics"]["checkedModules"]
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual upstream function value origins, lazy code lenses, classes and overlay passed")


if __name__ == "__main__":
    main()
