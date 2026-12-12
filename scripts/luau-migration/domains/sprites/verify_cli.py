#!/usr/bin/env python3
"""Qualify the adopted Sprite constructor using emitted stock Lua and LÖVE."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n'


def run(command, root, expected=0):
    result = subprocess.run(command, cwd=root, capture_output=True, text=True, timeout=90)
    assert result.returncode == expected, result
    return {"args": list(map(str, command)), "stdout": result.stdout, "stderr": result.stderr}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("tua", "puc51", "love", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    tua, puc, love, out = (getattr(args, name).resolve() for name in ("tua", "puc51", "love", "out"))
    out.mkdir(parents=True, exist_ok=False)
    project = out / "positive"
    src = project / "src"
    (src / "assets").mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    for source in (HERE / "cli").glob("*.tua"):
        shutil.copyfile(source, src / source.name)
    shutil.copyfile(ROOT / "examples/features/src/assets/player.png", src / "assets/player.png")
    commands = [run([tua, *command], project) for command in
                (["fmt"], ["fmt", "--check"], ["check"], ["build"])]
    for source in (HERE / "cli").glob("*.tua"):
        assert (src / source.name).read_bytes() == source.read_bytes()
    build = project / "build"
    for name in ("tuaspritesheet", "tuasprite", "anim8"):
        assert (build / (name + ".lua")).is_file()
    emitted = (build / "main.lua").read_text()
    assert 'require("tuaspritesheet")' in emitted
    assert '{"zebra", "alpha"}, {"hat"}' in emitted and '{"blink", "rest"}, {}' in emitted
    for file in sorted(build.glob("*.lua")):
        commands.append(run([puc, "-e", "assert(loadfile(" + json.dumps(str(file)) + "))"], build))
    result = run([love, build], project)
    assert "ADOPTED_SPRITE_OK" in result["stdout"]
    commands.append(result)
    main_source = src / "main.tua"
    original = main_source.read_text()
    wrong_animation = original.replace('animation.player:play("alpha")', 'animation.player:play("not-an-animation")')
    assert wrong_animation != original
    try:
        main_source.write_text(wrong_animation)
        result = run([tua, "check"], project, expected=1)
        diagnostics = result["stderr"] + result["stdout"]
        assert all(value in diagnostics for value in ("TL1100", "not-an-animation", '"alpha"', '"zebra"')), diagnostics
        commands.append(result)
    finally:
        main_source.write_text(original)
    negative = out / "negative"
    (negative / "src").mkdir(parents=True)
    (negative / "tua.toml").write_text(CONFIG)
    source = negative / "src/main.tua"
    source.write_text("--!nocheck\nlocal sprite = spriteSheet()\n")
    result = run([tua, "check"], negative, expected=1)
    assert "spriteSheet expects one configuration table" in result["stderr"] + result["stdout"]
    commands.append(result)
    source.write_text("local spriteSheet = function(value: number): number\n  return value\nend\nprint(spriteSheet(7))\n")
    commands += [run([tua, *command], negative) for command in
                 (["fmt"], ["fmt", "--check"], ["check"], ["build"])]
    for name in ("tuaspritesheet", "tuasprite", "anim8"):
        assert not (negative / "build" / (name + ".lua")).exists()
    report = {"candidate": hashlib.sha256(tua.read_bytes()).hexdigest(), "commands": commands}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS adopted Sprite emitted stock Lua, LÖVE and shadow/nocheck controls")


if __name__ == "__main__":
    main()
