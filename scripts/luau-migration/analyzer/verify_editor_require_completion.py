#!/usr/bin/env python3
"""Actual upstream require completion context, recovery and shadow controls."""
import argparse
import json
from pathlib import Path
from verify_delta import Session, delta
from verify_editor_intelligence import initial, query, checked
from verify_editor_call_hierarchy import text

def request(source, needle, offset):
    q = query(source, "require", needle, offset)
    q["complete"] = True
    return initial({"main.tua": source}, "main.tua", [q])

def verify(library):
    report = {}
    cases = [
        ("closed", 'local x = require("./")\n', "./", 2, "./", True, False),
        ("broken", 'local x = require("./\n', "./", 2, "./", False, False),
        ("empty", 'local x = require("")\n', '""', 1, "", True, False),
        ("type-only", 'type T = typeof(require("@Data/"))\n', "@Data/", 6, "@Data/", True, True),
        ("escaped", 'local x = require("\\x2e/")\n', '\\x2e/', 5, "./", True, False),
    ]
    for name, source, needle, offset, prefix, closed, type_only in cases:
        with Session(library) as session:
            result = session(request(source, needle, offset))
            fact = checked(result)["require"]["requireContext"]
            assert fact["prefix"] == prefix and fact["closed"] == closed and fact["typeOnly"] == type_only, result
            assert text(source, fact["replace"]).startswith('"'), fact
            report[name] = result
            if name == "empty":
                assert any(d.get("code") == "EmptyRequireLiteral" and d["origin"] == "target" for d in result["diagnostics"])
                strict = delta(1, 1)
                strict.update({"entry": "main.tua", "allowIncomplete": False, "queries": []})
                report["empty-strict"] = session(strict)
                assert report["empty-strict"]["status"] == "preflight-rejected"
                assert any(d.get("code") == "EmptyRequireLiteral" for d in report["empty-strict"]["diagnostics"])
    for name, source in [
        ("alias", 'local req = require\nlocal x = req("./")\n'),
        ("shadow", 'local require = function(value: string) return {} end\nlocal x = require("./")\n'),
        ("override", 'require = function(value: string) return {} end\nlocal x = require("./")\n'),
    ]:
        with Session(library) as session:
            result = session(request(source, "./", 2))
            assert "requireContext" not in checked(result)["require"], result
            report[name] = result
    # Lua decoded string keys can be non-UTF8, but no malformed JSON key
    # or silently substituted identifier may erase the valid candidates.
    source = 'local record = {["\\255"] = 1, hp = 2}\nreturn record.hp\n'
    with Session(library) as session:
        result = session(request(source, "record.hp", len("record.")))
        reply = checked(result)["require"]
        assert reply["completions"]["hp"] == "number", reply
        assert set(reply["completions"]) == set(reply["completionMetadata"]), reply
        report["byte-key"] = result
    return report

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("PASS native require-prefix context, recovery, strict target and shadow controls")

if __name__ == "__main__":
    main()
