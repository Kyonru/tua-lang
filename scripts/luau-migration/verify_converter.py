#!/usr/bin/env python3
"""Qualify the standalone mechanical planner and both stock runtime outputs."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SOURCE = """-- Preserve the authored comment outside the converted alias.
enum Mode
  "idle"
  "run"
end

type State = {
  values: number[],
  label?: string,
}

local state: State = { values = { 1, 2, 3 } }
local mode: Mode = "run"

local function total(values: number[], factor?: number): number
  local scale = factor or 1
  local result = 0
  for _, value in ipairs(values) do
    result += value * scale
  end
  return result
end

local numbers: number[] = { 7, 8 }
assert(total(state.values, 2) == 12)
assert(total(numbers) == 15)
assert(state.label == nil and mode == "run")
print(mode, total(state.values, 2), total(numbers))
"""
CONFIG = 'source = "src"\nout = "build"\ntarget = "luajit"\n'
MANUAL = """type Commented = { -- do not discard
  values: number[],
}
final class Health {
  value: number = 100
}
"""
MALFORMED = "local function (\n"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command, cwd, expected=0):
    result = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=120)
    if expected is None:
        assert result.returncode != 0, result
    else:
        assert result.returncode == expected, result
    return {"args": [str(arg) for arg in command], "cwd": str(cwd),
            "exit": result.returncode, "stdout": result.stdout, "stderr": result.stderr}


def plan(work, root, paths, out):
    return [sys.executable, HERE / "convert.py", "plan", "--work", work, "--root", root,
            "--paths", paths, "--report", out / "plan.json", "--patch", out / "review.patch"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("work", "baseline", "candidate", "puc51", "luajit", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    paths = {name: value.resolve() for name, value in vars(args).items()}
    out = paths["out"]
    out.mkdir(parents=True, exist_ok=False)
    old, new, controls = (out / name for name in ("legacy", "adopted", "controls"))
    for project in (old, new, controls):
        (project / "src").mkdir(parents=True)
    (old / "src/main.tua").write_text(SOURCE)
    (new / "src/main.tua").write_text(SOURCE)
    (old / "tua.toml").write_text(CONFIG)
    (new / "tua.toml").write_text('language = "luau"\n' + CONFIG)
    manifest = out / "paths.txt"
    manifest.write_text("src/main.tua\n")
    commands = []
    before = digest(new / "src/main.tua")
    commands.append(run(plan(paths["work"], new, manifest, out), out))
    assert digest(new / "src/main.tua") == before
    report = json.loads((out / "plan.json").read_text())
    assert report["changedFiles"] == 1 and report["manualFiles"] == report["unparsedFiles"] == 0, report
    assert len(report["files"][0]["edits"]) == 5, report
    # Apply the reviewed patch only in the disposable candidate.
    commands.append(run(["patch", "-p1", "--dry-run", "-i", out / "review.patch"], new))
    commands.append(run(["patch", "-p1", "-i", out / "review.patch"], new))
    assert "Preserve the authored comment" in (new / "src/main.tua").read_text()

    # The original parser and both native runtimes qualify the actual
    # mechanical changes, not just a textual conversion snapshot.
    traces = {}
    for project, executable in ((old, paths["baseline"]), (new, paths["candidate"])):
        for command in (["fmt"], ["fmt", "--check"], ["check"], ["build"]):
            commands.append(run([executable, *command], project))
        for runtime in ("puc51", "luajit"):
            result = run([paths[runtime], project / "build/main.lua"], project / "build")
            commands.append(result)
            traces[f"{project.name}:{runtime}"] = result["stdout"]
    assert set(traces.values()) == {"run\t12\t15\n"}, traces

    # Keep the adopted output and restore the original tracked project bytes.
    # The pinned legacy tool must rebuild and run the restored project.
    rollback = out / "rollback"
    shutil.copytree(new, rollback)
    restored = {}
    for relative in ("tua.toml", "src/main.tua"):
        (rollback / relative).write_bytes((old / relative).read_bytes())
        restored[relative] = digest(rollback / relative)
        assert restored[relative] == digest(old / relative)
    for command in (["fmt", "--check"], ["check"], ["build"]):
        commands.append(run([paths["baseline"], *command], rollback))
    for runtime in ("puc51", "luajit"):
        result = run([paths[runtime], rollback / "build/main.lua"], rollback / "build")
        commands.append(result)
        assert result["stdout"] == traces[f"legacy:{runtime}"], result
        traces[f"rollback:{runtime}"] = result["stdout"]

    # A comment inside a proposed replacement must not be deleted. A
    # class is explicitly manual, and parse failures produce no edits.
    (controls / "src/manual.tua").write_text(MANUAL)
    (controls / "src/bad.tua").write_text(MALFORMED)
    control_manifest = controls / "paths.txt"
    control_manifest.write_text("src/manual.tua\nsrc/bad.tua\n")
    hashes = {path: digest(path) for path in (controls / "src").iterdir()}
    commands.append(run(plan(paths["work"], controls, control_manifest, controls), controls))
    assert all(digest(path) == sha for path, sha in hashes.items())
    control = json.loads((controls / "plan.json").read_text())
    assert control["unparsedFiles"] == 1 and control["manualFiles"] == 1, control
    rows = {row["path"]: row for row in control["files"]}
    assert rows["src/bad.tua"]["edits"] == []
    assert rows["src/manual.tua"]["edits"] == [], rows["src/manual.tua"]
    assert {item["kind"] for item in rows["src/manual.tua"]["manual"]} >= {"class", "type_alias"}
    # Non-confined or symlink-selected sources fail before the parser runs.
    rejected = controls / "rejected"
    rejected.mkdir()
    control_manifest.write_text("../legacy/src/main.tua\n")
    commands.append(run(plan(paths["work"], controls, control_manifest, rejected), controls, None))
    (controls / "src/link.tua").symlink_to(old / "src/main.tua")
    control_manifest.write_text("src/link.tua\n")
    commands.append(run(plan(paths["work"], controls, control_manifest, rejected), controls, None))
    assert not list(rejected.iterdir())

    evidence = {"traces": traces, "commands": commands, "rollbackRestored": restored,
                "binaries": {name: digest(paths[name]) for name in ("baseline", "candidate", "puc51", "luajit")},
                "plannerManifest": digest(paths["work"] / "manifest.json"),
                "plan": digest(out / "plan.json"), "control": digest(controls / "plan.json")}
    (out / "report.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print("PASS standalone conversion, rollback, original-source safety, and both stock Lua runtimes")


if __name__ == "__main__":
    main()
