#!/usr/bin/env python3
"""Actual adopted CLI build/runtime and API overlay Signal contract controls."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "api"))
from verify_adopted import Session, position


def run(argv, project, evidence, label, expected=0):
    result = subprocess.run(argv, cwd=project, capture_output=True, text=True, timeout=90)
    (evidence / f"{label}.stdout").write_text(result.stdout)
    (evidence / f"{label}.stderr").write_text(result.stderr)
    assert result.returncode == expected, (argv, result)
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--lua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    tua, lua, evidence = (value.resolve() for value in (args.tua, args.lua, args.out))
    evidence.mkdir(parents=True, exist_ok=False)
    project = evidence / "project"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\n')
    (src / "events.luau").write_text("return signal()\n")
    (src / "listener.tua").write_text("""local events = require("./events")
events:on("hit", function(...)
    local player, amount, name = ...
    local total = player.hp + amount
    print(name, total)
end)
return true
""")
    (src / "emitter.luau").write_text("""local events = require("./events")
local listener = require("./listener")
local function payload()
    return { hp = 7 }, 5, "Ada"
end
local function send()
    events:emit("hit", payload())
end
return send
""")
    (src / "main.tua").write_text('local send = require("./emitter")\nsend()\n')
    run([tua, "fmt"], project, evidence, "fmt")
    run([tua, "fmt", "--check"], project, evidence, "fmt-check")
    run([tua, "check"], project, evidence, "check")
    run([tua, "build", "--no-cache"], project, evidence, "build")
    # Neither analysis-only pack aliases nor synthetic dependency modules
    # may survive the emitted runtime. Run emitted source, not fixtures.
    for generated in (project / "build").rglob("*.lua"):
        assert "__TuaM1Domain" not in generated.read_text(), generated
    output = run([lua, "main.lua"], project / "build", evidence, "runtime")
    assert output.strip() == "Ada\t12", output

    listener = (src / "listener.tua").read_text()
    emitter = (src / "emitter.luau").read_text()
    api = Session(tua, project, "api", evidence)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        query = {"path": "src/listener.tua", "position": position(listener, "player.hp", 1)}
        def hover(expected):
            result = api.result("tua.api/hover", query)
            assert result["type"] == expected, result
        hover("{ hp: number }")
        fields = api.result("tua.api/completion", {
            "path": "src/listener.tua", "position": position(listener, "player.hp", len("player.")),
        })
        assert any(item["label"] == "hp" and item["type"] == "number" for item in fields["items"]), fields
        api.result("tua.api/setOverlay", {"path": "src/emitter.luau",
            "source": emitter.replace("hp = 7", 'hp = "bad"')})
        hover("{ hp: string }")
        errors = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any(item["path"].endswith("listener.tua") and "Operator '+'" in item["message"] for item in errors), errors
        api.result("tua.api/clearOverlay", {"path": "src/emitter.luau"})
        hover("{ hp: number }")
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        api.close()
    except BaseException:
        api.abort()
        raise
    # Read-only API overlay never modified authored disk bytes.
    assert (src / "emitter.luau").read_text() == emitter
    assert (src / "listener.tua").read_text() == listener
    report = {"tuaSha256": hashlib.sha256(tua.read_bytes()).hexdigest(),
        "luaSha256": hashlib.sha256(lua.read_bytes()).hexdigest(),
        "checks": ["fmt", "fmt-check", "check", "build", "runtime", "api-overlay"]}
    (evidence / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS adopted CLI Signal build, Lua runtime and read-only API cross-module overlay")


if __name__ == "__main__":
    main()
