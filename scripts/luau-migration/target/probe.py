#!/usr/bin/env python3
"""Capture actual stock target availability; never invoked by analysis."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent


def parse(stdout):
    result = {
        "globals": {},
        "members": {},
        "requireModules": {},
        "requireMembers": {},
        "unavailableRequireModules": [],
    }
    for line in stdout.splitlines():
        fields = line.split("\t")
        tag = fields[0]
        if tag in {"VERSION", "JIT", "LOVE"} and len(fields) == 2:
            result[tag.lower()] = fields[1]
        elif tag == "GLOBAL" and len(fields) == 3:
            result["globals"][fields[1]] = fields[2]
        elif tag == "MEMBER" and len(fields) == 4:
            result["members"].setdefault(fields[1], {})[fields[2]] = fields[3]
        elif tag == "REQUIRE" and len(fields) == 3:
            result["requireModules"][fields[1]] = fields[2]
        elif tag == "REQUIRE_MEMBER" and len(fields) == 4:
            result["requireMembers"].setdefault(fields[1], {})[fields[2]] = fields[3]
        elif tag == "UNAVAILABLE" and len(fields) == 2:
            result["unavailableRequireModules"].append(fields[1])
    assert result.get("version") == "Lua 5.1", result
    assert result["globals"]["require"] == "function", result
    assert result["members"]["table"]["insert"] == "function", result
    return result


def run(binary, work, love):
    probe = work / "probe.lua"
    shutil.copyfile(HERE / "probe_runtime.lua", probe)
    if love:
        (work / "main.lua").write_text(
            "function love.load()\n  dofile('probe.lua')\n  love.event.quit(0)\nend\n"
        )
        (work / "conf.lua").write_text(
            "function love.conf(t)\n  t.window.width = 32\n  t.window.height = 32\n"
            "  t.window.title = 'Tua target capability probe'\nend\n"
        )
        args = [str(binary), str(work)]
    else:
        args = [str(binary), str(probe)]
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("LUA_PATH", "LUA_CPATH", "LUA_INIT"))}
    result = subprocess.run(args, cwd=work, env=env, text=True, capture_output=True, timeout=30)
    assert result.returncode == 0, (args, result.returncode, result.stderr)
    return parse(result.stdout), result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lua51", type=Path, required=True)
    parser.add_argument("--luajit", type=Path, required=True)
    parser.add_argument("--love", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    result = {
        "schemaVersion": 1,
        "probeSha256": hashlib.sha256((HERE / "probe_runtime.lua").read_bytes()).hexdigest(),
        "targets": {},
    }
    args.evidence.mkdir(parents=True, exist_ok=True)
    for name, binary, love in (
        ("lua51", args.lua51, False),
        ("luajit", args.luajit, False),
        ("love11-luajit", args.love, True),
    ):
        with tempfile.TemporaryDirectory(prefix="tua-target-probe-") as directory:
            facts, stdout, stderr = run(binary.resolve(), Path(directory), love)
        (args.evidence / f"{name}.stdout").write_text(stdout)
        (args.evidence / f"{name}.stderr").write_text(stderr)
        result["targets"][name] = facts
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(hashlib.sha256(args.output.read_bytes()).hexdigest(), args.output)


if __name__ == "__main__":
    main()
