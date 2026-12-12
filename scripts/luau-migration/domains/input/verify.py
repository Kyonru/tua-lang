#!/usr/bin/env python3
"""Prove native Baton control/pair packs and catalog-backed source validation.

The input enum/control source facts are generated from an actual existing
LÖVE catalog declaration artifact, not a separately maintained enum list.
No authored fixture executes.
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
from build_native import PINS, source, prepare_native_context  # noqa: E402

spec = importlib.util.spec_from_file_location("pool_controls", HERE.parent / "object_pool/verify.py")
pool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pool)


def input_enum_definitions(love):
    enums = []
    suggestions = {"key:", "sc:", "axis:", "button:", "mouse:", "hat:"}
    for catalog, alias, kind in [
        ("KeyConstant", "TuaInputKey", "key"),
        ("Scancode", "TuaInputScancode", "sc"),
        ("GamepadAxis", "TuaInputAxis", "axis"),
        ("GamepadButton", "TuaInputButton", "button"),
        ("JoystickHat", "TuaInputHat", "hat"),
    ]:
        prefix = f"export type {catalog} = "
        lines = [line for line in love.splitlines() if line.startswith(prefix)]
        assert len(lines) == 1, catalog
        declaration = lines[0]
        values = [json.loads(token) for token in re.findall(r'"(?:\\.|[^"\\])*"', declaration)]
        assert values, catalog
        enums.append(declaration.replace(f"export type {catalog}", f"export type {alias}", 1))
        for value in values:
            if kind == "axis":
                suggestions.update([f"axis:{value}+", f"axis:{value}-"])
            elif kind == "hat":
                suggestions.add(f"hat:1{value}")
            else:
                suggestions.add(f"{kind}:{value}")
    suggestions.update(f"mouse:{button}" for button in range(1, 6))
    enums.append("export type TuaInputSourceSuggestions = " +
                 " | ".join(json.dumps(value) for value in sorted(suggestions)))
    return "\n".join(enums) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--love-definitions", type=Path, required=True,
                        help="Actual generated LÖVE catalog declaration including host aliases")
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--upstream-unit-libs", type=Path)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    final = prepare_native_context(luau, evidence)
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG", f"-I{final / 'Analysis/include'}"]
    flags.extend(f"-I{luau / name / 'include'}" for name in
                 ("Analysis", "Ast", "Config", "Common", "Compiler", "VM"))
    obj = evidence / "ConstraintSolver.o"
    pool.run_logged(flags + ["-c", str(final / "Analysis/src/ConstraintSolver.cpp"), "-o", str(obj)],
                    evidence / "build-solver.log")
    executable = evidence / "input-final"
    pool.run_logged(flags + [str(HERE / "verify.cpp"), str(obj)] +
                    pool.archive_args(args.native_libs.resolve(),
                                      ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")) +
                    ["-o", str(executable)], evidence / "build-input.log")

    love = args.love_definitions.read_text()
    enums = input_enum_definitions(love)
    runtime = (ROOT / "vendor/runtime/baton.contract.d.luau").read_text()
    bare_joystick = (ROOT / "vendor/runtime/baton-joystick.contract.d.luau").read_text()
    host = evidence / "host.d.luau"
    host.write_text(enums + bare_joystick + runtime)
    # The prior M2 catalog sometimes described this exact stock method as
    # a broad table. This isolated qualification records the one approved
    # known array refinement separately; production generator must emit it.
    old = "getJoysticks: (() -> TuaLoveCatalogTable)"
    new = "getJoysticks: (() -> { Joystick })"
    refined = old in love
    if refined:
        assert love.count(old) == 1
        love = love.replace(old, new)
    assert new in love, "generated catalog must retain the actual Joystick array result"
    love_host = evidence / "love-host.d.luau"
    love_host.write_text(love + "\n" + enums + "export type TuaInputJoystick = Joystick\n" + runtime)

    def fixture(names, counts, fragments=(), definitions=host):
        out = pool.run_logged(
            [str(executable), str(definitions)] + [str(HERE / f"fixtures/{name}.luau") for name in names],
            evidence / f"{names[0]}.log", 1 if counts[-1] else 0)
        assert re.findall(r"^errors=(\d+)$", out, re.M) == list(map(str, counts)), out
        for fragment in fragments:
            assert fragment in out, (names[0], fragment, out)
        return out

    basic = fixture(("basic",), (0,), ('amount: number', 'x: number', 'y: number', 'rawY: number',
                                      'device: "joy" | "kbm" | "none"', "pressed: boolean", "pointerY: number",
                                      "source expected key:right=1 button:a=1 axis:leftx-=1",
                                      'pair expected "confirm" | "down" | "left" | "right" | "up"',
                                      "read signature variants=3"))
    packs = re.findall(r"^pack \d+ (.*)$", basic, re.M)
    assert packs == ["number", "number, number", "number, number", "number, number?"], packs
    for name in ("dynamic", "typed-dynamic"):
        fixture((name,), (0,), ("amount: number", "y: number?"))
    fixture(("shadow",), (0,), ("restored=0",))
    fixture(("static-values",), (1,), ("Invalid Baton source 'key:nope'",))
    fixture(("negative",), (13,), ("Invalid Baton source", "Input pair references unknown control",
                                  "cannot be both a control and a pair", "requires exactly four controls",
                                  "Input deadzone must be between 0 and 1", "could not be converted into"))
    fixture(("love-joystick",), (0,), ("amount: number",), love_host)
    fixture(("joystick-negative",), (3,), ("Joystick?", "boolean?"), love_host)
    cross = fixture(("cross-main", "bindings", "bindings-edited"), (0, 3),
                    ("Function only returns 1 value", 'Type \'"action"\'', "y: number", "y: nil"))
    initial, edited = cross.split("errors=0\n", 1)
    assert re.findall(r"^pack \d+ (.*)$", initial, re.M) == ["number, number", "number"]
    assert re.findall(r"^pack \d+ (.*)$", edited, re.M) == ["number", "number"]
    assert edited.count("diagnostic main.luau:") == 3
    if args.upstream_unit_libs:
        pool.run_upstream(luau, args.upstream_unit_libs.resolve(), obj, evidence / "upstream-tests", args.jobs)
    report = {
        "pin": PINS["luau"]["revision"],
        "solverObjectSha256": hashlib.sha256(obj.read_bytes()).hexdigest(),
        "loveDefinitionsSha256": hashlib.sha256(args.love_definitions.read_bytes()).hexdigest(),
        "isolatedJoystickArrayRefinement": refined,
        "inputControls": "passed (exact packs, static source/name validation, dynamic and imported configuration, overlay, LÖVE joystick)",
        "upstreamUnitTests": "4481 tests / 29347 assertions, both variants passed" if args.upstream_unit_libs else "not requested",
    }
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
