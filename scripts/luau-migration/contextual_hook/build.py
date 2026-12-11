#!/usr/bin/env python3
"""Build the narrow contextual hook experiment in an isolated work directory.

Requires the already-qualified native analyzer build and does not rebuild or
patch those upstream sources, static libraries, or the production adapter.
"""

import argparse
import hashlib
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SPIKES = HERE.parent
REPO = SPIKES.parents[1]
ADAPTER_BASE = "a60527314ba598d19c069b58bc2379ef66997dbb"
sys.path.insert(0, str(SPIKES / "analyzer"))
from build_native import PINS, source  # noqa: E402

SOLVER = "Analysis/src/ConstraintSolver.cpp"
SOLVER_SHA256 = "c6b70dc949e2172b27724f04c5d9c5df3d5d1e6c4f5c442e970260ef64167fbe"
PATCHED_SHA256 = "67bf09bf3c4bf408c17f66b1d30b5e64c57654a3a860e27d217951ae462e25da"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(*args, **kwargs):
    subprocess.run(args, check=True, **kwargs)


def patch(work, name):
    run("patch", "-p1", "-F", "0", "-i", str(HERE / name), cwd=work)


def cpp_options(luau):
    return [f"-I{luau / name / 'include'}"
            for name in ("Analysis", "Ast", "Common", "Config", "Compiler", "VM")]


def libraries(build, codegen=False):
    names = ["Analysis", "Ast", "Config", "Compiler"]
    if codegen:
        names.append("CodeGen")
    names += ["VM", "Common"]
    return [str(build / f"libLuau.{name}.a") for name in names]


def test_suite(luau, build, work, jobs):
    # Compile upstream's exact test translation units once, then link an
    # unchanged and a patched executable against the SAME native archives.
    test = work / "upstream-tests"
    test.mkdir(exist_ok=True)
    cmake_sources = (luau / "Sources.cmake").read_text()
    test_sources = re.search(
        r"target_sources\(Luau\.UnitTest PRIVATE\s+(.*?)\)\s*endif\(",
        cmake_sources, re.S,
    )[1].split()
    sources = " ".join(f'"{luau / name}"' for name in test_sources if name.endswith(".cpp"))
    includes = " ".join(f'"{luau / name}"' for name in (
        "Analysis/include", "Ast/include", "Common/include", "Config/include",
        "Compiler/include", "VM/include", "CodeGen/include", "extern",
    ))
    archives = " ".join(f'"{path}"' for path in libraries(build, codegen=True))
    cmake = f"""cmake_minimum_required(VERSION 3.10)
project(context_upstream_tests LANGUAGES CXX)
add_library(tests OBJECT {sources})
target_compile_features(tests PRIVATE cxx_std_17)
target_compile_definitions(tests PRIVATE DOCTEST_CONFIG_DOUBLE_STRINGIFY)
target_include_directories(tests PRIVATE {includes})
target_compile_options(tests PRIVATE -O1 -DNDEBUG -Wall -Wimplicit-fallthrough -Wsign-compare)
add_executable(unmodified $<TARGET_OBJECTS:tests>)
target_link_libraries(unmodified PRIVATE {archives})
add_executable(patched $<TARGET_OBJECTS:tests> "{work / 'ConstraintSolver.o'}")
target_link_libraries(patched PRIVATE {archives})
"""
    (test / "CMakeLists.txt").write_text(cmake)
    options = []
    if platform.system() == "Darwin":
        options.append(f"-DCMAKE_OSX_ARCHITECTURES={platform.machine()}")
    run("cmake", "-S", str(test), "-B", str(test / "build"), "-G", "Ninja", *options)
    run("cmake", "--build", str(test / "build"), "-j", str(jobs))
    for name in ("unmodified", "patched"):
        with (test / f"{name}.log").open("w") as log:
            # The upstream test runner selects its own feature flag matrix.
            status = subprocess.run([str(test / "build" / name)], cwd=luau,
                                    stdout=log, stderr=subprocess.STDOUT).returncode
        print(f"Upstream {name} suite exit={status}; see {test / (name + '.log')}")
        if status:
            raise SystemExit(status)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path)
    parser.add_argument("--work", required=True, type=Path,
                        help="Empty isolated directory (normally ignored internal/ evidence)")
    parser.add_argument("--upstream-tests", action="store_true")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    deps = args.deps.resolve()
    luau = source(deps, PINS["luau"], "luau")
    lsp = source(deps, PINS["luau_lsp"], "luau-lsp")
    build = deps / "build/luau"
    work = args.work.resolve()
    if work.exists() and any(work.iterdir()):
        raise ValueError("Use an empty isolated work directory; do not overwrite evidence")
    work.mkdir(parents=True, exist_ok=True)
    if digest(luau / SOLVER) != SOLVER_SHA256:
        raise ValueError("Pinned ConstraintSolver source does not match")
    (work / SOLVER).parent.mkdir(parents=True)
    (work / "Analysis/include/Luau").mkdir(parents=True)
    shutil.copy2(luau / SOLVER, work / SOLVER)
    patch(work, "upstream-54a2ea0-context.patch")
    if digest(work / SOLVER) != PATCHED_SHA256:
        raise ValueError("Patched ConstraintSolver source does not match")

    for directory, files in (
        ("analyzer", ("adapter.cpp", "ecs_magic.hpp")),
        ("domains", ("projection.hpp",)),
    ):
        (work / directory).mkdir()
        for file in files:
            relative = (SPIKES / directory / file).relative_to(REPO).as_posix()
            # Preserve reproducibility as the migration evolves: use the
            # committed adapter that this fixture patch was tested against.
            data = subprocess.check_output(
                ["git", "-C", str(REPO), "show", f"{ADAPTER_BASE}:{relative}"]
            )
            (work / directory / file).write_bytes(data)
    patch(work, "adapter-fixture.patch")
    shutil.copy2(HERE / "contextual_magic.hpp", work / "analyzer/contextual_magic.hpp")

    arch = []
    if platform.system() == "Darwin":
        arch = ["-arch", platform.machine()]
        shared = "-dynamiclib"
        suffix = ".dylib"
    elif platform.system() == "Linux":
        shared = "-shared"
        suffix = ".so"
    else:
        raise ValueError("Native experiment qualifies macOS and Linux only")
    flags = ["c++", "-std=c++17", "-fPIC", *arch, f"-I{work / 'Analysis/include'}",
             *cpp_options(luau)]
    solver = str(work / "ConstraintSolver.o")
    adapter = str(work / "adapter.o")
    run(*flags, "-O3", "-DNDEBUG", "-Wall", "-Wimplicit-fallthrough", "-Wsign-compare",
        "-c", str(work / SOLVER), "-o", solver)
    run(*flags, "-O2", "-isystem", str(lsp / "extern/json/include"),
        "-c", str(work / "analyzer/adapter.cpp"), "-o", adapter)
    native = libraries(build)
    for name, replacement in (("libcontext", [solver]), ("libcontext_unpatched", [])):
        lib = work / (name + suffix)
        run("c++", shared, *arch, adapter, *replacement, *native, "-o", str(lib))
        print(f"{digest(lib)}  {lib}")
    if args.upstream_tests:
        test_suite(luau, build, work, args.jobs)


if __name__ == "__main__":
    main()
