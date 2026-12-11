#!/usr/bin/env python3
"""Real shared native candidate ranking across LSP/API/MCP and source revisions."""
import argparse
import json
import os
from pathlib import Path
from verify_require_completion_transports import ApiSession, Client, CONFIG, measure

MAIN = '''local rankedPlayer = {name = "Ada", pos = {x = 0}, stats = {hp = 7}}
local observed = rankedPlayer.stats.hp
-- rankedPlayer.name rankedPlayer.name rankedPlayer.name
local text = "rankedPlayer.name rankedPlayer.name rankedPlayer.name"
local result = rankedPlayer.
'''
OTHER = '''local other = {pos = {x = 0}, name = "Scout"}
return other.pos.x + other.pos.x
'''
CHANGED = '''local other = {pos = {x = 0}, name = "Scout"}
return other.name .. other.name .. other.name
'''
LIMITED = "local x = {}\n" + "x.a = 1\n" * 8193
CURSOR = {"line": 4, "character": len("local result = rankedPlayer.")}


def assert_order(result, order, limited=False, lsp=False):
    items = result["items"]
    assert result["usageRankingLimited"] is limited, result
    assert result["isIncomplete"] is False, result
    assert [item["label"] for item in items] == order, result
    types = {item["label"]: item["detail" if lsp else "type"] for item in items}
    assert types["name"] == "string" and "number" in types["stats"] and "number" in types["pos"], types
    if lsp:
        assert [item["sortText"] for item in items] == sorted(item["sortText"] for item in items)


def verify(tua, project):
    src = project / "src"
    src.mkdir(parents=True, exist_ok=False)
    (project / "tua.toml").write_text(CONFIG)
    (src / "main.tua").write_text(MAIN)
    (src / "other.luau").write_text(OTHER)
    report = {}
    params = {"path": "src/main.tua", "position": CURSOR}
    for protocol in ("api", "mcp"):
        session = ApiSession(tua, project, protocol, project)
        try:
            if protocol == "api":
                session.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
                def completion():
                    return session.result("tua.api/completion", params)
            else:
                session.result("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                              "clientInfo": {"name": "member-ranking-test", "version": "1"}})
                def completion():
                    result = session.result("tools/call", {"name": "tua_completion", "arguments": params})
                    assert result["isError"] is False, result
                    return result["structuredContent"]
            warm = measure(completion)
            assert_order(warm["result"], ["stats", "pos", "name"])
            rows = {"initialAndWarm": warm}
            if protocol == "api":
                session.result("tua.api/setOverlay", {"path": "src/other.luau", "source": CHANGED})
                rows["overlay"] = completion()
                assert_order(rows["overlay"], ["stats", "name", "pos"])
                session.result("tua.api/setOverlay", {"path": "src/other.luau", "source": LIMITED})
                rows["limited"] = completion()
                # Native candidates and types remain qualified; only the
                # optional lexical ranking is explicitly resource-limited.
                assert_order(rows["limited"], ["name", "pos", "stats"], limited=True)
                session.result("tua.api/clearOverlay", {"path": "src/other.luau"})
                rows["restored"] = completion()
                assert_order(rows["restored"], ["stats", "pos", "name"])
            report[protocol] = rows
            session.close()
        except BaseException:
            session.abort()
            raise

    env = dict(os.environ)
    env.pop("TUA_LUAU_MIGRATION_SPIKE", None)
    client = Client(tua, project, env)
    main_uri = (src / "main.tua").as_uri()
    other_uri = (src / "other.luau").as_uri()
    try:
        client.request("initialize", {"processId": None, "rootUri": project.as_uri(), "capabilities": {}})
        client.notify("initialized", {})
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": main_uri, "languageId": "tua", "version": 1, "text": MAIN
        }})
        def completion():
            return client.request("textDocument/completion", {
                "textDocument": {"uri": main_uri}, "position": CURSOR
            })
        warm = measure(completion)
        assert_order(warm["result"], ["stats", "pos", "name"], lsp=True)
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": other_uri, "languageId": "luau", "version": 1, "text": CHANGED
        }})
        overlay = completion()
        assert_order(overlay, ["stats", "name", "pos"], lsp=True)
        client.notify("textDocument/didClose", {"textDocument": {"uri": other_uri}})
        restored = completion()
        assert_order(restored, ["stats", "pos", "name"], lsp=True)
        report["lsp"] = {"initialAndWarm": warm, "overlay": overlay, "restored": restored}
    finally:
        client.close()
    assert (src / "main.tua").read_text() == MAIN
    assert (src / "other.luau").read_text() == OTHER
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = verify(args.tua.resolve(), output)
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS actual shared member ranking, overlays, explicit resource omission and restoration")


if __name__ == "__main__":
    main()
