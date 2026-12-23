#!/usr/bin/env python3
"""Qualify every tracked adopted example and benchmark in clean copies."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

REPO = Path(__file__).resolve().parents[2]
LINT_EXAMPLE = Path("examples/tooling/linter")


def tracked(*patterns):
    return [Path(os.fsdecode(raw)) for raw in subprocess.check_output(
        ["git", "ls-files", "-z", "--", *map(str, patterns)], cwd=REPO).split(b"\0") if raw]


def lint_example_failures(root, output):
    reported = Counter()
    errors = []
    for line in output.splitlines():
        diagnostic = re.fullmatch(r"(.+):\d+:\d+ (warning|error) (TL\d+): (.+)", line)
        if diagnostic:
            file, severity, code, message = diagnostic.groups()
            reported[Path(file).resolve(), code] += 1
            if severity == "error":
                errors.append((Path(file).name, code, message))
    expected_error = ("symbols.tua", "TL4002", 'Cannot resolve module "missing_for_linter_example"')
    if errors != [expected_error]:
        yield f"unexpected lint errors: {errors}"

    for source in sorted(root.rglob("*.tua")):
        for code, count in Counter(re.findall(r"^\s*--.*\((TL\d+)\)", source.read_text(), re.M)).items():
            if reported[source.resolve(), code] < count:
                yield f"{source.relative_to(root)}: expected {count} {code} diagnostics"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--lua51", required=True, type=Path)
    parser.add_argument("--luajit", required=True, type=Path,
                        help="Actual LuaJIT interpreter (or stock-LÖVE-linked script runner)")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, lua, jit, output = (item.resolve() for item in (args.tua, args.lua51, args.luajit, args.out))
    output.mkdir(parents=True, exist_ok=False)
    project_paths = [item for item in tracked("examples", "benchmarks") if item.name == "tua.toml"]
    report = {
        "binarySha256": hashlib.sha256(tua.read_bytes()).hexdigest(),
        "revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip(),
        "lua51": subprocess.check_output([str(lua), "-v"], stderr=subprocess.STDOUT, text=True).strip(),
        "luajit": subprocess.check_output([str(jit), "-v"], stderr=subprocess.STDOUT, text=True).strip(),
        "projects": [],
    }
    failures = []
    for manifest in project_paths:
        relative = manifest.parent
        config = tomllib.loads((REPO / manifest).read_text())
        if config.get("language") != "luau":
            failures.append(str(relative) + ": missing explicit language marker")
            continue
        log_path = output / (str(relative).replace(os.sep, "__") + ".log")
        entry = {"project": str(relative), "target": config.get("target", "default"), "commands": [],
                 "emittedLuaFiles": 0}
        report["projects"].append(entry)
        with tempfile.TemporaryDirectory(prefix="tua-canonical-") as directory, log_path.open("w") as log:
            root = Path(directory) / "project"
            digest = hashlib.sha256()
            for item in tracked(relative):
                destination = root / item.relative_to(relative)
                source = REPO / item
                if source.is_symlink() or not source.is_file():
                    raise ValueError(f"Expected regular tracked source: {source}")
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, destination)
                digest.update(str(item).encode() + b"\0" + source.read_bytes())
            entry["trackedSourceSha256"] = digest.hexdigest()

            def run(command, expected_status=0):
                command = [str(part) for part in command]
                log.write("$ " + " ".join(command[:3]) + (" …" if len(command) > 3 else "") + "\n")
                log.flush()
                result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT, timeout=180, text=True)
                log.write(result.stdout)
                entry["commands"].append({"command": command[:3], "exitCode": result.returncode})
                if result.returncode != expected_status:
                    failures.append(str(relative) + ": " + " ".join(command[:3]))
                return result

            if relative == LINT_EXAMPLE:
                entry["kind"] = "lint-fixture"
                run([tua, "fmt", "--check"])
                lint = run([tua, "lint"], expected_status=1)
                failures.extend(f"{relative}: {failure}" for failure in lint_example_failures(root, lint.stdout))
            elif all(run([tua, *command]).returncode == 0
                     for command in (["fmt", "--check"], ["check"], ["build"], ["fmt", "--check"])):
                emitted = sorted((root / config.get("out", "build")).rglob("*.lua"))
                if not emitted:
                    failures.append(str(relative) + ": no emitted Lua")
                else:
                    entry["emittedLuaFiles"] = len(emitted)
                    oracle = Path(directory) / "syntax.lua"
                    oracle.write_text("for _, filename in ipairs(arg) do\n  assert(loadfile(filename))\nend\n")
                    # All stock Lua 5.1 target output must parse in PUC Lua.
                    # Both ordinary and LuaJIT-specific target programs must
                    # also parse in the actual stock LuaJIT host.
                    if config.get("target", "lua51") == "lua51":
                        run([lua, oracle, *emitted])
                    run([jit, oracle, *emitted])
        print(("FAIL" if any(item.startswith(str(relative) + ":") for item in failures) else "PASS")
              + " " + str(relative), flush=True)
    report["failures"] = failures
    report["projectCount"] = len(report["projects"])
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        raise SystemExit(f"{len(failures)} qualification failures; see {output}")
    built = sum(1 for entry in report["projects"] if entry["emittedLuaFiles"])
    print(f"PASS {built} buildable canonical projects, stock target syntax, and the lint example")


if __name__ == "__main__":
    main()
