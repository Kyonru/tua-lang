#!/usr/bin/env python3
"""Reproduce the upstream nullable-return parity gap and exact alternatives."""

import argparse
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
FIXTURES = HERE / "fixtures" / "ecs"


def probe(command, cwd, path, expect, marker):
    result = subprocess.run(
        command, cwd=cwd, capture_output=True, text=True, timeout=30
    )
    text = result.stdout + result.stderr
    path.write_text(text)
    assert result.returncode == expect, (result.returncode, expect, path)
    assert marker in text, (marker, path)
    print(f"{path.name}: exit {result.returncode}; {marker}")


def run(args):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    source = (FIXTURES / "return-guard.luau").read_text()
    cases = {
        "strict": source,
        "nonstrict": source.replace("--!strict", "--!nonstrict"),
        "explicit": source.replace(
            "local function wrapper(value: number)",
            "local function wrapper(value: number): number?",
        ),
        "contextual": source.replace(
            "local function wrapper(value: number)",
            "local wrapper: (number) -> number? = function(value)",
        ),
        # The logical negation is intentional. Using >= as the negation of
        # < would change behavior for NaN, which is possible on LuaJIT.
        "inverted": source.replace(
            "  if resolved and resolved < 0 then\n    return nil\n  end\n  return resolved",
            "  if not (resolved and resolved < 0) then\n    return resolved\n  end\n  return nil",
        ),
    }
    for case, text in cases.items():
        (out / f"{case}.luau").write_text(text)

    for solver in ["old", "new"]:
        for case in cases:
            expect = 1 if case == "strict" else 0
            marker = (
                "local result:nil="
                if case == "strict" or (case == "nonstrict" and solver == "new")
                else "local result:any="
                if case == "nonstrict"
                else "local result:number?="
            )
            probe(
                [
                    str(args.original.resolve()), "analyze", "--platform", "standard",
                    f"--flag:LuauSolverV2={'true' if solver == 'new' else 'false'}",
                    "--annotate", f"{case}.luau",
                ],
                out, out / f"original-{solver}-{case}.log", expect, marker,
            )
            probe(
                [
                    str(args.alternative.resolve()), f"--solver={solver}",
                    "--annotate", f"{case}.luau",
                ],
                out, out / f"alternative-{solver}-{case}.log", expect, marker,
            )

    legacy = out / "legacy"
    (legacy / "src").mkdir(parents=True)
    (legacy / "tua.toml").write_text(
        'source = "src"\nout = "build"\ntarget = "love11-luajit"\nmain = "main.tua"\n'
    )
    wrapper = (FIXTURES / "legacy-wrapper.tua").read_text()
    (legacy / "src" / "main.tua").write_text(wrapper)
    probe(
        [str(args.legacy.resolve()), "check", "--deny-warnings"], legacy,
        out / "legacy-ecs-check.log", 0, "checked 1 file(s)",
    )
    (legacy / "src" / "main.tua").write_text(
        wrapper.replace("local label: string", "local label: number")
    )
    probe(
        [str(args.legacy.resolve()), "check"], legacy,
        out / "legacy-ecs-negative.log", 1, "expected number, found string",
    )
    print("Upstream nullable return inference gap reproduced; annotation-free original ECS pattern remains blocked")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--original", type=Path, required=True)
    parser.add_argument("--alternative", type=Path, required=True)
    parser.add_argument("--legacy", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    run(parser.parse_args())
