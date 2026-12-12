#!/usr/bin/env python3
"""Prove the trusted ObjectPool ordered-context hook on the exact offline pin.

The isolated solver object is linked before the pinned archive for this
research control; production CMake substitutes the source in Luau.Analysis.
No fixture runtime code is executed.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ANALYZER = HERE.parents[1] / "analyzer"
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, source  # noqa: E402
from prepare_context import prepare  # noqa: E402
from prepare_ordered import prepare_ordered  # noqa: E402


def run_logged(command, log, expected=0):
    result = subprocess.run(command, text=True, capture_output=True, timeout=900)
    log.write_text(result.stdout + result.stderr)
    if result.returncode != expected:
        raise RuntimeError(f"{command[0]} exited {result.returncode} (expected {expected}): {log}")
    return result.stdout


def archive_args(path, names):
    return [str(path / f"libLuau.{name}.a") for name in names]


def run_pool(luau, libs, evidence, cxx):
    base = prepare(luau, evidence / "context-base")
    ordered = prepare_ordered(base, evidence / "context")
    include_names = ("Analysis", "Ast", "Common", "Config", "Compiler", "VM")
    flags = [cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG",
             f"-I{ordered / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in include_names)
    obj = evidence / "ConstraintSolver.o"
    run_logged(flags + ["-c", str(ordered / "Analysis/src/ConstraintSolver.cpp"), "-o", str(obj)],
               evidence / "build-solver.log")
    executable = evidence / "pool-order-final"
    run_logged(flags + [str(HERE / "verify.cpp"), str(obj)] +
               archive_args(libs, ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
               ["-o", str(executable)], evidence / "build-pool.log")

    def fixture(name, errors, fields=(), required=()):
        command = [str(executable), str(HERE / "host.d.luau"), str(HERE / f"fixtures/{name}.luau")]
        stdout = run_logged(command, evidence / f"{name}.log", 0 if errors == 0 else 1)
        assert re.findall(r"^errors=(\d+)$", stdout, re.M) == [str(errors)], stdout
        for fragment in (*fields, *required):
            assert fragment in stdout, (name, fragment, stdout)

    fixture("inline", 0, ("hp: number", "label: string"))
    fixture("method", 0, ("hp: number", "label: string", "equipped: boolean"))
    fixture("no-callback", 0, ("hp: number",))
    fixture("negative", 4, ("hp: number",), ("Key 'missing'", "could not be converted into 'boolean'"))
    fixture("invalid-options", 6, required=("could not be converted into 'number?'", "ObjectPoolOptions"))
    fixture("shadow", 0, ("hp: number",))
    command = [str(executable), str(HERE / "host.d.luau"), str(HERE / "fixtures/cross-main.luau"),
               str(HERE / "fixtures/factory.luau"), str(HERE / "fixtures/factory-edited.luau")]
    cross = run_logged(command, evidence / "cross-edit.log", 1)
    first, edited = cross.split("errors=0\n", 1)
    assert first.count("hp: number") == 2 and "label: string" in first and "equipped: boolean" in first
    assert edited.count("hp: string") == 2 and "errors=2" in edited
    assert edited.count("diagnostic main.luau:") == 2
    return obj


def run_upstream(luau, original_libs, obj, evidence, jobs):
    """Compile the exact 88 upstream UnitTest source files, then link twice."""
    evidence.mkdir(parents=True, exist_ok=True)
    text = (luau / "Sources.cmake").read_text().split("target_sources(Luau.UnitTest PRIVATE", 1)[1].split("endif()", 1)[0]
    sources = re.findall(r"\btests/[^\s)]+\.cpp\b", text)
    assert len(sources) == 88, sources
    includes = [luau / name / "include" for name in
                ("Common", "Analysis", "Ast", "Config", "VM", "Compiler", "CodeGen", "CLI", "Require")]
    includes.append(luau / "extern")
    libraries = archive_args(original_libs, ("Analysis", "Compiler", "CodeGen", "Config", "Ast", "VM", "Common"))
    quote = lambda path: '"' + str(path) + '"'
    cmake = ("cmake_minimum_required(VERSION 3.20)\n"
             "project(TuaPinnedUnitControls LANGUAGES CXX)\n"
             "set(CMAKE_CXX_STANDARD 17)\nset(CMAKE_CXX_STANDARD_REQUIRED ON)\n"
             "add_library(unit-objects OBJECT\n"
             + "\n".join("  " + quote(luau / path) for path in sources) + ")\n")
    cmake += "target_include_directories(unit-objects PRIVATE " + " ".join(map(quote, includes)) + ")\n"
    cmake += "target_compile_definitions(unit-objects PRIVATE DOCTEST_CONFIG_DOUBLE_STRINGIFY NDEBUG)\n"
    cmake += "target_compile_options(unit-objects PRIVATE -O0 -frtti)\n"
    cmake += "add_executable(pinned-unit-baseline $<TARGET_OBJECTS:unit-objects>)\n"
    cmake += f"add_executable(pinned-unit-ordered $<TARGET_OBJECTS:unit-objects> {quote(obj)})\n"
    cmake += f"set_source_files_properties({quote(obj)} PROPERTIES EXTERNAL_OBJECT TRUE GENERATED TRUE)\n"
    for target in ("pinned-unit-baseline", "pinned-unit-ordered"):
        cmake += f"target_link_libraries({target} PRIVATE " + " ".join(map(quote, libraries)) + ")\n"
    cmake_file = evidence / "CMakeLists.txt"
    if not cmake_file.is_file() or cmake_file.read_text() != cmake:
        cmake_file.write_text(cmake)
    build = evidence / "build"
    run_logged(["cmake", "-S", str(evidence), "-B", str(build), "-G", "Ninja"],
               evidence / "configure.log")
    run_logged(["cmake", "--build", str(build), "--parallel", str(jobs)], evidence / "build.log")
    for name in ("baseline", "ordered"):
        result = run_logged([str(build / f"pinned-unit-{name}")], evidence / f"{name}.log")
        assert re.search(r"test cases:\s+4481\s+\|\s+4481 passed\s+\|\s+0 failed\s+\|\s+0 skipped", result), result
        assert re.search(r"assertions:\s+29347\s+\|\s+29347 passed\s+\|\s+0 failed", result), result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True, help="Verified pinned M1 archives")
    parser.add_argument("--native-libs", type=Path, required=True, help="Existing pinned native static library directory")
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--upstream-unit-libs", type=Path, help="Unmodified pinned upstream static library directory")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    obj = run_pool(luau, args.native_libs.resolve(), evidence, args.cxx)
    if args.upstream_unit_libs:
        run_upstream(luau, args.upstream_unit_libs.resolve(), obj, evidence / "upstream-tests", args.jobs)
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(obj.read_bytes()).hexdigest(),
        "poolControls": "passed",
        "upstreamUnitTests": "4481 tests / 29347 assertions, both variants passed" if args.upstream_unit_libs else "not requested",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
