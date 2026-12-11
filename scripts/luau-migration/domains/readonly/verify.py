#!/usr/bin/env python3
"""Prove the trusted Readonly type function with exact pinned Luau objects."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from build_native import PINS, source
from prepare_readonly import FILES, prepare_readonly


def run(command, log, expected=0, timeout=180):
    result = subprocess.run([str(item) for item in command], text=True, capture_output=True, timeout=timeout)
    log.write_text(result.stdout + result.stderr)
    assert result.returncode == expected, log.read_text()
    return log.read_text()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--context", type=Path, required=True,
                        help="Previously exact-qualified late-generic-bound preparation")
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--unit-objects", type=Path)
    parser.add_argument("--codegen", type=Path)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    out = args.evidence.resolve()
    out.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    prepared = prepare_readonly(luau, args.context.resolve(), out / "prepared")
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG"]
    flags += [f"-I{luau / name / 'include'}" for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM")]
    libs = [args.native_libs.resolve() / f"libLuau.{name}.a" for name in ("Analysis", "Compiler", "Config", "Ast", "VM", "Common")]
    objects = [out / (Path(rel).stem + ".o") for rel in FILES]

    def compile_object(item):
        rel, obj = item
        run(flags + ["-c", prepared / rel, "-o", obj], out / (obj.stem + "-compile.log"))

    with ThreadPoolExecutor(max_workers=max(1, min(2, args.jobs))) as workers:
        list(workers.map(compile_object, zip(FILES, objects)))
    executable = out / "verify"
    run(flags + [HERE / "verify.cpp", *objects, *libs, "-o", executable], out / "verify-compile.log")
    report = {"pin": PINS["luau"]["revision"], "sourceHashes": {rel: hashes[1] for rel, hashes in FILES.items()}, "fixtures": {}}

    def fixture(name, count, names=(), fragments=()):
        command = [executable, HERE / "fixtures" / (name + ".luau")]
        command.extend(HERE / "fixtures" / (other + ".luau") for other in names)
        log = run(command, out / (name + ".log"), int(count != 0), 30)
        assert f"errors={count}\n" in log, log
        for fragment in fragments:
            assert fragment in log, log
        report["fixtures"][name] = count

    fixture("positive", 0)
    fixture("borrow", 0)
    fixture("generic", 0)
    fixture("generic-negative", 1, fragments=("is read-only",))
    fixture("generic-leak", 2, fragments=("Readonly<T>", "could not be converted into 'T'"))
    fixture("generic-wrapper", 0)
    fixture("generic-wrapper-negative", 6, fragments=("is read-only", "Readonly<T>", "could not be converted"))
    fixture("generic-wrapper-import", 0, ("generic-wrapper-factory",))
    fixture("generic-wrapper-import-negative", 2, ("generic-wrapper-factory",), ("is read-only", "could not be converted"))
    fixture("owner-write", 0)
    fixture("owner-write-negative", 2, fragments=("is read-only", "could not be converted"))
    fixture("assign", 3, fragments=("is read-only",))
    fixture("deep-negative", 19, fragments=("Read-only view cannot be mutated", "could not be converted"))
    fixture("alias-negative", 1, fragments=("reserved",))
    fixture("library", 0)
    fixture("library-shadow", 0)
    fixture("library-negative", 8, fragments=("is read-only", "Read-only view cannot be mutated"))
    fixture("import", 0, ("factory",))
    fixture("import-negative", 3, ("factory",), ("is read-only", "Read-only view cannot be mutated"))
    # The exact upstream UnitTest suite is re-linked against production
    # native baseline versus marker-only TUs. No test source is changed.
    if args.unit_objects:
        assert args.codegen
        units = sorted(args.unit_objects.resolve().rglob("*.o"))
        assert len(units) == 88
        for variant, changes in (("baseline", []), ("readonly", objects)):
            binary = out / f"pinned-unit-{variant}"
            run([args.cxx, *units, *changes, *libs[:2], args.codegen.resolve(), *libs[2:], "-o", binary],
                out / f"unit-link-{variant}.log")
            result = run([binary], out / f"unit-{variant}.log")
            assert re.search(r"test cases:\s+4481\s+\|\s+4481 passed\s+\|\s+0 failed\s+\|\s+0 skipped", result)
            assert re.search(r"assertions:\s+29347\s+\|\s+29347 passed\s+\|\s+0 failed", result)
        report["upstream"] = "4481/4481 tests and 29347/29347 assertions, both baseline and readonly"
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
