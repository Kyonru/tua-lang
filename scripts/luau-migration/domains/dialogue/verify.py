#!/usr/bin/env python3
"""Exact upstream Dialogue context, registries, readonly and projected data proof."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from build_native import PINS, source  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--context", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--converter", type=Path)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    out = args.evidence.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if args.converter:
        subprocess.run([sys.executable, str(HERE / "generate_contract.py"), "--converter", str(args.converter), "--check"], check=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    lsp = source(args.deps.resolve(), PINS["luau_lsp"], "luau-lsp")
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG",
             f"-I{args.context / 'Analysis/include'}", "-isystem", str(lsp / "extern/json/include")]
    flags += [f"-I{luau / name / 'include'}" for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM")]
    libs = [str(args.native_libs / f"libLuau.{name}.a") for name in ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")]
    executable = out / "verify"
    build = subprocess.run(flags + [str(HERE / "verify.cpp"), *libs, "-o", str(executable)],
                           capture_output=True, text=True, timeout=120)
    (out / "compile.log").write_text(build.stdout + build.stderr)
    assert build.returncode == 0, build.stderr
    host = out / "host.d.luau"
    host.write_text((ROOT / "vendor/runtime/tuasave.contract.d.luau").read_text() + "\n" +
                    (ROOT / "vendor/runtime/tuadialogue.contract.d.luau").read_text())

    def verify(names, errors, fragments=()):
        cmd = [str(executable), str(host)] + [str(HERE / "fixtures" / f"{name}.luau") for name in names]
        report = subprocess.run(cmd, text=True, capture_output=True, timeout=30)
        (out / f"{'-'.join(names)}.log").write_text(report.stdout + report.stderr)
        assert report.returncode == (1 if errors[-1] else 0), report
        assert list(map(int, re.findall(r"^errors=(\d+)$", report.stdout, re.M))) == list(errors), report.stdout
        for fragment in fragments:
            assert fragment in report.stdout, (fragment, report.stdout)
        return report.stdout

    verify(("main",), (0,), ("expected (({ item: string }, DialogueActionRequest)",
                              "read player: { read coins: number, read name: string }",
                              "locals: { visits: number }", 'kind: "portrait"', "local reward: { coins: number"))
    verify(("negative",), (6,), ("Property name of table", "Dialogue document uses a different context definition",
                                  '"consequential" | "presentation"'))
    verify(("readonly-negative",), (8,), ("Dialogue value contains unknown field 'extra'", "Dialogue view is read-only"))
    verify(("programmatic-negative",), (2,), ("legacy event payload expected string", "event 'award'.score expected number"))
    verify(("read-views",), (0,), ("expected ((string, string, DialogueArguments, string) -> DialogueTemplateResult)?",))
    verify(("arguments-positive", "arguments-factory"), (0,))
    verify(("arguments-negative", "arguments-factory"), (8,), (
        "boolean | number | string", "Type 'number' could not be converted into 'string'"))

    projected = verify(("projected", "factory"), (0,))
    document = json.loads(next(line.removeprefix("document ") for line in projected.splitlines() if line.startswith("document ")))
    assert any(field["path"] == "context.nickname" and field["optional"] and field["type"] == "string" for field in document["contextFields"])
    assert document["events"]["notice"]["fields"][0]["type"] == "number"
    assert document["actions"]["purchase"]["fields"][0]["type"] == "string"
    assert all(origin["module"] == "factory.luau" for origin in document["origins"].values())
    verify(("projected-negative", "factory"), (8,), ("Optional dialogue field requires a default",
        "Unknown dialogue context field", "contains unknown payload field", "condition must produce a boolean or nil",
        "expected number", "Unknown declared dialogue event"))
    verify(("projected", "factory", "factory-edited"), (0, 5), (
        "Unknown dialogue context field 'context.player.coins'", "missing required payload field 'tokens'"))
    verify(("character-projected", "character-factory"), (0,))
    verify(("character-projected", "character-factory-negative"), (3,), (
        "needs a declared expression", "needs a required typed speech profile"))
    (out / "report.json").write_text(json.dumps({
        "upstream": PINS["luau"]["revision"],
        "definitionSha256": hashlib.sha256(host.read_bytes()).hexdigest(),
        "archiveSha256": hashlib.sha256(Path(libs[0]).read_bytes()).hexdigest(),
        "result": "PASS: actual contextual callbacks, Save schemas, typed event unions, readonly index writes, generated data validations, cross-module overlay",
        "documentFacts": document,
    }, indent=2) + "\n")
    print("Native Dialogue context, registries, readonly and projected data PASS")


if __name__ == "__main__":
    main()
