#!/usr/bin/env python3
"""Qualify authored output-only module admission without claiming generated Lua."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "api"))
from verify_adopted import Session, position
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify_core import Client

MAIN = """local Host = require("host")
local doubled: number = Host.twice(3)
print("authored-output", doubled)
"""
HOST = """local M = {}

---@param value number
---@return number
function M.twice(value)
  return value * 2
end

return M
"""
CHANGED = HOST.replace("---@return number", "---@return string").replace("return value * 2", "return tostring(value)")


def run(tua, project, args, expected=0):
    result = subprocess.run([tua, *args], cwd=project, capture_output=True, text=True, timeout=50)
    if expected is None:
        assert result.returncode != 0, result
    else:
        assert result.returncode == expected, result
    return {"args": list(args), "stdout": result.stdout, "stderr": result.stderr, "exit": result.returncode}


def wait_for(condition, process, log):
    until = time.monotonic() + 25
    while time.monotonic() < until:
        if process.poll() is not None:
            raise AssertionError(log.read_text())
        if condition():
            return
        time.sleep(.1)
    raise AssertionError(log.read_text())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("tua", "puc51", "luajit", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    tua, puc51, luajit, out = (getattr(args, name).resolve() for name in ("tua", "puc51", "luajit", "out"))
    project = out / "project"
    src, built = project / "src", project / "game"
    src.mkdir(parents=True, exist_ok=False)
    built.mkdir()
    main, host = src / "main.tua", built / "host.lua"
    main.write_text(MAIN)
    host.write_text(HOST)
    (project / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "game"\ntarget = "luajit"\n')
    commands = [run(tua, project, command)
                for command in (["fmt"], ["fmt", "--check"], ["check"], ["build"], ["check"], ["build"])]
    assert host.read_text() == HOST
    emitted = built / "main.lua"
    before = emitted.read_bytes()
    traces = []
    for runtime in (puc51, luajit):
        result = subprocess.run([runtime, emitted], cwd=built, text=True, capture_output=True, timeout=15, check=True)
        assert result.stdout == "authored-output\t6\n", result
        traces.append(result.stdout)
    # A disconnected authored Lua utility remains admitted/reserved, but
    # its unresolved private dependency must not poison unrelated typed
    # entries. Direct and transitive actual imports report its own issue.
    oracle, bridge = built / "oracle.lua", built / "bridge.lua"
    oracle_source = 'return require("private_runtime_only_dependency")\n'
    oracle.write_text(oracle_source)
    bridge_source = 'return require("oracle")\n'
    bridge.write_text(bridge_source)
    # Deliberately incomplete raw fixture, not a valid formatting target.
    scratch, scratch_bridge = built / "scratch.lua", built / "scratch_bridge.lua"
    scratch_source = "return { unfinished =\n"
    scratch.write_text(scratch_source)
    scratch_bridge.write_text('return require("scratch")\n')
    foreign, foreign_bridge = built / "foreign.lua", built / "foreign_bridge.lua"
    foreign_source = "return table.freeze({ value = 4 })\n"
    foreign.write_text(foreign_source)
    foreign_bridge.write_text('return require("foreign")\n')
    source = main.read_text()
    for command in (["fmt", "--check", "game/oracle.lua", "game/bridge.lua", "game/scratch_bridge.lua",
                     "game/foreign.lua", "game/foreign_bridge.lua"],
                    ["check"], ["build"]):
        commands.append(run(tua, project, command))
    # Helper runtime replacements can be selected without a literal require,
    # so even an otherwise disconnected reserved output is never deferred.
    for name in ("tuaecs.lua", "TuaECS.lua"):
        replacement = built / name
        assert not replacement.exists()
        replacement.write_text(foreign_source)
        result = run(tua, project, ["check"], None)
        assert f"{name}:1" in result["stderr"] and "table.freeze" in result["stderr"], result
        assert replacement.read_text() == foreign_source and emitted.read_bytes() == before
        commands.append(result)
        replacement.unlink()
    for module in ("oracle", "bridge"):
        main.write_text(f'return require("{module}")\n')
        for command in (["check"], ["build"]):
            result = run(tua, project, command, None)
            assert "oracle.lua:1" in result["stderr"] and "private_runtime_only_dependency" in result["stderr"], result
            commands.append(result)
            assert emitted.read_bytes() == before
    for module in ("scratch", "scratch_bridge"):
        main.write_text(f'return require("{module}")\n')
        for command in (["check"], ["build"]):
            result = run(tua, project, command, None)
            assert "scratch.lua:2:1" in result["stderr"], result
            commands.append(result)
            assert emitted.read_bytes() == before and scratch.read_text() == scratch_source
    for module in ("foreign", "foreign_bridge"):
        main.write_text(f'--!nocheck\nreturn require("{module}")\n')
        for command in (["check"], ["build"], ["build", "--emit-on-error"]):
            result = run(tua, project, command, None)
            assert "foreign.lua:1" in result["stderr"] and "table.freeze" in result["stderr"], result
            commands.append(result)
            assert emitted.read_bytes() == before and foreign.read_text() == foreign_source
    main.write_text(source)
    commands.extend(run(tua, project, command) for command in (["check"], ["build"]))
    assert oracle.read_text() == oracle_source and bridge.read_text() == bridge_source
    assert scratch.read_text() == scratch_source
    # A generated output is not admitted as a source after rebuild. An
    # actual authored output may be edited as a source-backed overlay.
    point = {"path": "src/main.tua", "position": position(source, "Host.twice", 6)}
    api = Session(tua, project, "api", out)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        api.result("tua.api/setOverlay", {"path": "src/main.tua", "source": 'return require("bridge")\n'})
        broken = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any(diag["severity"] == "error" and "private_runtime_only_dependency" in diag["message"] for diag in broken), broken
        api.result("tua.api/clearOverlay", {"path": "src/main.tua"})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        api.result("tua.api/setOverlay", {"path": "src/main.tua", "source": 'return require("scratch_bridge")\n'})
        malformed = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any(diag["severity"] == "error" and diag["path"].endswith("scratch.lua") for diag in malformed), malformed
        api.result("tua.api/setOverlay", {"path": "game/scratch.lua", "source": "return { value = 4 }\n"})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        api.result("tua.api/clearOverlay", {"path": "src/main.tua"})
        api.result("tua.api/clearOverlay", {"path": "game/scratch.lua"})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        api.result("tua.api/setOverlay", {"path": "src/main.tua", "source": 'return require("foreign_bridge")\n'})
        target = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any(diag["severity"] == "error" and diag["path"].endswith("foreign.lua")
                   and "table.freeze" in diag["message"] for diag in target), target
        api.result("tua.api/setOverlay", {"path": "game/foreign.lua", "source": "return { value = 4 }\n"})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        api.result("tua.api/clearOverlay", {"path": "src/main.tua"})
        api.result("tua.api/clearOverlay", {"path": "game/foreign.lua"})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        assert foreign.read_text() == foreign_source
        api.result("tua.api/setOverlay", {"path": "game/host.lua", "source": CHANGED})
        assert any(diag["severity"] == "error" for diag in api.result("tua.api/diagnostics", {})["diagnostics"])
        api.error("tua.api/setOverlay", {"path": "game/main.lua", "source": "return 42"}, -32602)
        api.result("tua.api/clearOverlay", {"path": "game/host.lua"})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        assert host.read_text() == HOST and emitted.read_bytes() == before
        api.close()
    except BaseException:
        api.abort()
        raise

    client = Client(tua, project, os.environ.copy())
    try:
        client.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "authored-output"}], "capabilities": {}})
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument": {"uri": main.as_uri(),
            "languageId": "tua", "version": 1, "text": source}})
        result = client.request("textDocument/hover", {"textDocument": {"uri": main.as_uri()},
            "position": point["position"]})
        assert result and "number" in json.dumps(result), result
        client.close()
    finally:
        if client.process.poll() is None:
            client.process.kill()
            client.process.wait(timeout=10)

    # Normal watcher sees authored output Lua edits, but the subsequent
    # generated main.lua and manifest publications cannot become inputs.
    log = out / "watch.log"
    with log.open("w") as output:
        env = dict(os.environ, TUA_WATCH_FORCE_POLL="1", TUA_WATCH_POLL_INTERVAL_MS="100",
                   TUA_WATCH_DEBOUNCE_MS="50")
        process = subprocess.Popen([tua, "watch"], cwd=project, env=env, stdout=output, stderr=subprocess.STDOUT)
        try:
            wait_for(lambda: "initial build:" in log.read_text(), process, log)
            host.write_text(CHANGED)
            wait_for(lambda: "emitted with errors" in log.read_text(), process, log)
            assert emitted.read_bytes() == before
            host.write_text(HOST)
            main.write_text(MAIN.replace("authored-output", "authored-restored"))
            wait_for(lambda: "authored-restored" in emitted.read_text(), process, log)
        finally:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)
    # An authored runtime module reserves its path against a typed output.
    collision = src / "host.luau"
    collision.write_text("return {}\n")
    rejected = run(tua, project, ["check"], None)
    assert "Conflicting Luau output" in rejected["stderr"], rejected
    assert host.read_text() == HOST
    commands.append(rejected)
    report = {"commands": commands, "traces": traces,
              "tua": hashlib.sha256(tua.read_bytes()).hexdigest(),
              "api": hashlib.sha256((out / "api.jsonl").read_bytes()).hexdigest(),
              "watch": hashlib.sha256(log.read_bytes()).hexdigest()}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS authored output-only runtime modules, scoped diagnostics, CLI/LSP/API/watch and collision ownership")


if __name__ == "__main__":
    main()
