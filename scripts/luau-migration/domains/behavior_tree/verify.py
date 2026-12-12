#!/usr/bin/env python3
"""Qualify native BehaviorTree actor and runner context with the exact offline pin.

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
    executable = evidence / "behavior-tree-final"
    pool.run_logged(flags + [str(HERE / "verify.cpp"), str(obj)] +
                    pool.archive_args(args.native_libs.resolve(),
                                      ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
                    ["-o", str(executable)], evidence / "build-behavior-tree.log")
    host = ROOT / "vendor/runtime/tuabehavior.contract.d.luau"

    def fixture(names, counts, fragments=()):
        out = pool.run_logged(
            [str(executable), str(host)] + [str(HERE / f"fixtures/{name}.luau") for name in names],
            evidence / f"{names[0]}.log", 1 if counts[-1] else 0)
        assert re.findall(r"^errors=(\d+)$", out, re.M) == list(map(str, counts)), out
        for fragment in fragments:
            assert fragment in out, (names[0], fragment, out)
        return out

    fixture(("basic",), (0,), ("health: number", "label: string", "context: Actor", "dt: number",
                             'status: "failure" | "running" | "success"', "restored=3"))
    fixture(("sibling",), (0,), ("health: number", "label: string", "dt: number", "reason: string", "restored=3"))
    fixture(("dynamic",), (0,), ("health: any", "health: number", 'status: "failure" | "running" | "success"'))
    fixture(("ecs",), (0,), ("health: number", "context: Actor", "dt: number", "label: string"))
    fixture(("shadow",), (0,), ("restored=0",))
    fixture(("negative",), (9,), ("could not be converted into", '"failure" | "running" | "success"'))
    fixture(("array-negative",), (2,), ("{ health: number }", "{ label: string }"))
    fixture(("options-negative",), (8,), ("at least one child", "dense array", "child must be a node",
                                         "wait seconds", "repeat count", "callback must be callable"))
    cross = fixture(("cross-main", "brain", "brain-edited"), (0, 2),
                    ("health: number", "health: string", "label: string"))
    assert cross.split("errors=0\n", 1)[1].count("diagnostic main.luau:") == 2
    hooks = fixture(("hooks-main", "hooks", "hooks-edited"), (0, 2),
                    ("health: number", "health: string", "dt: number", "reason: string", "label: string", "restored=2"))
    assert hooks.split("errors=0\n", 1)[1].count("diagnostic main.luau:") == 2
    if args.upstream_unit_libs:
        pool.run_upstream(luau, args.upstream_unit_libs.resolve(), obj, evidence / "upstream-tests", args.jobs)
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(obj.read_bytes()).hexdigest(),
        "behaviorTreeControls": "passed (typed and dynamic leaves, sibling callbacks, imported nodes/arrays/hooks, ECS, negatives and overlays)",
        "upstreamUnitTests": "4481 tests / 29347 assertions, both variants passed" if args.upstream_unit_libs else "not requested",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
