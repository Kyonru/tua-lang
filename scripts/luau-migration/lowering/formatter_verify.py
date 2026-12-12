#!/usr/bin/env python3
"""Differential VM check of the core adopted formatter's exported fixtures.

The core test writes its actual formatter API results to an explicit
evidence directory. This script consumes those bytes, never project source
or arbitrary code, and checks portable typed behavior and LuaJIT-only Lua
separately. The typed outputs use the independently qualified AST lowerer.
"""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from native_operations_verify import compose


def run(args, data=None):
    result = subprocess.run(
        [str(arg) for arg in args], input=data, capture_output=True, timeout=90,
    )
    if result.returncode or result.stderr:
        raise AssertionError(
            f"{args}: {result.returncode}\n{result.stderr.decode(errors='replace')}"
        )
    return result.stdout


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence", required=True, type=Path)
    parser.add_argument("--operations", required=True, type=Path)
    parser.add_argument("--luau", required=True, type=Path)
    parser.add_argument("--lua51", required=True, type=Path)
    parser.add_argument("--luac51", required=True, type=Path)
    parser.add_argument("--luajit", required=True, type=Path)
    args = parser.parse_args()
    root = args.evidence.resolve()
    tools = {
        name: getattr(args, name).resolve()
        for name in ("operations", "luau", "lua51", "luac51", "luajit")
    }
    report = {
        "artifacts": {name: sha(path.read_bytes()) for name, path in tools.items()},
        "typed": {}, "plain": {},
    }
    typed_traces = []
    lua_traces = []
    for stage in ("original", "formatted"):
        typed = root / f"typed.{stage}.luau"
        plain = root / f"plain.{stage}.lua"
        lowered = root / f"typed.{stage}.lua"
        source = typed.read_bytes()
        plan = json.loads(run([tools["operations"]], source))
        assert plan["status"] == "checked", plan
        # This inert fixture uses no unqualified generalized for iteration.
        assert all(req["kind"] == "standard-runtime-helper" for req in plan["requirements"])
        generated, _ = compose(source, plan)
        lowered.write_bytes(generated)
        run([tools["luac51"], "-p", lowered])
        traces = {
            vm: run([tools[vm], typed if vm == "luau" else lowered])
            for vm in ("luau", "lua51", "luajit")
        }
        typed_traces.extend(traces.values())
        for vm, trace in traces.items():
            (root / f"typed.{stage}.{vm}.trace").write_bytes(trace)
        report["typed"][stage] = {
            "sourceSha256": sha(source), "luaSha256": sha(generated),
            "traces": {vm: sha(trace) for vm, trace in traces.items()},
        }
        trace = run([tools["luajit"], plain])
        lua_traces.append(trace)
        (root / f"plain.{stage}.luajit.trace").write_bytes(trace)
        report["plain"][stage] = {
            "sourceSha256": sha(plain.read_bytes()), "traceSha256": sha(trace),
        }
    assert len(set(typed_traces)) == 1
    assert typed_traces[0] == "café 3 {literal}\n".encode()
    assert lua_traces[0] == lua_traces[1] == b"15.5\n"
    report["typedTrace"] = typed_traces[0].decode()
    report["plainTrace"] = lua_traces[0].decode()
    path = root / "runtime-report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS typed original/formatted in all three VMs; plain LuaJIT hex fraction unchanged")
    print(f"Runtime report SHA-256: {sha(path.read_bytes())}")


if __name__ == "__main__":
    main()
