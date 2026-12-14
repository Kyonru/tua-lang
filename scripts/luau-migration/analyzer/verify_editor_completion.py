#!/usr/bin/env python3
"""Verify exact upstream completion entry metadata, source edits and docs."""
import argparse
import json
from pathlib import Path
from verify_delta import Session, delta
from verify_editor_intelligence import checked, initial, query
from verify_editor_call_hierarchy import text


def completion(source, name, needle, offset):
    result = query(source, name, needle, offset)
    result["complete"] = True
    return result


def verify(library):
    source = """--!strict
local actor = {hp = 12, ["attack-miss"] = function(n: number): number
    return n
end}
local marker = "🧪"
local result = actor.
local function choose(action: "enemy/attack" | "rest") end
choose("enemy")
--- Registers a callback.
--- Invocation is deferred until update.
local function register(cb: (number) -> ()) end
register()
""".replace("\n", "\r\n")
    queries = [
        completion(source, "property", "actor.", len("actor.")),
        completion(source, "string", 'choose("enemy")', len('choose("enemy')),
        completion(source, "callback", "register()", len("register(")),
        query(source, "hover", "actor = ", 1),
    ]
    report = {}
    with Session(library) as session:
        report["initial"] = session(initial({"main.tua": source}, "main.tua", queries))
        results = checked(report["initial"])
        for result in results.values():
            assert set(result["completions"]) == set(result.get("completionMetadata", {})), result
        property = results["property"]["completionMetadata"]
        assert property["hp"]["kind"] == "property" and not property["hp"]["callable"]
        attack = property["attack-miss"]
        assert attack["kind"] == "property" and attack["callable"] and attack["parentheses"] == "cursor-inside", attack
        assert attack["insertText"] == '["attack-miss"]' and text(source, attack["replacement"]) == ".", attack
        enum = results["string"]["completionMetadata"]["enemy/attack"]
        assert enum["kind"] == "string" and enum["typeCorrect"] == "correct"
        assert enum["insertText"] == '"enemy/attack"' and text(source, enum["replacement"]) == '"enemy"'
        callback = results["callback"]["completionMetadata"]
        generated = callback["function (anonymous autofilled)"]
        assert generated["kind"] == "generated-function" and generated["callable"]
        assert generated["insertText"].startswith("function(") and generated["insertText"].endswith("end")
        assert callback["register"]["documentation"] == "Registers a callback.\nInvocation is deferred until update."
        assert callback["print"]["documentationSymbol"] == "@luau/global/print"
        assert not results["hover"].get("completionMetadata")
        request = delta(1, 1)
        request.update({"entry": "main.tua", "allowIncomplete": True, "queries": queries})
        report["warm"] = session(request)
        assert not report["warm"]["metrics"]["checkedModules"]
        assert checked(report["warm"]) == results

        changed = source.replace("register()\r\n", "local print = function(x: number) return x end\r\nregister()\r\n")
        request = delta(2, 1)
        request.update({"entry": "main.tua", "allowIncomplete": True, "sourceChanges": {
            "main.tua": {"version": 2, "text": changed}
        }, "queries": [completion(changed, "shadow", "register()", len("register("))]})
        report["shadow"] = session(request)
        assert report["shadow"]["status"] == "checked"
        shadow = report["shadow"]["queries"][0]["completionMetadata"]["print"]
        assert shadow["kind"] == "binding" and "documentationSymbol" not in shadow and "documentation" not in shadow, shadow
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Actual native completion kinds, exact edits, docs, warm and shadowing passed")


if __name__ == "__main__":
    main()
