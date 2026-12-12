#!/usr/bin/env python3
"""Qualify real authored dialogue projection, canonical runtime data, and rejection."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


CONFIG = '''language = "luau"
source = "src"
out = "build"
target = "lua51"
emit_maps = true
'''

SOURCE = '''@dialogue 1
@characters Cast "cast"

[start]
// @id proof.hello
Cast.Guide: Welcome 🧪. (end)
'''


def run(cwd, command, success=True):
    result = subprocess.run(
        [str(arg) for arg in command], cwd=cwd, capture_output=True, text=True
    )
    output = result.stdout + result.stderr
    assert (result.returncode == 0) == success, (command, output)
    return output


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("tua", "puc51", "luajit", "luac", "evidence"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    for name in ("tua", "puc51", "luajit", "luac", "evidence"):
        setattr(args, name, getattr(args, name).resolve())
    args.evidence.mkdir(parents=True, exist_ok=False)
    project = args.evidence / "project"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    scene = src / "scene.tdialogue"
    scene.write_bytes(SOURCE.replace("\n", "\r\n").encode())
    cast = src / "cast.luau"
    cast.write_text('return { Guide = { name = "Guide" } }\n')
    main_file = src / "main.tua"
    main_file.write_text(
        'local scene = require("./scene")\n'
        'local node = scene.nodes.start\n'
        'assert(node.kind == "line" and node.speaker == "Guide")\n'
        'print(node.text)\n'
    )
    report = {}
    report["format"] = run(project, [args.tua, "fmt"])
    report["formatCheck"] = run(project, [args.tua, "fmt", "--check"])
    report["check"] = run(project, [args.tua, "check", "--deny-warnings"])
    report["build"] = run(project, [args.tua, "build"])
    build = project / "build"
    scene_code = (build / "scene.lua").read_text()
    assert 'require("cast")' in scene_code and "__tuaCharacterView" not in scene_code
    assert "__TuaDialogueDocument" not in scene_code
    assert not (build / "tuadialogue.lua").exists()
    assert 'require("scene")' in (build / "main.lua").read_text()
    for output in build.rglob("*.lua"):
        run(build, [args.luac, "-p", output])
    for key, lua in (("puc51", args.puc51), ("luajit", args.luajit)):
        report[key] = run(build, [lua, "main.lua"])
        assert "Welcome 🧪." in report[key]
    baseline = digest(build / "scene.lua")
    # Shape errors in the real imported character project to the original
    # speaker token rather than a synthetic generated source line.
    cast.write_text("return { Guide = { name = 4 } }\n")
    report["invalidCharacter"] = run(project, [args.tua, "check"], False)
    assert "scene.tdialogue:6:1" in report["invalidCharacter"], report["invalidCharacter"]
    report["failedBuild"] = run(project, [args.tua, "build"], False)
    assert digest(build / "scene.lua") == baseline
    cast.write_text('return { Guide = { name = "Guide" } }\n')
    duplicate = src / "duplicate.tdialogue"
    duplicate.write_text(SOURCE)
    report["duplicate"] = run(project, [args.tua, "check"], False)
    assert "proof.hello" in report["duplicate"] and "duplicated" in report["duplicate"]
    duplicate.unlink()
    # Disconnected malformed asset-only projects reject without synthesizing
    # an interface, even when no typed entry is present.
    invalid = args.evidence / "invalid"
    (invalid / "src").mkdir(parents=True)
    (invalid / "tua.toml").write_text(CONFIG)
    (invalid / "src/scene.tdialogue").write_text(
        "@dialogue 1\n[start]\n// @id wrong\n: Missing target.\n"
        "// @id reply\n-> Go [target:absent]\n"
    )
    report["invalidAsset"] = run(invalid, [args.tua, "check"], False)
    assert "scene.tdialogue" in report["invalidAsset"] and "absent" in report["invalidAsset"]
    report["invalidAssetBuild"] = run(invalid, [args.tua, "build"], False)
    assert not (invalid / "build/scene.lua").exists()
    report["emissionSha256"] = baseline
    report["status"] = "pass"
    (args.evidence / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
