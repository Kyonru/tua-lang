#!/usr/bin/env python3
"""Actual missing-type AST facts and checked erased-return contract identities."""
import argparse
import json
from pathlib import Path
from verify_delta import Session, delta
from verify_editor_intelligence import initial, checked, query
from verify_editor_call_hierarchy import text

SOURCE = """--!strict
--- A real authored documentation comment.
local node: Node = {id = 1}
local peer: Peer = {name = "Ada", node = node}
local bad: Bad = {hp = 1}
local generic: Generic<number> = {value = 1}
return node
""".replace("\n", "\r\n")
TYPES = """--!strict
export type Node = {id: number, peer: Peer?}
export type Peer = {name: string, node: Node?}
export type Generic<T> = {value: T}
export type Bad = {hp: number}
type TypeExports = {
    Node: Node,
    Peer: Peer,
    Generic: Generic<number>,
    Bad: {hp: string},
}
local function declaration(): TypeExports
    error("analysis-only declaration")
end
return declaration()
"""


def verify(library):
    sources = {
        "main.tua": SOURCE, "types.d.luau": TYPES,
        "other.d.tua": "type Node = {id: number}\nreturn {Node = {id = 1}}\n",
        "unrelated.tua": "return 1\n",
    }
    report = {}
    with Session(library) as session:
        request = initial(sources, "main.tua", [
            query(SOURCE, "actions", "local node", 1, "code-actions")
        ])
        report["missing"] = session(request)
        result = checked(report["missing"])["actions"]["details"]
        assert [fact["name"] for fact in result["missingTypes"]] == ["Node", "Peer", "Bad"], result
        assert all(fact["insertion"] == [1, 0] for fact in result["missingTypes"]), result
        assert all(text(SOURCE, fact["diagnostic"]["span"]) == fact["name"] for fact in result["missingTypes"])
        assert report["missing"]["metrics"]["checkedModules"] == ["main.tua"]

        candidates = [
            {"module": "types.d.luau", "name": "Node"},
            {"module": "types.d.luau", "name": "Peer"},
            {"module": "types.d.luau", "name": "Bad"},
            {"module": "types.d.luau", "name": "Generic"},
            {"module": "other.d.tua", "name": "Node"},
        ]
        contract = query(SOURCE, "contracts", "local node", 1, "type-imports")
        contract["typeImportCandidates"] = candidates
        request = delta(1, 1)
        request.update({"entry": "main.tua", "queries": [contract], "allowIncomplete": True})
        report["contracts"] = session(request)
        result = checked(report["contracts"])["contracts"]["details"]
        assert result["contracts"] == candidates[:2], result
        assert set(report["contracts"]["metrics"]["checkedModules"]) == {"types.d.luau", "other.d.tua"}
        report["warm"] = session(request)
        assert checked(report["warm"])["contracts"]["details"] == result
        assert not report["warm"]["metrics"]["checkedModules"]

        changed = TYPES.replace("Bad: {hp: string}", "Bad: Bad")
        request = delta(2, 1)
        request.update({"entry": "main.tua", "queries": [contract], "allowIncomplete": True,
                        "sourceChanges": {"types.d.luau": {"version": 8, "text": changed}}})
        report["overlay"] = session(request)
        assert report["overlay"]["status"] == "checked"
        assert report["overlay"]["queries"][0]["details"]["contracts"] == candidates[:3]
        assert report["overlay"]["metrics"]["checkedModules"] == ["types.d.luau"]

    shadow = SOURCE.replace("local node", "type index = number\r\nlocal node")
    with Session(library) as session:
        report["shadow"] = session(initial({"main.tua": shadow, "types.d.luau": TYPES}, "main.tua", [
            query(shadow, "actions", "local node", 1, "code-actions")
        ]))
        assert not checked(report["shadow"])["actions"]["details"].get("missingTypes")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual upstream missing type, checked erased import contract, negative and overlay passed")


if __name__ == "__main__":
    main()
