#!/usr/bin/env python3
"""Check actual early LÖVE callback declaration context against the previous pin."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ANALYZER = HERE.parents[1] / "analyzer"
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, prepare_native_context, source  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("deps", "native-libs", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    context = prepare_native_context(luau, out)
    previous = out / "context-assignment"
    flags = ["c++", "-std=c++17", "-O1", "-DNDEBUG", "-frtti"]
    flags += ["-I" + str(context / "Analysis/include")]
    flags += ["-I" + str(luau / name / "include")
              for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM")]
    libraries = [str(args.native_libs.resolve() / f"libLuau.{name}.a")
                 for name in ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")]
    probe = out / "probe.o"
    subprocess.run([*flags, "-c", str(HERE / "verify.cpp"), "-o", str(probe)], check=True)
    logs = {}
    for name, stage in (("control", previous), ("marked", context)):
        solver = out / (name + ".o")
        subprocess.run([*flags, "-c", str(stage / "Analysis/src/ConstraintSolver.cpp"), "-o", str(solver)], check=True)
        executable = out / name
        subprocess.run(["c++", str(probe), str(solver), *libraries, "-o", str(executable)], check=True)
        for fixture in ("unannotated", "negative", "ordinary", "shadow"):
            result = subprocess.run([str(executable)], input=(HERE / "fixtures" / (fixture + ".luau")).read_bytes(),
                                    capture_output=True, check=True)
            logs[fixture + "-" + name] = result.stdout.decode()
    assert '2:dt unknown' in logs["unannotated-control"]
    assert '6:key unknown' in logs["unannotated-control"]
    assert '2:dt number' in logs["unannotated-marked"]
    assert '6:key "a" | "b"' in logs["unannotated-marked"]
    assert '9:dt number' in logs["unannotated-marked"]
    assert logs["unannotated-marked"].endswith("errors=0\n")
    assert logs["negative-control"].endswith("errors=0\n")
    assert logs["negative-marked"].endswith("errors=1\n")
    assert "could not be converted into 'string'" in logs["negative-marked"]
    assert logs["ordinary-control"] == logs["ordinary-marked"]
    assert logs["shadow-control"] == logs["shadow-marked"]
    report = {"pin": PINS["luau"]["revision"],
              "solver": hashlib.sha256((context / "Analysis/src/ConstraintSolver.cpp").read_bytes()).hexdigest(),
              "logs": logs}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS contextual LÖVE callback declarations, aliases, negatives, ordinary/shadow")


if __name__ == "__main__":
    main()
