#!/usr/bin/env python3
"""Actual LSP/API localization source identities, fixes, Explorer and overlays."""
import argparse
import json
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from verify_cli import write_project  # noqa: E402
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_core import Client  # noqa: E402
sys.path.insert(0, str(HERE.parents[1] / "api"))
from verify_adopted import Session, position  # noqa: E402

SOURCE = '''local read = require("wrapper")
local greeting = I18n.t("menu.greeting", { name = "Ada" }, "fr-CA")
local prefix = I18n.t("menu.gre")
local fields = I18n.t("menu.greeting", { na })
local locale = I18n.setLocale("f")
local missing = I18n.t("menu.absent")
local wrapped = read("menu.greeting")
return greeting
'''
WRAPPER = '''local function read(key: I18nKey)
  return I18n.t(key, { name = "Ada" })
end
return read
'''


def excerpt(source, range_):
    lines = source.splitlines(keepends=True)
    offsets = []
    for endpoint in ("start", "end"):
        line, column = range_[endpoint]["line"], range_[endpoint]["character"]
        prefix = lines[line].encode("utf-16-le")[:column * 2].decode("utf-16-le")
        offsets.append(sum(map(len, lines[:line])) + len(prefix))
    return source[offsets[0]:offsets[1]]


def labels(completion):
    return {item["label"] for item in completion["items"]} if isinstance(completion, dict) else {item["label"] for item in completion}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    out = args.evidence.resolve()
    out.mkdir(parents=True, exist_ok=False)
    root = out / "project"
    write_project(root, SOURCE)
    src = root / "src"
    (src / "wrapper.tua").write_text(WRAPPER)
    (src / "other.tua").write_text('local alias = require("wrapper")\nreturn alias("menu.greeting")\n')
    (src / "shadow.tua").write_text('local I18n = { t = function(key: string) return key end }\nreturn I18n.t("menu.greeting")\n')
    main_path = src / "main.tua"
    fr_path = src / "locales/fr.lua"
    french = fr_path.read_text()
    client = Client(args.tua.resolve(), root, os.environ.copy())
    report = {}
    try:
        client.request("initialize", {"processId": os.getpid(), "rootUri": root.as_uri(),
            "workspaceFolders": [{"uri": root.as_uri(), "name":"i18n-proof"}], "capabilities": {}})
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument":{"uri":main_path.as_uri(),"languageId":"tua","version":1,"text":SOURCE}})
        def request(method, needle, within=0, extra=None, last=False):
            return client.request(method, {"textDocument":{"uri":main_path.as_uri()},
                "position":position(SOURCE, needle, within, last=last), **(extra or {})})
        report["keyCompletion"] = request("textDocument/completion", '"menu.gre"', len('"menu.gre'))
        assert "menu.greeting" in labels(report["keyCompletion"]), report["keyCompletion"]
        report["argCompletion"] = request("textDocument/completion", "{ na }", len("{ na"))
        assert "name" in labels(report["argCompletion"]), report["argCompletion"]
        report["localeCompletion"] = request("textDocument/completion", '"f"', 2)
        assert "fr" in labels(report["localeCompletion"]), report["localeCompletion"]
        report["hover"] = request("textDocument/hover", "menu.greeting", 4)
        assert "Bonjour %{name}" in json.dumps(report["hover"], ensure_ascii=False), report["hover"]
        report["definition"] = request("textDocument/definition", "menu.greeting", 4)
        assert report["definition"]["uri"] == fr_path.as_uri() and excerpt(french, report["definition"]["range"]) == "greeting"
        report["references"] = request("textDocument/references", "menu.greeting", 4, {"context":{"includeDeclaration":True}})
        paths = {item["uri"] for item in report["references"]}
        assert (src/"other.tua").as_uri() in paths and (src/"shadow.tua").as_uri() not in paths, report["references"]
        assert fr_path.as_uri() in paths and (src/"locales/en.lua").as_uri() in paths
        report["rename"] = request("textDocument/rename", "menu.greeting", 4, {"newName":"welcome"})
        assert report["rename"]["changes"][fr_path.as_uri()][0]["newText"] == "welcome"
        assert any("menu.welcome" in edit["newText"] for edit in report["rename"]["changes"][(src/"other.tua").as_uri()])
        assert request("textDocument/rename", "menu.greeting", 4, {"newName":"lines"}) is None
        pos = position(SOURCE, "menu.absent", 2)
        report["quickFix"] = client.request("textDocument/codeAction", {"textDocument":{"uri":main_path.as_uri()},
            "range":{"start":pos,"end":pos},"context":{"diagnostics":[],"only":["quickfix"]}})
        fix = next(action for action in report["quickFix"] if "fallback catalog" in action["title"])
        assert (src/"locales/en.lua").as_uri() in fix["edit"]["changes"] and "TODO" in json.dumps(fix)
        report["explorer"] = client.request("tua/localizationCatalog", {"uri":main_path.as_uri(),"search":"menu.greeting"})
        assert report["explorer"]["total"] == 1 and report["explorer"]["rows"][0]["cells"][1]["preview"] == "Bonjour %{name}!"
        overlay = french.replace("Bonjour", "Salut 😀")
        client.notify("textDocument/didOpen", {"textDocument":{"uri":fr_path.as_uri(),"languageId":"lua","version":1,"text":overlay}})
        report["explorerOverlay"] = client.request("tua/localizationCatalog", {"uri":main_path.as_uri(),"search":"menu.greeting"})
        assert report["explorerOverlay"]["rows"][0]["cells"][1]["preview"] == "Salut 😀 %{name}!"
        report["hoverOverlay"] = request("textDocument/hover", "menu.greeting", 4)
        assert "Salut 😀" in json.dumps(report["hoverOverlay"], ensure_ascii=False)
        client.notify("textDocument/didClose", {"textDocument":{"uri":fr_path.as_uri()}})
        report["restored"] = client.request("tua/localizationCatalog", {"uri":main_path.as_uri(),"search":"menu.greeting"})
        assert report["restored"]["rows"] == report["explorer"]["rows"] and fr_path.read_text() == french
    finally:
        client.close()

    api_out = out / "api"
    api_out.mkdir()
    api = Session(args.tua.resolve(), root, "api", api_out)
    try:
        api.result("tua.api/initialize", {"capabilities":{"sourceContext":False}})
        report["apiHover"] = api.result("tua.api/hover", {"path":"src/main.tua","position":position(SOURCE,"menu.greeting",4)})
        assert "Bonjour" in report["apiHover"]["documentation"]
        report["apiCompletion"] = api.result("tua.api/completion", {"path":"src/main.tua","position":position(SOURCE,'"menu.gre"',len('"menu.gre'))})
        assert "menu.greeting" in labels(report["apiCompletion"])
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(args.tua.resolve(), root, "mcp", api_out)
    try:
        mcp.result("initialize", {"protocolVersion":"2025-11-25", "capabilities":{},
            "clientInfo":{"name":"i18n-proof","version":"1"}})
        def tool(name, arguments):
            result = mcp.result("tools/call", {"name":name,"arguments":arguments})
            assert not result["isError"], result
            return result["structuredContent"]
        report["mcpHover"] = tool("tua_hover", {"path":"src/main.tua","position":position(SOURCE,"menu.greeting",4)})
        assert "Bonjour" in report["mcpHover"]["documentation"]
        report["mcpCompletion"] = tool("tua_completion", {"path":"src/main.tua","position":position(SOURCE,'"menu.gre"',len('"menu.gre'))})
        assert "menu.greeting" in labels(report["mcpCompletion"])
        report["mcpReferences"] = tool("tua_references", {"path":"src/main.tua","position":position(SOURCE,"menu.greeting",4),"includeDeclaration":True})
        assert any(item["path"].endswith("other.tua") for item in report["mcpReferences"]["references"])
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print("Actual adopted localization LSP/API/MCP navigation, completion, quickfix and Explorer overlays PASS")


if __name__ == "__main__":
    main()
