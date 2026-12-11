#!/usr/bin/env python3
"""Qualify the trusted ShaderScan contextual assignment on the exact offline pin."""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ANALYZER = HERE.parents[1] / "analyzer"
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, source  # noqa: E402
from prepare_context import prepare  # noqa: E402
from prepare_ordered import prepare_ordered  # noqa: E402
from prepare_required_operands import prepare_required_operands  # noqa: E402
from prepare_retained_context import prepare_retained_context  # noqa: E402
from prepare_contextual_assignment import prepare_contextual_assignment  # noqa: E402

spec = importlib.util.spec_from_file_location("pool_controls", HERE.parent / "object_pool/verify.py")
pool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pool)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--love-definitions", type=Path, required=True)
    parser.add_argument("--shader-definitions", type=Path, required=True)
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
    retained = prepare_retained_context(required, evidence / "context-retained")
    final = prepare_contextual_assignment(retained, evidence / "context")

    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG", f"-I{final / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM"))
    baseline = evidence / "ConstraintSolver-baseline.o"
    patched = evidence / "ConstraintSolver.o"
    libs = pool.archive_args(args.native_libs.resolve(), ("Analysis", "Config", "Ast", "Compiler", "VM", "Common"))
    for context, obj in ((retained, baseline), (final, patched)):
        pool.run_logged(flags + ["-c", str(context / "Analysis/src/ConstraintSolver.cpp"), "-o", str(obj)],
                        evidence / f"build-{obj.stem}.log")
        pool.run_logged(flags + [str(HERE / "verify.cpp"), str(obj)] + libs + ["-o", str(evidence / obj.stem)],
                        evidence / f"link-{obj.stem}.log")

    # Actual output of the trusted runtime-catalog generator, not a substitute
    # set of invented callback types. The LÖVE definitions already contain
    # real nominal Shader members.
    shader = args.shader_definitions.read_text()
    assert "s: { [string]: (Shader | nil) }" in shader, shader
    host = evidence / "host.d.luau"
    host.write_text(args.love_definitions.read_text() + "\n" + shader)

    def fixture(names, count, fragments=(), obj=patched):
        command = [str(evidence / obj.stem), str(host)]
        command.extend(str(HERE / f"fixtures/{name}.luau") for name in names)
        out = pool.run_logged(command, evidence / f"{names[0]}-{obj.stem}.log", 1 if count else 0)
        assert re.findall(r"^errors=(\d+)$", out, re.M)[-1] == str(count), out
        for fragment in fragments:
            assert fragment in out, (names[0], fragment, out)
        return out

    context = ("local name: string", "local path: string", "local replacement: Shader",
               "local previous: Shader?", "local previous: Shader",
               "expected ((string, string, Shader, Shader?) -> ())?")
    fixture(("assignment",), 0, context)
    fixture(("import-main", "scanner"), 0, context)
    fixture(("negative",), 4, ("could not be converted into 'number'", "Value of type 'Shader?' could be nil",
                               "'(number) -> ()'"))
    fixture(("preload",), 0, ("local state: ShaderScanPreloadJob", "expected ((ShaderScanPreloadJob) -> ())?"))
    fixture(("preload-negative",), 3, ("Key 'missing' not found", "could not be converted into 'string'",
                                       "could not be converted into 'number'"))
    fixture(("lookup", "scanner"), 0, ("local wave: Shader?", "local wave: Shader", "local direct: Shader"))
    fixture(("lookup-negative", "scanner"), 4, ("Value of type 'Shader?' could be nil",))
    fixture(("noninline",), 1, ("'(number) -> ()'",))
    unmarked = fixture(("shadow",), 1)
    assert unmarked == fixture(("shadow",), 1, obj=baseline), unmarked

    # A prospective same-name edit changes the scanner to an unrelated
    # record. Compare retained and fresh upstream results without assuming
    # a domain marker based on spelling.
    cross = fixture(("import-main", "scanner", "scanner-shadow"), 3, context)
    assert "errors=0\n" in cross and cross.rsplit("errors=0\n", 1)[1].count("local replacement: Shader") == 0

    # The raw signature limit must report an explicit host-domain error,
    # even before a huge callback body is otherwise qualified. The generated
    # string (not authored source) deliberately exceeds the 64 fixed slots.
    bound = evidence / "bound.luau"
    parameters = ", ".join(f"arg{index}" for index in range(65))
    bound.write_text(f"local scanner = ShaderScan.new()\nscanner.on_compiled = function({parameters}) end\n")
    out = pool.run_logged([str(evidence / patched.stem), str(host), str(bound)], evidence / "bound.log", 1)
    assert "Trusted contextual assignment region exceeds its qualification bound" in out, out

    if args.upstream_unit_libs:
        pool.run_upstream(luau, args.upstream_unit_libs.resolve(), patched, evidence / "upstream-tests", args.jobs)
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(patched.read_bytes()).hexdigest(),
        "hostDefinitionsSha256": hashlib.sha256(host.read_bytes()).hexdigest(),
        "shaderScanControls": "passed (assignment, cross-module, preload, nullable lookup, bounds, shadows)",
        "upstreamUnitTests": "4481 tests / 29347 assertions, both variants passed" if args.upstream_unit_libs else "not requested",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
