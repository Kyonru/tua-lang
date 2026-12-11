#!/usr/bin/env python3
"""Actual adopted DSL LSP/API/MCP queries, preview, and unsaved registry edits."""
import argparse
import json
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_core import Client
sys.path.insert(0, str(HERE.parents[1] / "api"))
from verify_adopted import Session, position

SCENE = """@dialogue 1
@text rich
@document editor.scene
@characters Cast "characters"
@context "context"
@events "events"
@actions "actions"
@bind coins context.player.coins
[start]
// @id editor.hello
Cast.Guide: [em]Café 🧪[/em], coins %{coins}.
@expression happy
@voice {"cue":"greeting","sourceLocale":"en","fallback":"source"}
@emit shown 0 reward [id:editor.reward] {"score": 2}
// @id editor.buy
-> Buy [target:purchase]
[purchase]
@action buy [id:editor.buy.action] [success:done] [failure:start] {"item":"shell"}
[done]
// @id editor.done
: Done. (end)
"""
CHARACTERS = """local Guide = {
  name = "Guide",
  portrait = "guide.png",
  expressions = { happy = { portrait = "guide-happy.png" } },
}
return { Guide = Guide }
"""
EVENTS = "return Dialogue.events({ reward = Save.shape(Save.record({ score = Save.number(0) })) })\n"
ACTIONS = """return Dialogue.actions({
  buy = { payload = Save.shape(Save.record({ item = Save.string("") })), effect = "consequential" },
})
"""
CONTEXT = """local events = require("events")
local actions = require("actions")
return Dialogue.context({
  facts = Save.shape(Save.record({ player = Save.record({ coins = Save.number(0) }) })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
  events = events,
  actions = actions,
})
"""


def write_project(root):
    src = root / "src"
    src.mkdir(parents=True)
    (root / "tua.toml").write_text('''language = "luau"
source = "src"
out = "build"
main = "main.tua"
target = "lua51"

[i18n]
enabled = true
default_locale = "en"
fallback_locale = "en"

[[i18n.catalogs]]
locale = "en"
path = "locales/en.lua"
''')
    (src / "scene.tdialogue").write_text(SCENE)
    (src / "characters.tua").write_text(CHARACTERS)
    (src / "context.tua").write_text(CONTEXT)
    (src / "events.tua").write_text(EVENTS)
    (src / "actions.tua").write_text(ACTIONS)
    (src / "main.tua").write_text('local context = require("context")\nlocal text = I18n.t("editor.hello", { coins = 4 })\nreturn context.new(require("scene"), { player = { coins = 4 } }), text\n')
    (src / "other.tdialogue").write_text('''@dialogue 1
[start]
// @id editor.other
: Other. (end)
@voice {"cue":"greeting","sourceLocale":"en","fallback":"source"}
''')
    locales = src / "locales"
    locales.mkdir()
    (locales / "en.lua").write_text('''return {
  en = {
    editor = {
      hello = "[em]Café 🧪[/em], coins %{coins}.",
      buy = "Buy",
      done = "Done.",
      other = "Other.",
    },
  },
}
''')

    return src


def lsp_pos(source, needle, within=0):
    prefix = source[:source.index(needle) + within]
    return {"line": prefix.count("\n"), "character": len(prefix.rsplit("\n",1)[-1].encode("utf-16-le")) // 2}


def excerpt(source, range_):
    lines = source.splitlines(keepends=True)
    offsets = []
    for name in ("start", "end"):
        pos = range_[name]
        prefix = lines[pos["line"]].encode("utf-16-le")[:pos["character"]*2].decode("utf-16-le")
        offsets.append(sum(map(len,lines[:pos["line"]]))+len(prefix))
    return source[offsets[0]:offsets[1]]


def labels(value):
    items = value["items"] if isinstance(value, dict) else value
    return {item["label"] for item in items}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--lsp-only", action="store_true")
    args = parser.parse_args()
    out = args.evidence.resolve()
    out.mkdir(parents=True, exist_ok=False)
    root = out / "project"
    src = write_project(root)
    scene = src / "scene.tdialogue"
    uri = scene.as_uri()
    character_path = src / "characters.tua"
    character_uri = character_path.as_uri()
    client = Client(args.tua.resolve(), root, os.environ.copy())
    report = {}
    try:
        client.request("initialize", {"processId":os.getpid(),"rootUri":root.as_uri(),"capabilities":{}})
        client.notify("initialized", {})
        for file_uri, language, source in ((uri,"tdialogue",SCENE),(character_uri,"tua",CHARACTERS)):
            client.notify("textDocument/didOpen", {"textDocument":{"uri":file_uri,"languageId":language,"version":1,"text":source}})

        def request(method, needle, within=0, extra=None, text=SCENE):
            return client.request(method, {"textDocument":{"uri":uri},"position":lsp_pos(text,needle,within),**(extra or {})})

        report["characters"] = request("textDocument/completion", "Cast.Guide", 5)
        assert "Guide" in labels(report["characters"]), report["characters"]
        report["characterHover"] = request("textDocument/hover", "Cast.Guide", 7)
        assert "character:" in json.dumps(report["characterHover"])
        report["characterDefinition"] = request("textDocument/definition", "Cast.Guide", 7)
        assert report["characterDefinition"]["uri"] == character_uri
        report["expression"] = request("textDocument/completion", "@expression happy", len("@expression "))
        assert "happy" in labels(report["expression"]), report["expression"]
        report["expressionDefinition"] = request("textDocument/definition", "@expression happy", len("@expression h"))
        assert report["expressionDefinition"]["uri"] == character_uri
        report["context"] = request("textDocument/completion", "context.player.coins", len("context.player.co"))
        assert "coins" in labels(report["context"]), report["context"]
        report["contextHover"] = request("textDocument/hover","context.player.coins",len("context.player.co"))
        assert "number" in json.dumps(report["contextHover"])
        report["contextDefinition"] = request("textDocument/definition","context.player.coins",len("context.player.co"))
        assert report["contextDefinition"]["uri"] == (src/"context.tua").as_uri()
        assert excerpt(CONTEXT,report["contextDefinition"]["range"]) == "coins", report["contextDefinition"]
        report["placeholder"] = request("textDocument/completion","%{coins}",len("%{co"))
        assert "coins" in labels(report["placeholder"]), report["placeholder"]
        report["event"] = request("textDocument/completion","reward [id",2)
        assert "reward" in labels(report["event"]), report["event"]
        report["eventField"] = request("textDocument/completion",'"score"',3)
        assert "score" in labels(report["eventField"]), report["eventField"]
        report["action"] = request("textDocument/completion","buy [id",1)
        assert "buy" in labels(report["action"]), report["action"]
        report["eventDefinition"] = request("textDocument/definition","reward [id",2)
        assert report["eventDefinition"]["uri"] == (src/"events.tua").as_uri()
        assert excerpt(EVENTS,report["eventDefinition"]["range"]) == "reward"
        report["fieldDefinition"] = request("textDocument/definition",'"score"',3)
        assert excerpt(EVENTS,report["fieldDefinition"]["range"]) == "score"
        report["voice"] = request("textDocument/completion",'"greeting"',4)
        assert "greeting" in labels(report["voice"]), report["voice"]
        report["voiceHover"] = request("textDocument/hover",'"greeting"',4)
        assert "Voice cue" in json.dumps(report["voiceHover"])
        report["voiceReferences"] = request("textDocument/references",'"greeting"',4,{"context":{"includeDeclaration":True}})
        assert {(src/"scene.tdialogue").as_uri(),(src/"other.tdialogue").as_uri()} == {item["uri"] for item in report["voiceReferences"]}
        report["richHover"] = request("textDocument/hover","[em]",2)
        assert report["richHover"] is not None
        report["richActions"] = client.request("textDocument/codeAction",{"textDocument":{"uri":uri},
            "range":{"start":lsp_pos(SCENE,"Café 🧪"),"end":lsp_pos(SCENE,"Café 🧪",len("Café 🧪"))},
            "context":{"diagnostics":[],"only":["refactor.rewrite.dialogueText"]}})
        assert any(action["title"]=="Remove Emphasis" for action in report["richActions"]), report["richActions"]
        report["textIdHover"] = request("textDocument/hover","editor.hello",3)
        assert report["textIdHover"], report["textIdHover"]
        report["textIdReferences"] = request("textDocument/references","editor.hello",3,{"context":{"includeDeclaration":True}})
        assert {(src/"scene.tdialogue").as_uri(),(src/"main.tua").as_uri(),(src/"locales/en.lua").as_uri()} <= {item["uri"] for item in report["textIdReferences"]}
        report["textIdRename"] = request("textDocument/rename","editor.hello",3,{"newName":"welcome"})
        assert {(src/"scene.tdialogue").as_uri(),(src/"main.tua").as_uri(),(src/"locales/en.lua").as_uri()} <= set(report["textIdRename"]["changes"])
        report["label"] = request("textDocument/completion","target:purchase",len("target:pur"))
        assert "purchase" in labels(report["label"]), report["label"]
        report["references"] = request("textDocument/references","[purchase]",2,{"context":{"includeDeclaration":True}})
        assert len(report["references"]) == 2, report["references"]
        report["rename"] = request("textDocument/rename","[purchase]",2,{"newName":"shop"})
        assert len(report["rename"]["changes"][uri]) == 2 and all(edit["newText"]=="shop" for edit in report["rename"]["changes"][uri])
        assert request("textDocument/rename","[purchase]",2,{"newName":"done"}) is None
        report["preview"] = client.request("tua/dialoguePreview",{"textDocument":{"uri":uri},"mockContext":"{\"context\":{\"player\":{\"coins\":4}},\"locals\":{}}"})
        preview = report["preview"]["preview"]
        assert any(route["kind"]=="actionSuccess" and route["target"]=="done" for route in preview["routes"]), preview
        assert "guide-happy.png" in json.dumps(preview) and "Café" in json.dumps(preview,ensure_ascii=False), preview
        edited = CHARACTERS.replace("return { Guide = Guide }","return { Guide = Guide, Scout = Guide }")
        client.notify("textDocument/didChange",{"textDocument":{"uri":character_uri,"version":2},"contentChanges":[{"text":edited}]})
        report["characterOverlay"] = request("textDocument/completion","Cast.Guide",5)
        assert "Scout" in labels(report["characterOverlay"])
        incomplete = SCENE.replace("Cast.Guide:","Cast.")
        client.notify("textDocument/didChange",{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":incomplete}]})
        report["incomplete"] = request("textDocument/completion","Cast.",5,text=incomplete)
        assert "Scout" in labels(report["incomplete"]), report["incomplete"]
        report["incompleteLinks"] = client.request("textDocument/documentLink",{"textDocument":{"uri":uri}})
        targets = {item["target"] for item in report["incompleteLinks"]}
        assert {(src/"characters.tua").as_uri(),(src/"context.tua").as_uri(),(src/"events.tua").as_uri(),(src/"actions.tua").as_uri()} <= targets
        client.notify("textDocument/didClose",{"textDocument":{"uri":character_uri}})
        report["closed"] = request("textDocument/completion","Cast.",5,text=incomplete)
        assert "Scout" not in labels(report["closed"]) and "Guide" in labels(report["closed"])
        wrong_kind = SCENE.replace('@context "context"','@context "events"')
        client.notify("textDocument/didChange",{"textDocument":{"uri":uri,"version":3},"contentChanges":[{"text":wrong_kind}]})
        report["wrongKind"] = request("textDocument/completion","context.player.coins",len("context.player.co"),text=wrong_kind)
        assert not labels(report["wrongKind"]), report["wrongKind"]
        report["authoredBindingDespiteWrongKind"] = request("textDocument/definition","%{coins}",len("%{co"),text=wrong_kind)
        assert report["authoredBindingDespiteWrongKind"]["uri"] == uri
        assert excerpt(wrong_kind,report["authoredBindingDespiteWrongKind"]["range"]) == "coins"
    finally:
        client.close()
    (out / "lsp-report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")
    if args.lsp_only:
        print("Actual adopted DSL LSP registry/character, flow, preview, incomplete overlay PASS")
        return
    api_out = out / "api"
    api_out.mkdir()
    api = Session(args.tua.resolve(),root,"api",api_out)
    try:
        api.result("tua.api/initialize",{"capabilities":{"sourceContext":False}})
        report["apiHover"] = api.result("tua.api/hover",{"path":"src/scene.tdialogue","position":position(SCENE,"Cast.Guide",7)})
        assert "character:" in report["apiHover"]["documentation"] and report["apiHover"]["definitions"][0]["path"].endswith("characters.tua")
        report["apiCompletion"] = api.result("tua.api/completion",{"path":"src/scene.tdialogue","position":position(SCENE,"Cast.Guide",5)})
        assert "Guide" in labels(report["apiCompletion"])
        report["apiReferences"] = api.result("tua.api/references",{"path":"src/scene.tdialogue","position":position(SCENE,"[purchase]",2),"includeDeclaration":True})
        assert len(report["apiReferences"]["references"]) == 2
        report["apiContextHover"] = api.result("tua.api/hover",{"path":"src/scene.tdialogue","position":position(SCENE,"context.player.coins",len("context.player.co"))})
        assert report["apiContextHover"]["type"] == "number"
        report["apiTextIdReferences"] = api.result("tua.api/references",{"path":"src/scene.tdialogue","position":position(SCENE,"editor.hello",3),"includeDeclaration":True})
        assert any(item["path"].endswith("main.tua") for item in report["apiTextIdReferences"]["references"])
        api.close()
    except BaseException:
        api.abort()
        raise
    mcp = Session(args.tua.resolve(),root,"mcp",api_out)
    try:
        mcp.result("initialize",{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"dialogue-test","version":"1"}})
        def tool(name, arguments):
            result=mcp.result("tools/call",{"name":name,"arguments":arguments})
            return result.get("structuredContent") or json.loads(result["content"][0]["text"])
        report["mcpCompletion"] = tool("tua_completion",{"path":"src/scene.tdialogue","position":position(SCENE,"Cast.Guide",5)})
        assert "Guide" in labels(report["mcpCompletion"])
        mcp.close()
    except BaseException:
        mcp.abort()
        raise
    (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")
    print("Actual adopted DSL LSP/API/MCP editor contracts PASS")


if __name__ == "__main__":
    main()
