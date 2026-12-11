#!/usr/bin/env python3
"""Actual retained registry/character interface facts for authored DSL editing."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial

QUERY = [{"id": "dialogue-registry", "line": 0, "column": 0, "complete": False, "operation": "dialogue-registry"}]


def registry(response):
    assert response["status"] == "checked", response
    details = response["queries"][0]["details"]
    assert details["kind"] == "dialogue-registry", details
    return details["facts"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    definitions = (ROOT / "vendor/runtime/tuasave.contract.d.luau").read_text() + "\n" + (ROOT / "vendor/runtime/tuadialogue.contract.d.luau").read_text()
    factory = (HERE / "fixtures/character-factory.luau").read_text()
    sources = {
        "forward.tua": 'return require("characters")\n',
        "characters.luau": factory,
        "context.tua": '''return Dialogue.context({
  facts = Save.shape(Save.record({ nickname = Save.optional(Save.string()), coins = Save.number(1) })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
''',
        "events.tua": '''return Dialogue.events({ reward = Save.shape(Save.record({ score = Save.number(0) })) })\n''',
        "actions.tua": '''return Dialogue.actions({
  buy = { payload = Save.shape(Save.record({ item = Save.string("") })), effect = "consequential" },
})
''',
        "unrelated.tua": 'return 3\n',
    }
    request = initial(sources, "forward.tua", QUERY, definitions=definitions,
        edges=[{"from": "forward.tua", "literal": "characters", "to": "characters.luau"}])
    request["nativeDomains"] = ["game"]
    evidence = {}
    with Session(args.library) as session:
        evidence["cold"] = cold = session(request)
        facts = registry(cold)
        assert not cold["diagnostics"], cold
        assert set(cold["metrics"]["checkedModules"]) == {"forward.tua", "characters.luau"}
        guide = facts["characters"]["Guide"]
        assert guide["origin"]["module"] == "characters.luau" and guide["origin"]["span"]["start"] == [1,2]
        assert guide["name"] == "Guide" and guide["portrait"] == "guide.png"
        assert guide["expressions"]["happy"]["portrait"] == "guide-happy.png"
        assert guide["expressions"]["happy"]["origin"]["module"] == "characters.luau"
        evidence["warm"] = warm = session(delta(1,1) | {"entry":"forward.tua","queries":QUERY})
        assert registry(warm) == facts and not warm["metrics"]["checkedModules"] and not warm["metrics"].get("dialogueRegistryCaptured"), warm
        edited = factory.replace('return {\n  Guide = {','local Guide = {', 1)
        # Use the actual authored record value, not a generated type stand-in.
        edited = edited.rsplit("  },\n}", 1)[0] + '}\nreturn { Guide = Guide, Scout = Guide }\n'
        evidence["edit"] = edit = session(delta(2,1) | {"entry":"forward.tua","queries":QUERY,
            "sourceChanges":{"characters.luau":{"version":20,"text":edited}}})
        assert not edit["diagnostics"] and not edit["metrics"]["frontendRebuilt"], edit
        assert set(edit["metrics"]["checkedModules"]) == {"forward.tua", "characters.luau"}
        edited_facts = registry(edit)
        assert set(edited_facts["characters"]) == {"Guide", "Scout"}, edited_facts
        assert edited_facts["characters"]["Scout"]["name"] == "Guide"
        def excerpt(origin):
            text = sources[origin["module"]].splitlines()
            start, end = origin["span"]["start"], origin["span"]["end"]
            assert start[0] == end[0], origin
            return text[start[0]][start[1]:end[1]]
        for name in ("context", "events", "actions"):
            evidence[name] = response = session(delta(2,2) | {"entry": name + ".tua", "queries": QUERY})
            facts = registry(response)
            assert not response["diagnostics"], response
            assert facts["origins"][name]["module"] == name + ".tua", facts
            if name == "context":
                field = next(field for field in facts["contextFields"] if field["path"] == "context.nickname")
                assert field["optional"] and field["type"] == "string" and excerpt(field["origin"]) == "nickname", field
            elif name == "events":
                payload = facts["events"]["reward"]
                field = payload["fields"][0]
                assert field["path"] == "score" and field["type"] == "number" and field["scalar"] and not field["optional"]
                assert excerpt(payload["origin"]) == "reward" and excerpt(field["origin"]) == "score"
            else:
                payload = facts["actions"]["buy"]
                field = payload["fields"][0]
                assert field["path"] == "item" and field["type"] == "string" and field["scalar"] and not field["optional"]
                assert excerpt(payload["origin"]) == "buy" and excerpt(field["origin"]) == "item"
    # Actual resolved Dialogue constructor magic preserves scalar map
    # leaves that the pinned contextual dictionary otherwise hides.
    fixtures = HERE / "fixtures"
    sources = {
        "main.luau": (fixtures / "arguments-positive.luau").read_text(),
        "factory.luau": (fixtures / "arguments-factory.luau").read_text(),
    }
    request = initial(sources, "main.luau", [], definitions=definitions,
                      edges=[{"from": "main.luau", "literal": "factory", "to": "factory.luau"}])
    request["nativeDomains"] = ["game"]
    with Session(args.library) as session:
        evidence["argumentMapCold"] = cold = session(request)
        assert cold["status"] == "checked" and not cold["diagnostics"], cold
        evidence["argumentMapEdit"] = edit = session(delta(2, 1) | {
            "entry": "main.luau", "queries": [],
            "sourceChanges": {"main.luau": {"version": 20,
                "text": (fixtures / "arguments-negative.luau").read_text()}}})
        assert edit["status"] == "checked" and len(edit["diagnostics"]) == 8, edit
        assert all(item["module"] == "main.luau" for item in edit["diagnostics"]), edit
        assert edit["metrics"]["checkedModules"] == ["main.luau"] and not edit["metrics"]["frontendRebuilt"], edit
        evidence["argumentMapWarm"] = warm = session(delta(2, 2) | {"entry": "main.luau", "queries": []})
        assert warm["diagnostics"] == edit["diagnostics"] and not warm["metrics"]["checkedModules"], warm
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(evidence, indent=2, ensure_ascii=False) + "\n")
    print("Actual checked DSL registry/character facts, scalar arguments, real origins and warm overlay PASS")


if __name__ == "__main__":
    main()
