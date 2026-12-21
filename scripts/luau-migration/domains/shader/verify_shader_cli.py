#!/usr/bin/env python3
"""Actual adopted CLI/API/MCP/LSP shader model and overlay qualification."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "api"))
from verify_adopted import Session, position
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_core import Client

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\n[shaders]\nvalidate = "off"\n'
SHADER = '''#include "assets/params.glsl"
extern vec4 tint;
vec4 effect(vec4 c, Image texture, vec2 uv, vec2 screen) {
    return Texel(texture, uv) * c * tint * time;
}
'''
PARAMS = "extern number time;\n"
SOURCE = '''local fx = shader("assets/wave.glsl")
fx:send("time", 7)
fx:sendColor("tint", { 1, 1, 1, 1 })
'''


def command(tua, project, out, name, args, expected=0):
    result = subprocess.run([tua, *args], cwd=project, capture_output=True, text=True, timeout=90)
    (out / f"{name}.stdout").write_text(result.stdout)
    (out / f"{name}.stderr").write_text(result.stderr)
    assert result.returncode == expected, result


def guarded_send_checks(tua, out):
    project = out / "guards"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    (src / "optional.glsl").write_text(SHADER.replace('#include "assets/params.glsl"', PARAMS)
        .replace(" * tint * time", ""))
    main = src / "main.luau"
    main.write_text('''local fx = love.graphics.newShader("optional.glsl")
local other = love.graphics.newShader("optional.glsl")
if fx:hasUniform("time") then
    fx:send("time", love.timer.getTime())
    other:send("time", 1) -- warn
    fx:sendColor("tint", { 1, 1, 1, 1 }) -- warn
    do
        local fx = other
        fx:send("time", 1) -- warn
    end
    local function _taskLater()
        fx:send("time", 2) -- warn
    end
    fx = other
    fx:send("time", 3) -- warn
else
    fx:send("time", 4) -- warn
end
if fx:hasUniform("tint") then
    fx:sendColor("tint", { 1, 1, 1, 1 })
end
if fx:hasUniform("time") or fx:hasUniform("tint") then
    fx:send("time", 5) -- warn
end
fx:send("time", 6) -- warn
''')
    command(tua, project, out, "guards", ["check"])
    messages = (out / "guards.stderr").read_text() + (out / "guards.stdout").read_text()
    expected = [i for i, line in enumerate(main.read_text().splitlines(), 1) if "-- warn" in line]
    assert messages.count("TL2014") == len(expected), messages
    for line in expected:
        assert any(f"main.luau:{line}:" in msg and "TL2014" in msg for msg in messages.splitlines()), messages

    main.write_text('''local fx = love.graphics.newShader("optional.glsl")
if fx:hasUniform("time") then
    fx:send("time", false)
end
if fx:hasUniform("typo") then
    fx:send("typo", 1)
end
''')
    command(tua, project, out, "guard-errors", ["check"], expected=1)
    errors = (out / "guard-errors.stderr").read_text() + (out / "guard-errors.stdout").read_text()
    assert "TL2014" not in errors and "TL2015" in errors and "TL2013" in errors, errors


def api_checks(tua, project, out, source):
    api = Session(tua, project, "api", out)
    path = "src/main.tua"
    params = {"path": path, "position": position(source, '"time"', 3)}
    include = "src/assets/params.glsl"
    shader = "src/assets/wave.glsl"
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        def hover(kind):
            response = api.result("tua.api/hover", params)
            assert f"extern {kind} time" in response["documentation"], response
            assert response["definitions"][0]["path"].endswith("params.glsl"), response
        hover("number")
        result = api.result("tua.api/completion", params)
        assert {item["label"] for item in result["items"]} == {"time", "tint"}, result
        assert any("number" in item["detail"] for item in result["items"] if item["label"] == "time"), result
        api.result("tua.api/setOverlay", {"path": include, "source": "extern bool time;\nextern number newUniform;\n"})
        hover("bool")
        errors = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any("TL2015" == item["code"] for item in errors), errors
        api.result("tua.api/setOverlay", {"path": shader, "source": SHADER.replace("tint", "glow")})
        hover("bool")
        errors = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any(item["code"] == "TL2013" and "tint" in item["message"] for item in errors), errors
        api.result("tua.api/clearOverlay", {"path": include})
        hover("number")
        errors = api.result("tua.api/diagnostics", {})["diagnostics"]
        assert any(item["code"] == "TL2013" for item in errors) and not any(item["code"] == "TL2015" for item in errors), errors
        api.result("tua.api/clearOverlay", {"path": shader})
        assert api.result("tua.api/diagnostics", {})["diagnostics"] == []
        incomplete = 'local fx = shader("assets/wave.glsl")\nfx:send("ti'
        api.result("tua.api/setOverlay", {"path": path, "source": incomplete})
        result = api.result("tua.api/completion", {"path": path,
            "position": position(incomplete, 'fx:send("ti', len('fx:send("ti'))})
        assert {item["label"] for item in result["items"]} == {"time", "tint"}, result
        api.result("tua.api/clearOverlay", {"path": path})
        assert (project / include).read_text() == PARAMS and (project / shader).read_text() == SHADER
        api.close()
    except BaseException:
        api.abort()
        raise


def mcp_checks(tua, project, out, source):
    mcp = Session(tua, project, "mcp", out)
    try:
        mcp.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "shader-migration", "version": "1"}})
        params = {"path": "src/main.tua", "position": position(source, '"time"', 3)}
        hover = mcp.result("tools/call", {"name": "tua_hover", "arguments": params})
        assert not hover["isError"] and "extern number time" in hover["structuredContent"]["documentation"], hover
        completion = mcp.result("tools/call", {"name": "tua_completion", "arguments": params})
        assert not completion["isError"] and any(item["label"] == "tint" for item in completion["structuredContent"]["items"]), completion
        mcp.close()
    except BaseException:
        mcp.abort()
        raise


def lsp_checks(tua, project, out, source):
    client = Client(tua, project, os.environ.copy())
    main = project / "src/main.tua"
    include = project / "src/assets/params.glsl"
    evidence = {}
    try:
        client.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "shader-proof"}],
            "initializationOptions": {"workspaceTrusted": False}, "capabilities": {}})
        client.notify("initialized", {})
        for path, language, text in ((main, "tua", source), (include, "glsl", PARAMS)):
            client.notify("textDocument/didOpen", {"textDocument": {
                "uri": path.as_uri(), "languageId": language, "version": 1, "text": text}})
        params = {"textDocument": {"uri": main.as_uri()}, "position": position(source, '"time"', 3)}
        hover = evidence["hover"] = client.request("textDocument/hover", params)
        assert "extern number time" in hover["contents"]["value"], hover
        definition = evidence["definition"] = client.request("textDocument/definition", params)
        assert definition["uri"] == include.as_uri(), definition
        assert definition["range"]["start"] == {"line": 0, "character": 14}, definition
        completions = evidence["completions"] = client.request("textDocument/completion", params)
        assert {item["label"] for item in completions["items"]} == {"time", "tint"}, completions
        assert all("documentation" in item and "data" not in item for item in completions["items"]), completions
        client.notify("textDocument/didChange", {"textDocument": {"uri": include.as_uri(), "version": 2},
            "contentChanges": [{"text": "extern bool time;\n"}]})
        overlay = evidence["overlayHover"] = client.request("textDocument/hover", params)
        assert "extern bool time" in overlay["contents"]["value"], overlay
        client.notify("textDocument/didClose", {"textDocument": {"uri": include.as_uri()}})
        restored = evidence["restoredHover"] = client.request("textDocument/hover", params)
        assert "extern number time" in restored["contents"]["value"], restored
        incomplete = 'local fx = shader("assets/wave.glsl")\nfx:send("ti'
        client.notify("textDocument/didChange", {"textDocument": {"uri": main.as_uri(), "version": 2},
            "contentChanges": [{"text": incomplete}]})
        partial = evidence["incomplete"] = client.request("textDocument/completion", {
            "textDocument": {"uri": main.as_uri()},
            "position": position(incomplete, 'fx:send("ti', len('fx:send("ti')),
        })
        assert {item["label"] for item in partial["items"]} == {"time", "tint"}, partial
        assert include.read_text() == PARAMS and main.read_text() == source
        (out / "lsp.json").write_text(json.dumps(evidence, indent=2) + "\n")
    finally:
        client.close()


def stock_compilation_checks(tua, love, out):
    project = out / "stock-validation"
    assets = project / "src/assets"
    assets.mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG.replace('validate = "off"', 'validate = "love"'))
    (project / "src/main.tua").write_text(SOURCE)
    (assets / "wave.glsl").write_text(SHADER)
    include = assets / "params.glsl"
    include.write_text(PARAMS)
    command(tua, project, out, "stock-format", ["fmt"])
    command(tua, project, out, "stock-format-check", ["fmt", "--check"])
    args = ["check", "--love", love]
    command(tua, project, out, "stock-positive", args)
    assert "checked 1 file(s)" in (out / "stock-positive.stdout").read_text()
    assert "skipped" not in (out / "stock-positive.stdout").read_text()
    include.write_text(PARAMS + "float broken = ;\n")
    result = subprocess.run([tua, *args], cwd=project, capture_output=True, text=True, timeout=90)
    (out / "stock-negative.stdout").write_text(result.stdout)
    (out / "stock-negative.stderr").write_text(result.stderr)
    assert result.returncode != 0, result
    diagnostic = result.stderr + result.stdout
    assert "params.glsl:2:1 error TL2016" in diagnostic, diagnostic
    assert "main.tua:1:" in diagnostic and "does not compile" in diagnostic, diagnostic


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--love", type=Path, help="also qualify actual external shader compilation on a graphics-capable host")
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "project"
    assets = project / "src/assets"
    assets.mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    (assets / "wave.glsl").write_text(SHADER)
    (assets / "params.glsl").write_text(PARAMS)
    main = project / "src/main.tua"
    main.write_text(SOURCE)
    command(tua, project, out, "format", ["fmt"])
    command(tua, project, out, "format-check", ["fmt", "--check"])
    command(tua, project, out, "check", ["check"])
    source = main.read_text()
    guarded_send_checks(tua, out)
    api_checks(tua, project, out, source)
    mcp_checks(tua, project, out, source)
    lsp_checks(tua, project, out, source)
    if args.love:
        stock_compilation_checks(tua, args.love.resolve(), out)
    print("PASS adopted shader CLI/API/MCP/LSP, include overlays and incomplete completion",
        hashlib.sha256(tua.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
