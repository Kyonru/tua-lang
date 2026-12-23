#!/usr/bin/env python3
"""Fresh, source-only qualification of the first adopted example slice."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[3]
PROJECTS = {"love-minimal": "love", "project-model": "tooling",
            "love-full": "love", "love-tua": "games"}
PLAIN = {"love-full": ["game/" + name + ".lua"
                       for name in ("background", "inspect", "particles", "sound", "utils")]}
NEW_FILES = {"love-full": ["src/screen.tua"], "love-tua": ["types.d.luau"]}


def run(command, cwd, env=None):
    result = subprocess.run(command, cwd=cwd, env=env, capture_output=True, text=True, timeout=90)
    assert result.returncode == 0, result
    return {"args": [str(arg) for arg in command], "stdout": result.stdout, "stderr": result.stderr}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("tua", "love", "puc51", "luajit", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    tua, love, puc51, luajit, out = (getattr(args, name).resolve() for name in ("tua", "love", "puc51", "luajit", "out"))
    out.mkdir(parents=True, exist_ok=False)
    projects = {}
    for name in PROJECTS:
        prefix = Path("examples") / PROJECTS[name] / name
        original = ROOT / prefix
        project = out / name
        project.mkdir()
        files = subprocess.check_output(["git", "-C", ROOT, "ls-files", "-z", str(prefix)]).decode().split("\0")
        paths = {Path(file).relative_to(prefix) for file in files if file}
        paths.update(Path(file) for file in NEW_FILES.get(name, []))
        source_hashes = {}
        for relative in sorted(paths):
            source = original / relative
            if not source.is_file():
                continue  # the old declaration suffix has been replaced
            assert not source.is_symlink(), source
            target = project / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
            source_hashes[relative.as_posix()] = sha(source)
        commands = []
        for command in (["fmt"], ["fmt", "--check"]):
            commands.append(run([tua, *command], project))
        if plain := PLAIN.get(name):
            for command in (["fmt", *plain], ["fmt", "--check", *plain]):
                commands.append(run([tua, *command], project))
        # Qualification uses exactly the tracked authored bytes, not a
        # secretly reformatted or modified staged program.
        assert all(sha(project / relative) == digest for relative, digest in source_hashes.items()), name
        commands.append(run([tua, "check"], project))
        commands.append(run([tua, "build"], project))
        build = project / ("game" if name == "love-full" else "dist" if name == "project-model" else "build")
        if name == "project-model":
            harness = out / "project-model-runtime.lua"
            harness.write_text('local M = require("main")\nassert(M.player.name == "Ada" and M.player.hp == 100)\nassert(M.label == "player:Ada")\nprint(M.label, M.player.hp)\n')
            for runtime in (puc51, luajit):
                result = run([runtime, harness], build)
                assert result["stdout"] == "player:Ada\t100\n"
                commands.append(result)
        else:
            env = dict(os.environ)
            if name == "love-full":
                env["TUA_LOVE_FULL_SMOKE"] = "1"
            elif name == "love-tua":
                env["TUA_LOVE_TUA_SMOKE"] = "1"
                assert not (build / "types.lua").exists()
                assert all("require(\"types\")" not in path.read_text()
                           for path in (build / "ecs.lua", build / "global.lua"))
            commands.append(run([love, build], project, env))
        # Typed outputs must parse as ordinary Lua5.1. Raw Lua library
        # bytes are separately preserved and run on the stock host.
        for relative in source_hashes:
            path = Path(relative)
            if path.suffix not in {".tua", ".luau"} or path.name.endswith((".d.tua", ".d.luau")):
                continue
            relative_output = path.relative_to("src") if path.parts[0] == "src" else path
            emitted = build / relative_output.with_suffix(".lua")
            assert emitted.is_file(), emitted
            # Compile only; do not invoke the chunk.
            command = [puc51, "-e", f"assert(loadfile({json.dumps(str(emitted), ensure_ascii=False)}))"]
            result = subprocess.run(command, cwd=build, capture_output=True, text=True, timeout=10)
            assert result.returncode == 0, result
        projects[name] = {"commands": commands, "inputs": source_hashes,
                          "outputs": {p.relative_to(build).as_posix(): sha(p)
                                      for p in build.rglob("*") if p.is_file()}}
        print(f"PASS {name}", flush=True)
    report = {"tua": sha(tua), "love": sha(love), "projects": projects}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
