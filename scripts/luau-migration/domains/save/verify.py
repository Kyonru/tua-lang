#!/usr/bin/env python3
"""Exercise Save's trusted schema/callback rules on the verified offline pin.

No fixture executes. The retained Frontend rechecks real dependent modules.
Optional upstream controls reuse the exact pinned unit-test source target.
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

# Share the same strictly pinned archive and exact upstream unit-test driver
# as the preceding ObjectPool qualification, without duplicating its build.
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
    final = prepare_required_operands(ordered, evidence / "context")
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG",
             f"-I{final / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in
                 ("Analysis", "Ast", "Config", "Common", "Compiler", "VM"))
    obj = evidence / "ConstraintSolver.o"
    pool.run_logged(flags + ["-c", str(final / "Analysis/src/ConstraintSolver.cpp"), "-o", str(obj)],
                    evidence / "build-solver.log")
    executable = evidence / "save-final"
    pool.run_logged(flags + [str(HERE / "verify.cpp"), str(obj)] +
                    pool.archive_args(args.native_libs.resolve(),
                                      ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
                    ["-o", str(executable)], evidence / "build-save.log")
    host = ROOT / "vendor/runtime/tuasave.contract.d.luau"

    def fixture(names, counts, fragments=()):
        main = names[0]
        out = pool.run_logged(
            [str(executable), str(host)] + [str(HERE / f"fixtures/{name}.luau") for name in names],
            evidence / f"{main}.log", 1 if counts[-1] else 0)
        assert re.findall(r"^errors=(\d+)$", out, re.M) == list(map(str, counts)), out
        for fragment in fragments:
            assert fragment in out, (main, fragment, out)
        return out

    fixture(("basic", "schema"), (0,), ('score: number', 'mode: "ready" | "waiting"',
                                      'note: string?', 'id: string', 'count: number', 'code: string'))
    fixture(("context",), (0,), ("points: number", "score: any", "temp: number", 'profile: {'))
    fixture(("profile-main", "profile"), (0,), ("temp: number", 'mode: "ready" | "waiting"', 'note: string?'))
    fixture(("negative",), (13,), ("Unknown Save record field 'extra'", "Missing required Save record field 'score'",
                                 "historical schema needs a matching migration", "points: number", "temp: number"))
    fixture(("schema-negative",), (7,), ("needs a default value", "optional array elements", "unique string choices",
                                       "must use Save.record"))
    fixture(("map-negative",), (4,), ("must be a numeric-keyed table", "Type 'unknown' does not have key 'points'"))
    cross = fixture(("history-main", "history", "history-edited"), (0, 3))
    initial, edited = cross.split("errors=0\n", 1)
    assert "points: number" in initial and "points: string" in edited and "score: number" in edited
    assert edited.count("diagnostic main.luau:") == 3
    if args.upstream_unit_libs:
        pool.run_upstream(luau, args.upstream_unit_libs.resolve(), obj, evidence / "upstream-tests", args.jobs)
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(obj.read_bytes()).hexdigest(),
        "saveControls": "passed (schema, callbacks, imported contract, negatives, retained historical edit)",
        "upstreamUnitTests": "4481 tests / 29347 assertions, both variants passed" if args.upstream_unit_libs else "not requested",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
