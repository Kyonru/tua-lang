#!/usr/bin/env python3
"""Production native v2 Sprite construction facts, checker and editor queries."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys

from verify_native import DEP, MAIN, CONFIG, ROOT, query, span_text

sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--append-contract", action="store_true")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    definitions = args.definitions.read_text()
    if args.append_contract:
        definitions += "\n" + (ROOT / "vendor/runtime/tuaspritesheet.contract.d.luau").read_text()
    report = {}
    sources = {"main.luau": MAIN, "hat.luau": DEP, "unrelated.luau": "return 1"}
    edges = [{"from": "main.luau", "literal": "hat", "to": "hat.luau"}]

    def checked(result: dict, clean: bool = True) -> dict:
        assert result["status"] == "checked", result
        if clean:
            assert not result["diagnostics"], result
        return result

    def initial_request(sources: dict, edges: list[dict]) -> dict:
        request = initial(sources, "main.luau", [], definitions=definitions, edges=edges)
        request["nativeDomains"] = ["game", "love"]
        return request

    def saved(name: str, result: dict, clean: bool = True) -> dict:
        report[name] = result
        return checked(result, clean)

    with Session(args.library) as session:
        cold = saved("cold", session(initial_request(sources, edges)))
        assert set(cold["metrics"]["checkedModules"]) == {"main.luau", "hat.luau"}
        fact, = cold["spriteConstructions"]
        assert fact["qualified"] and fact["parenthesized"]
        assert [key["name"] for key in fact["animationKeys"]] == ["zeta", "alpha"]
        assert [span_text(MAIN, key["span"]) for key in fact["animationKeys"]] == ["zeta", "alpha"]
        preview, = cold["spritePreviews"]
        assert preview["name"] == "sheet" and not preview["truncated"]
        assert any(loader["literal"] == "assets/player.png" for loader in cold["assetLoaders"])

        warm = delta(1, 1)
        warm.update({"entry": "main.luau", "queries": [], "allowIncomplete": True})
        again = saved("warm", session(warm))
        assert again["spriteConstructions"] == cold["spriteConstructions"] and not again["metrics"]["checkedModules"]

        queries = [
            query(MAIN, "animation:pauseAtEnd", "loop-animation"),
            query(MAIN, "= loops", "loop-count", 2),
            query(MAIN, "= marker", "marker", 2),
            query(MAIN, "= frame", "frame", 2),
            query(MAIN, 'player("zeta")', "player-name", len('player("z'), True),
            query(MAIN, 'on("step"', "marker-name", len('on("s'), True),
            query(MAIN, 'child("hat")', "child-name", len('child("h'), True),
            query(MAIN, 'initial = "blink"', "child-initial", len('initial = "b'), True),
            query(MAIN, "nested.animations.blink", "child-origin", len("nested.animations.") + 1),
            query(MAIN, "make({", "signature", len("make(")),
        ]
        queries[-2]["operation"] = "definition"
        queries[-1]["operation"] = "signature"
        literal = query(MAIN, 'hat:play("blink")', "literal-origin", len('hat:play("b'))
        literal["operation"] = "definition"
        queries.append(literal)
        warm["queries"] = queries
        editor = saved("editor", session(warm))
        assert not editor["metrics"]["checkedModules"], editor
        actual = {reply["id"]: reply for reply in editor["queries"]}
        assert actual["loop-animation"]["type"] == "SpriteAnimation"
        assert actual["loop-count"]["type"] == "number"
        assert actual["marker"]["type"] == '"step"'
        assert actual["frame"]["type"] == "number"
        for name, expected in {
            "player-name": {"zeta", "alpha"}, "marker-name": {"step"},
            "child-name": {"hat"}, "child-initial": {"blink", "rest"},
        }.items():
            assert set(actual[name]["completions"]) == expected, actual[name]
        definition, = actual["child-origin"]["details"]["locations"]
        assert definition["module"] == "hat.luau" and span_text(DEP, definition["span"]) == "blink"
        signature, = actual["signature"]["details"]["signatures"]
        assert "SpriteSheetConfig" in signature["label"], signature
        definition, = actual["literal-origin"]["details"]["locations"]
        assert definition["module"] == "hat.luau" and span_text(DEP, definition["span"]) == "blink"

        overlay = delta(2, 1)
        overlay.update({
            "entry": "main.luau", "queries": [], "allowIncomplete": True,
            "sourceChanges": {"hat.luau": {"version": 20, "text": DEP.replace("blink =", "flash =")}},
        })
        edited = saved("overlay", session(overlay), False)
        assert set(edited["metrics"]["checkedModules"]) == {"hat.luau", "main.luau"}
        assert any('"blink"' in error["message"] for error in edited["diagnostics"]), edited
        restored = delta(3, 2)
        restored.update({
            "entry": "main.luau", "queries": [], "allowIncomplete": True,
            "sourceChanges": {"hat.luau": {"version": 21, "text": DEP}},
        })
        assert saved("restored", session(restored))["spriteConstructions"] == cold["spriteConstructions"]

    for name, source, qualified in [
        ("sugar", "return spriteSheet " + CONFIG, True),
        ("alias", "local a = spriteSheet\nlocal b = a\nreturn b " + CONFIG, True),
        ("trailingComment", "return spriteSheet(\n" + CONFIG + " -- comment\n)", True),
        ("nocheckZero", "--!nocheck\nreturn spriteSheet()", False),
        ("nocheckTwo", "--!nocheck\nreturn spriteSheet({}, {})", False),
        ("escapeAlias", "local make = spriteSheet\nreturn make", False),
    ]:
        with Session(args.library) as session:
            result = saved(name, session(initial_request({"main.luau": source}, [])))
            facts = result["spriteConstructions"]
            assert facts and all(fact["qualified"] == qualified for fact in facts), result

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS production Sprite native retained v2: " + hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
