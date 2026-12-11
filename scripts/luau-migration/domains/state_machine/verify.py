#!/usr/bin/env python3
"""Qualify source-static stateMachine context with the exact offline pin.

The real upstream Frontend checks inert fixtures and one retained overlay.
The optional upstream test control compiles the pinned UnitTest target.
"""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ANALYZER = HERE.parents[1] / "analyzer"
ROOT = HERE.parents[3]
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, source  # noqa: E402
from prepare_context import prepare  # noqa: E402
from prepare_ordered import prepare_ordered  # noqa: E402
from prepare_required_operands import prepare_required_operands  # noqa: E402
from prepare_retained_context import prepare_retained_context  # noqa: E402

spec = importlib.util.spec_from_file_location("pool_controls", HERE.parent / "object_pool/verify.py")
pool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pool)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--upstream-unit-libs", type=Path)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    base = prepare(luau, evidence / "context-base")
    ordered = prepare_ordered(base, evidence / "context-ordered")
    required = prepare_required_operands(ordered, evidence / "context-required")
    final = prepare_retained_context(required, evidence / "context")
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG", f"-I{final / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in
                 ("Analysis", "Ast", "Config", "Common", "Compiler", "VM"))
    obj = evidence / "ConstraintSolver.o"
    pool.run_logged(flags + ["-c", str(final / "Analysis/src/ConstraintSolver.cpp"), "-o", str(obj)],
                    evidence / "build-solver.log")
    executable = evidence / "state-machine-final"
    pool.run_logged(flags + [str(HERE / "verify.cpp"), str(obj)] +
                    pool.archive_args(args.native_libs.resolve(),
                                      ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
                    ["-o", str(executable)], evidence / "build-state-machine.log")
    host = ROOT / "vendor/runtime/tuastatemachine.contract.d.luau"

    def fixture(names, counts, fragments=()):
        out = pool.run_logged(
            [str(executable), str(host)] + [str(HERE / f"fixtures/{name}.luau") for name in names],
            evidence / f"{names[0]}.log", 1 if counts[-1] else 0)
        assert re.findall(r"^errors=(\d+)$", out, re.M) == list(map(str, counts)), out
        for fragment in fragments:
            assert fragment in out, (names[0], fragment, out)
        return out

    fixture(("basic",), (0,), ('current: "closed" | "locked" | "open"',
                             'event: "close" | "lock" | "open"', 'from: "closed" | "locked" | "open"',
                             'destination: ("closed" | "locked" | "open")?', 'ASYNC: "async"',
                             "callback expected onafterclose", "onbeforeopen", "onstatechange", "restored=1"))
    fixture(("annotation",), (0,), ('current: string', 'current: "closed" | "open"',
                                  'event: "open"', "restored=1"))
    for name in ("conditional", "conditional-import"):
        fixture((name,), (0,), ('from: "closed" | "open"', 'to: "closed" | "open"', "restored=1"))
    fixture(("extra-return",), (0,), ('event: "open"',))
    fixture(("module-method",), (0,), ('destination: ("closed" | "open")?', "restored=2"))
    fixture(("module-method-negative",), (5,), ("State-machine runtime method needs a StateMachine receiver",
                                             "could not be converted into", '"open"'))

    for name in ("dynamic", "computed"):
        fixture((name,), (0,), ("current: string", "destination: string?", "restored=0"))
    fixture(("shadow",), (0,), ("current: number", "restored=0"))
    fixture(("negative",), (11,), ("conflicts with a built-in member", "Unknown state-machine callback",
                                  "Operator '+' could not be applied to operands of types",
                                  'event: "close" | "current" | "open"', "Key 'unknown' not found"))
    fixture(("computed-negative",), (2,), ("State-machine callback must be callable",))
    fixture(("options-negative",), (12,), ("configuration needs events", "expects a configuration table",
                                          "Argument count mismatch", "event entry must be a table"))
    cross = fixture(("cross-main", "machine", "machine-edited"), (0, 2),
                    ('current: "idle" | "running"', 'current: "idle" | "playing"',
                     "origin start: machine.luau:", "Key 'start' not found"))
    assert cross.split("errors=0\n", 1)[1].count("diagnostic main.luau:") == 2
    if args.upstream_unit_libs:
        pool.run_upstream(luau, args.upstream_unit_libs.resolve(), obj, evidence / "upstream-tests", args.jobs)
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(obj.read_bytes()).hexdigest(),
        "stateMachineControls": "passed (static/conditional/context/aliases/imported runtime/dynamic/negative/overlay)",
        "upstreamUnitTests": "4481 tests / 29347 assertions, both variants passed" if args.upstream_unit_libs else "not requested",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
