#!/usr/bin/env python3
"""Check owned Audio Workbench original spans and resolved asset identities."""
import argparse
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ANALYZER = HERE.parents[1] / "analyzer"
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, source  # noqa: E402
from prepare_contextual_assignment import SOLVER_SHA256  # noqa: E402
from prepare_context import digest  # noqa: E402

spec = importlib.util.spec_from_file_location("pool_controls", HERE.parent / "object_pool/verify.py")
pool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pool)


def raw(text, span):
    lines = text.encode().splitlines(keepends=True)
    start, end = span["start"], span["end"]
    a = sum(map(len, lines[:start[0]])) + start[1]
    b = sum(map(len, lines[:end[0]])) + end[1]
    return text.encode()[a:b].decode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--audio-evidence", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    audio = args.audio_evidence.resolve()
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    lsp = source(args.deps.resolve(), PINS["luau_lsp"], "luau-lsp")
    context = audio / "context"
    assert digest((context / "Analysis/src/ConstraintSolver.cpp").read_bytes()) == SOLVER_SHA256
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG", f"-I{context / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM"))
    flags.extend(["-isystem", str(lsp / "extern/json/include")])
    executable = evidence / "audio-graph"
    pool.run_logged(flags + [str(HERE / "verify_graph.cpp"), str(audio / "ConstraintSolver.o")] +
                    pool.archive_args(args.native_libs.resolve(), ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
                    ["-o", str(executable)], evidence / "build.log")
    fixture = HERE / "fixtures/workbench.luau"
    result = pool.run_logged([str(executable), str(audio / "host.d.luau"), str(fixture)], evidence / "graph.log")
    before, after = map(json.loads, result.splitlines())
    authored = fixture.read_text()
    edited = "-- unrelated edit above the graph\n" + authored.replace("assets/jump.wav", "assets/jump2.wav")
    for graph, text, path in ((before, authored, "assets/jump.wav"), (after, edited, "assets/jump2.wav")):
        assert len(graph) == 1, graph  # same-name ordinary shadow excluded
        system = graph[0]
        assert system["ordinal"] == 0 and raw(text, system["span"]) == "audioSystem(config)", system
        assert raw(text, system["configurationSpan"]).startswith("{"), system
        buses = system["busItems"]
        assert [item["name"] for item in buses] == ["UI:🎵", "music"]
        assert raw(text, buses[0]["span"]) == '"UI:🎵"'
        properties = {fact["name"]: fact for fact in buses[0]["properties"]}
        assert properties["volume"]["kind"] == "dynamic" and properties["volume"]["value"] is None
        assert raw(text, properties["volume"]["span"]) == "gain"
        cue, computed = system["cueItems"]
        assert cue["source"]["assetPath"] == path and cue["source"]["loader"] == "love.audio.newSource"
        assert path in raw(text, cue["source"]["span"])
        assert computed["source"]["kind"] == "computed" and computed["source"]["assetPath"] is None
        assert computed["source"]["loader"] is None  # same-name sound shadow excluded
        fade = next(fact for fact in cue["properties"] if fact["name"] == "fadeIn")
        assert fade["kind"] == "authoredExpression" and fade["value"] == raw(text, fade["span"])
        scene = system["sceneItems"][0]
        assert scene["name"] == "battle" and scene["layers"][0]["name"] == "drums"
        assert scene["layers"][0]["source"]["assetPath"] == "assets/drums.wav"
    assert after[0]["span"]["start"][0] == before[0]["span"]["start"][0] + 1
    (evidence / "report.json").write_text(json.dumps({"before": before, "after": after}, indent=2, ensure_ascii=False) + "\n")
    print("Actual checked Audio graph and original projected source ownership PASS")


if __name__ == "__main__":
    main()
