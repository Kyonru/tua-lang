#!/usr/bin/env python3
"""Qualify audio configuration relationships in one exact pinned Luau Frontend."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ANALYZER = HERE.parents[1] / "analyzer"
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, prepare_native_context, source  # noqa: E402

spec = importlib.util.spec_from_file_location("pool_controls", HERE.parent / "object_pool/verify.py")
pool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pool)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--love-definitions", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    context = prepare_native_context(luau, evidence)
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG", f"-I{context / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM"))
    obj = evidence / "ConstraintSolver.o"
    pool.run_logged(flags + ["-c", str(context / "Analysis/src/ConstraintSolver.cpp"), "-o", str(obj)],
                    evidence / "build-solver.log")
    executable = evidence / "audio-final"
    pool.run_logged(flags + ["-Wall", "-Wextra", "-Wno-unused-parameter", str(HERE / "verify.cpp"), str(obj)] +
                    pool.archive_args(args.native_libs.resolve(), ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
                    ["-o", str(executable)], evidence / "build-audio.log")
    host = evidence / "host.d.luau"
    host.write_text(args.love_definitions.read_text() + "\n" +
                    (ROOT / "vendor/runtime/tuaaudio.contract.d.luau").read_text())

    def fixture(names, counts, fragments=()):
        command = [str(executable), str(host)]
        command.extend(str(HERE / f"fixtures/{name}.luau") for name in names)
        out = pool.run_logged(command, evidence / f"{names[0]}.log", 1 if counts[-1] else 0)
        assert re.findall(r"^errors=(\d+)$", out, re.M) == list(map(str, counts)), out
        for fragment in fragments:
            assert fragment in out, (names[0], fragment, out)
        return out

    fixture(("main",), (0,), ("local voice: AudioVoice?", "local voice: AudioVoice",
        'local status: "rejected" | "started" | "stolen"', "local event: AudioBeatEvent",
        "local event: AudioVoiceStartedEvent", "local state: AudioControlState",
        "local previous: AudioControlState", "local bus: AudioSnapshotBus?",
        "local bus: AudioSnapshotBus", "expected (AudioBeatEvent) -> ()",
        "expected (AudioVoiceStartedEvent) -> ()"))
    fixture(("negative",), (14,), ("Audio voice limit must be a positive integer",
        "Audio bus hierarchy contains a cycle", "Audio configuration references unknown bus",
        "Audio configuration references unknown effect", "could not be converted into 'Source'",
        "Key 'missing' not found in table 'AudioBeatEvent'"))
    fixture(("arity-negative",), (7,), ("audioSystem expects one options table",
        "Audio event subscription requires a listener", "(AudioBeatEvent) -> ()"))
    fixture(("computed",), (2,), ('"jump"', '"master" | "sfx"'))
    fixture(("computed-options",), (0,))
    fixture(("computed-fade-negative",), (1,), ('"wrong"', '"smoothstep"'))
    fixture(("dynamic",), (0,))
    fixture(("shadow",), (0,), ("restored=0",))
    precise = "expected ({ bar: number?, beat: number?, position: number, state: string }) -> ()"
    fixture(("union",), (0,), (precise,))
    fixture(("union-negative",), (4,), (precise, "Key 'voice' not found", "number? and number"))
    cross = fixture(("cross-main", "factory", "factory-edited"), (0, 5),
        ("expected (AudioVoiceStartedEvent) -> ()", '"dash"', '"room"?', '"ambience" | "master"',
         '"exploration"', '"strings"'))
    assert cross.rsplit("errors=0\n", 1)[1].count("diagnostic main.luau:") == 5
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(obj.read_bytes()).hexdigest(),
        "hostDefinitionsSha256": hashlib.sha256(host.read_bytes()).hexdigest(),
        "audioControls": "passed (configuration/event unions, computed/dynamic, aliases, cross-module overlay, negatives)",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
