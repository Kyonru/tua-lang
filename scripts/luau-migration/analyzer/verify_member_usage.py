#!/usr/bin/env python3
"""Actual upstream AST occurrence/context controls for shared completion ranking."""
import argparse
import json
from pathlib import Path
from verify_delta import Session
from verify_editor_intelligence import initial, query, checked
from verify_editor_call_hierarchy import text
from verify_native_m2 import read_owned


def verify(library):
    report = {}
    prefix = '''local player = {name = "Ada", stats = {hp = 7}, pos = {x = 2}}
local obj = {move = function() end}
obj.move()
local value = player.stats.hp
-- player.name obj.fake()
local quoted = "player.name"
type Only = typeof(player.pos)
'''
    with Session(library) as native:
        source = prefix + "local result = player.stats.hp\n"
        scan = read_owned(native.lib, "tua_luau_scan_requires", source)
        assert scan["status"] == "checked" and scan["memberUsageLimited"] is False, scan
        uses = scan["memberUses"]
        assert [use["member"]["name"] for use in uses] == ["move", "hp", "stats", "hp", "stats"], uses
        assert uses[0]["call"] is True and uses[0]["receiver"]["name"] == "obj", uses
        for use in uses:
            for key in ("member", "receiver"):
                if key in use:
                    token = use[key]
                    assert text(source, token["span"]) == token["name"], token
        report["scan"] = scan
        huge = "local x = {}\n" + "x.a = 1\n" * 8193
        bound = read_owned(native.lib, "tua_luau_scan_requires", huge)
        assert bound["status"] == "checked" and bound["memberUsageLimited"] is True, bound
        assert bound["memberUses"] == []
        report["bound"] = {key: bound[key] for key in ("status", "memberUsageLimited", "memberUses")}

    for name, tail in (("complete", "stats.hp"), ("recovered", "")):
        source = prefix + f"local result = player.{tail}\n"
        q = query(source, "rank", "local result = player.", len("local result = player."))
        q["complete"] = True
        with Session(library) as native:
            result = native(initial({"main.tua": source}, "main.tua", [q]))
            reply = checked(result)["rank"]
            assert set(reply["completions"]) == {"name", "stats", "pos"}, reply
            context = reply["memberContext"]
            assert context["receiver"]["name"] == "player", context
            assert text(source, context["receiver"]["span"]) == "player"
            assert text(source, context["span"]) == (".stats" if tail else ".")
            report[name] = result
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("PASS actual upstream member-use scan, erased/comment controls, bounded rows and recovery context")


if __name__ == "__main__":
    main()
