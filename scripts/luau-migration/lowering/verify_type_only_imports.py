#!/usr/bin/env python3
"""Prove standard Luau erased type imports with index/typeof and no fake runtime."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

SOURCES = {
    "types.d.luau": """export type Node = { id: number, peer: Peer? }
export type Peer = { name: string, node: Node? }
type TypeExports = { Node: Node, Peer: Peer }

local function declaration(): TypeExports
  error("analysis-only declaration")
end

return declaration()
""",
    "forward.d.tua": """type Types = typeof(require("./types"))
export type Node = index<Types, "Node">
export type Peer = index<Types, "Peer">
type TypeExports = { Node: Node, Peer: Peer }

local function declaration(): TypeExports
  error("analysis-only declaration")
end

return declaration()
""",
    "runtime.luau": """print("runtime side effect")
local sample = { name = "", hp = 0 }
return { User = sample }
""",
    "main.tua": """type Types = typeof(require("./forward"))
type Node = index<Types, "Node">
type Peer = index<Types, "Peer">
type User = index<typeof(require("./runtime")), "User">

local node: Node = { id = 7 }
local peer: Peer = { name = "friend", node = node }
node.peer = peer
local user: User = { name = "Ada", hp = 100 }
local linked = assert(node.peer)
print("erased", linked.name, user.hp)
""",
    "runtime-control.tua": """local Runtime = require("./runtime")
type User = typeof(Runtime.User)
local user: User = { name = "Ada", hp = 100 }
print("ordinary", user.hp)
""",
}


def run(command, cwd, expect=0):
    result = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=50)
    if expect is None:
        assert result.returncode != 0, result
    else:
        assert result.returncode == expect, result
    return {"args": [str(arg) for arg in command], "stdout": result.stdout, "stderr": result.stderr,
            "exit": result.returncode}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("tua", "puc51", "luajit", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    tua, puc51, luajit, out = (getattr(args, name).resolve() for name in ("tua", "puc51", "luajit", "out"))
    source = out / "src"
    source.mkdir(parents=True, exist_ok=False)
    (out / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\n')
    for path, contents in SOURCES.items():
        (source / path).write_text(contents)
    commands = [run([tua, *command], out)
                for command in (["fmt"], ["fmt", "--check"], ["check"], ["build"])]
    built = out / "build"
    assert not (built / "types.lua").exists() and not (built / "forward.lua").exists()
    assert "require" not in (built / "main.lua").read_text()
    assert 'require("runtime")' in (built / "runtime-control.lua").read_text()
    for runtime in (puc51, luajit):
        result = run([runtime, built / "main.lua"], built)
        commands.append(result)
        assert result["stdout"] == "erased\tfriend\t100\n", result
        result = run([runtime, built / "runtime-control.lua"], built)
        commands.append(result)
        assert result["stdout"] == "runtime side effect\nordinary\t100\n", result
    # A normal require of a declaration is never quietly erased.
    (source / "bad.luau").write_text('--!nocheck\nlocal Types = require("./types")\nreturn Types\n')
    rejected = run([tua, "check"], out, None)
    commands.append(rejected)
    assert "declaration" in rejected["stderr"].lower(), rejected
    assert not (built / "types.lua").exists()
    report = {"commands": commands, "tua": hashlib.sha256(tua.read_bytes()).hexdigest()}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS erased standard Luau type-only import, recursive declarations, reexports and side-effect control")


if __name__ == "__main__":
    main()
