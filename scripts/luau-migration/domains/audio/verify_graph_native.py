#!/usr/bin/env python3
"""Production owned Audio graph, candidate closure, warm and overlay controls."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_delta import Session, delta  # noqa: E402
from verify_editor_intelligence import initial  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--definitions", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    defs = args.definitions.read_text()
    fixture = (HERE / "fixtures/workbench.luau").read_text()
    game = fixture.replace("audioSystem(config)", "make(config)")
    game = game.replace("--!strict\n", '--!strict\nlocal make = require("factory")\n', 1)
    # Remove the intentionally shadowed local from this module: importing an
    # aliased factory alone must qualify the reverse closure candidate.
    game = game.split("\ndo\n", 1)[0] + "\nreturn audio\n"
    assert "audioSystem" not in game
    stub = "@tua-host-modules/tuaaudio.luau"
    sources = {
        "entry.tua": "return 1\n",
        "untouched.luau": "return 2\n",
        "factory.luau": "return audioSystem\n",
        "game.tua": game,
        "explicit.luau": 'local make = require("tuaaudio")\nreturn make({ cues = { click = { source = sound("click.wav") } } })\n',
        "shadow.tua": "local function audioSystem(config) return config end\nreturn audioSystem({cues={fake={}}})\n",
        stub: '--!strict\nlocal function runtime(): typeof(audioSystem)\n  error("analysis-only runtime interface")\nend\nreturn runtime()\n',
    }
    edges = [
        {"from": "game.tua", "literal": "factory", "to": "factory.luau"},
        {"from": "explicit.luau", "literal": "tuaaudio", "to": stub},
    ]
    request = initial(sources, "entry.tua", [], definitions=defs, edges=edges)
    request["sourceChanges"][stub]["role"] = "host-interface"
    request["nativeDomains"] = ["game", "love"]
    graph_query = {"id": "graph", "line": 0, "column": 0, "complete": False, "operation": "audio-graph"}
    report = {}

    with Session(args.library) as session:
        report["ordinary"] = session(request)
        ordinary = report["ordinary"]
        assert ordinary["status"] == "checked" and not ordinary["diagnostics"], ordinary
        assert "audioGraphs" not in ordinary, ordinary
        assert ordinary["metrics"]["checkedModules"] == ["entry.tua"], ordinary
        graph = delta(1, 1)
        graph.update({"entry": "entry.tua", "queries": [graph_query], "allowIncomplete": True})
        report["initial"] = session(graph)
        first = report["initial"]
        assert first["status"] == "checked", first
        assert set(first["audioGraphs"]) == {"game.tua", "explicit.luau"}, first
        targets = {"factory.luau", "game.tua", "explicit.luau", "shadow.tua"}
        assert set(first["metrics"]["audioGraphModules"]) == targets, first["metrics"]
        assert set(first["metrics"]["audioGraphCapturedModules"]) == targets, first["metrics"]
        assert "untouched.luau" not in first["metrics"]["checkedModules"], first["metrics"]
        assert first["audioGraphs"]["game.tua"][0]["cueItems"][0]["source"]["assetPath"] == "assets/jump.wav"
        assert first["audioGraphs"]["explicit.luau"][0]["cueItems"][0]["source"]["loader"] == "sound"
        report["warm"] = session(graph)
        warm = report["warm"]
        assert warm["audioGraphs"] == first["audioGraphs"], warm
        assert not warm["metrics"]["checkedModules"] and not warm["metrics"]["audioGraphCapturedModules"], warm["metrics"]

        edited = game.replace("assets/jump.wav", "assets/jump2.wav")
        overlay = delta(2, 1)
        overlay.update({"entry": "entry.tua", "queries": [graph_query], "allowIncomplete": True,
                        "sourceChanges": {"game.tua": {"version": 8, "text": edited}}})
        report["overlay"] = session(overlay)
        changed = report["overlay"]
        assert changed["status"] == "checked", changed
        assert changed["metrics"]["checkedModules"] == ["game.tua"], changed["metrics"]
        assert changed["metrics"]["audioGraphCapturedModules"] == ["game.tua"], changed["metrics"]
        assert changed["audioGraphs"]["game.tua"][0]["cueItems"][0]["source"]["assetPath"] == "assets/jump2.wav"
        assert changed["audioGraphs"]["explicit.luau"] == first["audioGraphs"]["explicit.luau"]

        removed = delta(3, 2)
        removed.update({"entry": "entry.tua", "queries": [graph_query], "allowIncomplete": True,
                        "sourceChanges": {"factory.luau": {"version": 9, "text": "return function(options) return options end\n"}}})
        report["factory_removed"] = session(removed)
        current = report["factory_removed"]
        assert current["status"] == "checked", current
        assert set(current["audioGraphs"]) == {"explicit.luau"}, current
        assert "game.tua" not in current["metrics"]["audioGraphModules"], current["metrics"]
        assert not current["metrics"]["frontendRebuilt"], current["metrics"]

    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print("Native Audio graph candidate closure, actual identity, warm and overlay ownership PASS")


if __name__ == "__main__":
    main()
