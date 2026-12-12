#!/usr/bin/env python3
"""Real adopted LSP type-only import edit, CLI build and stock VM side-effect control."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from verify_core import Client

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "api"))
from verify_adopted import Session as ApiSession

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\n'
MAIN = '''--!strict
--- This doc belongs to the local definition.
local node: Node = {id = 7}
local user: User = {name = "Ada"}
local nodes: {Node} = {node}
local function first<T>(values: {T}): T
    return values[1]
end
local firstNode = first(nodes)
assert(firstNode.id == 7)
for _, current in ipairs(nodes) do
    assert(current.id == 7)
end
print(firstNode.id, user.name)
'''.replace("\n", "\r\n")
DECLARATION = '''--!strict
export type Node = {id: number, peer: Node?}
type TypeExports = {Node: Node}
local function declaration(): TypeExports
    error("analysis-only")
end
return declaration()
'''
RUNTIME = '''--!strict
export type User = {name: string}
local example: User = {name = ""}
print("unexpected runtime side effect")
return {User = example}
'''
NEGATIVE = '''--!strict
export type Node = {id: number}
return {Node = {id = "not-the-exported-type"}}
'''


def locate(source, needle):
    index = source.index(needle)
    prefix = source[:index]
    line = prefix.count("\n")
    column = len(prefix.rsplit("\n", 1)[-1].encode("utf-16-le")) // 2
    return {"start": {"line": line, "character": column},
            "end": {"line": line, "character": column + len(needle)}}


def run(command, cwd):
    completed = subprocess.run(command, cwd=cwd, text=True, capture_output=True, timeout=50)
    assert completed.returncode == 0, completed
    return {"args": [str(i) for i in command], "stdout": completed.stdout, "stderr": completed.stderr}


def apply(source, edit):
    position = edit["range"]["start"]
    assert edit["range"]["end"] == position
    # Fixture's qualified insertion follows --!strict at column zero.
    assert position == {"line": 1, "character": 0}, edit
    index = source.index("\n") + 1
    return source[:index] + edit["newText"] + source[index:]


def read_only_transports(tua, project):
    report = {}
    original = (project / "src/main.tua").read_bytes()
    wanted = {
        'type Node = index<typeof(require("./types")), "Node">\r\n',
        'type User = index<typeof(require("./runtime")), "User">\r\n',
    }
    for protocol in ("api", "mcp"):
        transport = ApiSession(tua, project, protocol, project)
        try:
            if protocol == "api":
                transport.result("tua.api/initialize", {"capabilities": {"sourceContext": True}})
                result = transport.result("tua.api/codeActions", {"path": "src/main.tua"})
            else:
                transport.result("initialize", {"protocolVersion": "2025-11-25",
                                 "capabilities": {}, "clientInfo": {"name": "migration-import-test", "version": "1"}})
                response = transport.result("tools/call", {"name": "tua_code_actions", "arguments": {"path": "src/main.tua"}})
                assert response["isError"] is False, response
                result = response["structuredContent"]
            assert result["applied"] is False, result
            edits = {edit["newText"] for action in result["actions"]
                     if action["title"].startswith("Import type ")
                     for change in action["preview"]["changes"]
                     for edit in change["edits"]}
            assert edits == wanted, result
            assert (project / "src/main.tua").read_bytes() == original
            report[protocol] = result
            transport.close()
        except BaseException:
            transport.abort()
            raise
    return report


def verify(tua, puc51, luajit, project):
    src = project / "src"
    src.mkdir(parents=True, exist_ok=False)
    (project / "tua.toml").write_text(CONFIG)
    (src / "main.tua").write_bytes(MAIN.encode())
    (src / "types.d.tua").write_text(DECLARATION)
    (src / "runtime.luau").write_text(RUNTIME)
    (src / "wrong.d.luau").write_text(NEGATIVE)
    uri = (src / "main.tua").as_uri()
    env = dict(os.environ)
    env.pop("TUA_LUAU_MIGRATION_SPIKE", None)
    report = {"readOnly": read_only_transports(tua, project)}
    client = Client(tua, project, env)
    source = MAIN
    try:
        report["init"] = client.request("initialize", {
            "processId": None, "rootUri": project.as_uri(), "capabilities": {
                "textDocument": {"diagnostic": {}, "codeAction": {}}
            }
        })
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": uri, "languageId": "tua", "version": 1, "text": source
        }})
        for version, name in [(2, "Node"), (3, "User")]:
            response = client.request("textDocument/codeAction", {
                "textDocument": {"uri": uri}, "range": locate(source, name),
                "context": {"diagnostics": [], "only": ["quickfix"]}
            })
            report[name] = response
            imports = [action for action in response if action["title"].startswith("Import type ")]
            assert len(imports) == 1, imports
            edit = imports[0]["edit"]["changes"][uri][0]
            path = "./types" if name == "Node" else "./runtime"
            assert edit["newText"] == f'type {name} = index<typeof(require("{path}")), "{name}">\r\n', edit
            source = apply(source, edit)
            client.notify("textDocument/didChange", {
                "textDocument": {"uri": uri, "version": version},
                "contentChanges": [{"text": source}]
            })
        report["diagnostics"] = client.request("textDocument/diagnostic", {"textDocument": {"uri": uri}})
        assert not any("Unknown type" in item["message"] for item in report["diagnostics"]["items"])
    finally:
        client.close()
    (src / "main.tua").write_bytes(source.encode())
    # Actual shared native type and completion facts after applying the
    # erased import preview, without running the imported module.
    cursor = locate(source, "firstNode.id")["start"]
    cursor = {"line": cursor["line"], "character": cursor["character"] + len("firstNode.")}
    params = {"path": "src/main.tua", "position": cursor}
    for protocol in ("api", "mcp"):
        evidence = project / ("qualified-" + protocol)
        evidence.mkdir()
        transport = ApiSession(tua, project, protocol, evidence)
        try:
            if protocol == "api":
                transport.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
                hover = transport.result("tua.api/hover", params)
                completion = transport.result("tua.api/completion", params)
            else:
                transport.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                                 "clientInfo": {"name": "late-generic-test", "version": "1"}})
                hover = transport.result("tools/call", {"name": "tua_hover", "arguments": params})["structuredContent"]
                completion = transport.result("tools/call", {"name": "tua_completion", "arguments": params})["structuredContent"]
            assert hover["type"] == "number", hover
            assert any(item["label"] == "id" and item["type"] == "number" for item in completion["items"]), completion
            report["qualified-" + protocol] = {"hover": hover, "completion": completion}
            transport.close()
        except BaseException:
            transport.abort()
            raise
    report["build"] = [run([tua, *args], project)
                       for args in (["fmt"], ["fmt", "--check"], ["check"], ["build"])]
    built = project / "build"
    assert not (built / "types.lua").exists()
    assert "require" not in (built / "main.lua").read_text()
    for runtime in [puc51, luajit]:
        execution = run([runtime, built / "main.lua"], built)
        assert execution["stdout"] == "7\tAda\n", execution
        report["build"].append(execution)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("tua", "puc51", "luajit", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = verify(args.tua.resolve(), args.puc51.resolve(), args.luajit.resolve(), output)
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Actual adopted type-import quick fixes preserve erased runtime absence on both stock VMs")


if __name__ == "__main__":
    main()
