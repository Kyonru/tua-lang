#!/usr/bin/env python3
"""Build fresh framework examples, verify archives and optionally run native games."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import uuid
import zipfile


ROOT = Path(__file__).resolve().parents[1]
PROJECTS = {
    "starter": ({"baton.lua", "tuafixedstep.lua"}, "TUA_STARTER_SMOKE", "STARTER_NATIVE_OK"),
    "framework-lua": ({"tuaassets.lua", "tuafixedstep.lua", "tuascope.lua", "tuascreens.lua", "tuatimer.lua"},
                      "TUA_FRAMEWORK_LUA_SMOKE", "FRAMEWORK_LUA_NATIVE_OK"),
    "beacon-run": ({"baton.lua", "tuaassets.lua", "tuafixedstep.lua", "tuascope.lua", "tuascreens.lua", "tuatimer.lua",
                    "tuadialogue.lua", "tualayout.lua", "tuaaudio.lua", "tuasave.lua", "tualog.lua"},
                   "TUA_BEACON_SMOKE", "BEACON_NATIVE_OK"),
}


def run(command, project, log, env=None):
    with log.open("a") as output:
        output.write("$ " + " ".join(map(str, command)) + "\n")
        output.flush()
        result = subprocess.run(command, cwd=project, env=env, stdout=output,
                                stderr=subprocess.STDOUT, timeout=120)
    if result.returncode:
        raise RuntimeError(f"Command failed ({result.returncode}); see {log}")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def smoke(love, archive, flag, marker, log):
    identity = "tua-beacon-test-" + uuid.uuid4().hex
    env = dict(os.environ, **{flag: "1", "TUA_BEACON_TEST_IDENTITY": identity})
    try:
        run([love, archive], archive.parent, log, env)
        assert marker in log.read_text(), f"Missing native completion marker; see {log}"
    finally:
        for line in log.read_text().splitlines():
            if line.startswith("TUA_BEACON_SAVE\t"):
                save = Path(line.split("\t", 1)[1])
                if save.is_absolute() and save.name == identity and save.is_dir() and not save.is_symlink():
                    shutil.rmtree(save)


def qualify(tua, love, output):
    output.mkdir(parents=True, exist_ok=False)
    report = {
        "compiler": json.loads(subprocess.check_output([tua, "--version", "--json"], text=True)),
        "compilerSha256": digest(tua),
        "loveVersion": subprocess.check_output([love, "--version"], text=True).strip() if love else None,
        "projects": {},
    }
    with tempfile.TemporaryDirectory(prefix="tua-framework-") as directory:
        for name, (helpers, flag, marker) in PROJECTS.items():
            category = "games" if name == "beacon-run" else "framework"
            original = ROOT / "examples" / category / name
            project = Path(directory) / name
            shutil.copytree(original / "src", project / "src")
            shutil.copyfile(original / "tua.toml", project / "tua.toml")
            if (original / "tests").is_dir():
                shutil.copytree(original / "tests", project / "tests")
            log = output / f"{name}.log"
            run([tua, "fmt", "--check"], project, log)
            lua_files = sorted(file.relative_to(project) for file in project.rglob("*.lua"))
            if lua_files:
                run([tua, "fmt", "--check", *lua_files], project, log)
            run([tua, "check", "--deny-warnings"], project, log)
            run([tua, "build"], project, log)
            package = [tua, "package", "--target", "love"]
            run(package, project, log)
            archive = project / "dist" / f"{name}.love"
            first = digest(archive)
            run(package, project, log)
            assert first == digest(archive), f"Package is not reproducible: {name}"
            with zipfile.ZipFile(archive) as zip_file:
                names = set(zip_file.namelist())
                assert zip_file.testzip() is None and "main.lua" in names
                assert helpers <= names, f"Missing runtime files: {helpers - names}"
                assert not any(item.endswith((".tua", ".luau", ".map", ".map.json")) for item in names)
                if name != "beacon-run":
                    bundled = {item for item in names if item.startswith("tua") and item.endswith(".lua")}
                    assert bundled | (names & {"baton.lua"}) == helpers
            shutil.copyfile(archive, output / archive.name)
            if love:
                smoke(love, archive, flag, marker, log)
            report["projects"][name] = {
                "sha256": first, "bytes": archive.stat().st_size,
                "files": len(names), "native": "passed" if love else "not requested",
            }
            print(f"{name}: {archive.stat().st_size:,} bytes; native {report['projects'][name]['native']}")
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--love", type=Path, help="Optional native LÖVE executable")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    qualify(args.tua.resolve(), args.love.resolve() if args.love else None, args.output.resolve())


if __name__ == "__main__":
    main()
