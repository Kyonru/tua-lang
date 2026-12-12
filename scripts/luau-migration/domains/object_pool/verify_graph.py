#!/usr/bin/env python3
"""Actual shared checked ObjectPool/ECS graph, diagnostic and overlay proof."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial
from verify_core import Client

PROVIDER = '''local Position = ECS.component("Position", {x = "number", label = "number"})
return {Position = Position}
'''
MAIN = '''local C = require("components")
local world = ECS.world()
local Actor = ECS.component("Actor", {hp = "number"})
local Velocity = ECS.component("Velocity", {x = "number"})
local Damage = ECS.component("Damage", {hp = "number"})
local Flag = ECS.component("Flag", {active = "boolean"})
local makePool = objectPool
local p = makePool({
  reset = function(item)
    item.hp = 0
  end,
  create = function()
    return {hp = 10}
  end,
})
local returned = p:acquire()
local retained = p:acquire()
p:release(returned)
local alias = p
local aliased = alias:acquire()
local release = p.release
release(p, aliased)
local foreign = objectPool({create = function() return {hp = 0} end})
foreign:release(retained)
local e = world:create()
world:add(e, Actor, retained)
local move = ECS.system(world, {C.Position, Velocity}, function(dt, position, velocity)
  position.x += velocity.x * dt
  local temporary = {dt}
  local image = love.graphics.newImage("assets/sprites.png")
end)
local read = world:reader(C.Position)
local wide = world:query({C.Position, Velocity, Actor, Damage, Flag})
do
  local objectPool = function()
    return {acquire = function() return {} end}
  end
  local fake = objectPool()
  fake.acquire()
end
return p
'''
SIDE = '''local other = objectPool({create = function() return {label = "side"} end})
other:prewarm(3)
local value = other:acquire()
other:clear()
return other
'''
COLLECTION = '''local pool = objectPool({create = function() return {hp = 10} end})
local foreign = objectPool({create = function() return {hp = 10} end})
local active = {pool:acquire()}
local state = {items = active}
local function reset()
  for _, item in ipairs(state.items) do
    pool:release(item)
  end
  state.items = {}
end
local function spawn()
  local spawned = pool:acquire()
  table.insert(state.items, spawned)
end
local function retire()
  for index = #state.items, 1, -1 do
    local expired = state.items[index]
    if expired.hp == 0 then
      pool:release(expired)
      table.remove(state.items, index)
    end
  end
end
return {spawn = spawn, reset = reset, retire = retire}
'''
ECS_CLEANUP = '''local pool = objectPool({
  create = function()
    return { hp = 10 }
  end,
})
local foreign = objectPool({
  create = function()
    return { hp = 10 }
  end,
})
local world = ECS.world()
local otherWorld = ECS.world()
local Effect = ECS.component("Effect", { hp = "number" })
local Other = ECS.component("Other", { hp = "number" })
local function spawn()
  local acquired = pool:acquire()
  world:add(world:create(), Effect, acquired)
end
local cleanup = ECS.system(world, {Effect}, function(entity, item)
  if item.hp == 0 then
    world:destroy(entity)
    pool:release(item)
  end
end)
return spawn, cleanup, foreign, otherWorld, Other
'''


def query(name):
    return [{"id": name, "operation": name, "line": 0, "column": 0, "complete": False}]


def native(args, report):
    definitions = args.definitions.read_text()
    sources = {"main.tua": MAIN, "components.luau": PROVIDER, "side.luau": SIDE, "ordinary.tua": "return 1\n"}
    edges = [{"from": "main.tua", "literal": "components", "to": "components.luau"}]
    with Session(args.library.resolve()) as session:
        def request(name, value):
            response = report[name] = session(value)
            assert response["status"] == "checked", response
            assert not [error for error in response["diagnostics"] if error["severity"] == "error"], response["diagnostics"]
            return response

        start = initial(sources, "main.tua", [], definitions=definitions, edges=edges)
        start["nativeDomains"] = ["ecs", "game", "love"]
        checked = request("nativeDiagnostics", start)
        warnings = [item for item in checked["diagnostics"] if item.get("code") == "TL5007"]
        assert len(warnings) == 1 and "Actor" in warnings[0]["message"], warnings
        def graph(name, operation, revision, changes=None):
            value = delta(revision, revision - 1 if changes else revision)
            value.update({"entry": "main.tua", "queries": query(operation)})
            if changes:
                value["sourceChanges"] = changes
            return request(name, value)
        pool = graph("nativePool", "object-pool-graph", 1)
        main = pool["poolGraphs"]["main.tua"]
        assert len(main["pools"]) == 2 and all("hp: number" in item["itemType"] for item in main["pools"]), main
        assert len(main["operations"]) == 6 and len(main["insights"]) == 1, main
        assert main["insights"][0]["message"] == warnings[0]["message"] and main["insights"][0]["span"] == warnings[0]["span"]
        assert main["operations"][-1]["pool"] == 1, main
        assert not pool["poolGraphs"]["side.luau"]["insights"]
        assert "ordinary.tua" not in pool["metrics"]["poolGraphModules"]
        warm = graph("nativePoolWarm", "object-pool-graph", 1)
        assert warm["poolGraphs"] == pool["poolGraphs"] and not warm["metrics"]["checkedModules"] and not warm["metrics"]["poolGraphCapturedModules"], warm
        ecs = graph("nativeEcs", "ecs-graph", 1)
        main = ecs["ecsGraphs"]["main.tua"]
        identity = ecs["ecsGraphs"]["components.luau"]["components"][0]["identity"]
        assert main["systems"][0]["components"][0]["identity"] == identity
        assert [use["access"] for use in main["systems"][0]["components"]] == ["readWrite", "read"]
        assert any(query["kind"] == "reader" and query["components"][0]["identity"] == identity for query in main["queries"])
        assert {insight["kind"] for insight in main["insights"]} == {"callbackAllocation", "resourceConstruction", "wideQueryAllocation"}
        warm = graph("nativeEcsWarm", "ecs-graph", 1)
        assert not warm["metrics"]["checkedModules"] and not warm["metrics"]["ecsGraphCapturedModules"], warm
        modified = "-- 🧪 overlay\r\n" + MAIN.replace("p:release(returned)", "-- no visible release").replace("\n", "\r\n")
        changed = graph("nativeOverlay", "object-pool-graph", 2, {"main.tua": {"version": 2, "text": modified}})
        main = changed["poolGraphs"]["main.tua"]
        assert len(main["insights"]) == 2 and "side.luau" not in changed["metrics"]["checkedModules"], changed
        update = graph("nativeImportedOverlay", "ecs-graph", 3, {"components.luau": {"version": 3, "text": PROVIDER.replace('label = "number"', 'label = "string"')}})
        fields = update["ecsGraphs"]["components.luau"]["components"][0]["fields"]
        assert {item["name"]: item["type"] for item in fields}["label"] == "string", fields
        assert "ordinary.tua" not in update["metrics"]["checkedModules"]


def collection_ownership(args, report):
    spawn = "  table.insert(state.items, spawned)"
    release = "      pool:release(expired)"
    removal = "      table.remove(state.items, index)"
    reset = """  for _, item in ipairs(state.items) do
    pool:release(item)
  end
  state.items = {}
"""
    indexed = COLLECTION.replace(reset, "")
    cases = [
        ("recordWithReset", COLLECTION, False),
        ("recordWithIndexedCleanup", indexed, False),
        ("recordWithResetOnly", COLLECTION.replace(release + "\n" + removal, "      break"), False),
        ("localArray", indexed.replace("state.items", "active"), False),
        ("localArrayAlias", indexed.replace("state.items", "active").replace(
            "local function retire()", "local owner = active\nlocal function retire()"
        ).replace("local expired = active[index]", "local expired = owner[index]"), False),
        ("foreignPool", indexed.replace(release, release.replace("pool", "foreign")), True),
        ("shadowedArray", indexed.replace(
            "local function retire()", "local function retire()\n  local state = {items = {pool:acquire()}}"
        ), True),
        ("differentField", indexed.replace("items = active", "items = active, backups = {pool:acquire()}").replace(
            "local expired = state.items[index]", "local expired = state.backups[index]"
        ), True),
        ("conditionalAppend", indexed.replace(spawn, "  if spawned.hp > 0 then\n  " + spawn + "\n  end"), True),
        ("noRemoval", indexed.replace(removal, ""), True),
        ("differentBranch", indexed.replace(removal, "    else\n" + removal), True),
        ("wrongIndex", indexed.replace("table.remove(state.items, index)", "table.remove(state.items, 1)"), True),
        ("forwardLoop", indexed.replace("#state.items, 1, -1", "1, #state.items"), True),
        ("droppedWithoutRelease", indexed.replace(release, ""), True),
        ("uncheckedReset", COLLECTION.replace("    pool:release(item)", "    foreign:release(item)"), True),
        ("outsideRemoval", indexed.replace("local function reset()\n", "local function reset()\n  table.remove(state.items)\n"), True),
        ("overwrittenField", indexed.replace("local function reset()\n", "local function reset()\n  state.items = {}\n"), True),
        ("overwrittenSlot", indexed.replace("local function reset()\n", "local function reset()\n  state.items[1] = {hp = 0}\n"), True),
        ("secondOwner", indexed.replace(spawn, spawn + "\n  table.insert(active, spawned)"), True),
        ("positionedInsert", indexed.replace(spawn, spawn + "\n  table.insert(state.items, 1, {hp = 1})"), True),
        ("shadowedLibrary", indexed.replace(
            "local function spawn()", "local table = {insert = function(items, item) end, remove = table.remove}\nlocal function spawn()"
        ), True),
    ]
    sources = {"main.tua": cases[0][1], "ordinary.luau": "return 1\n"}
    definitions = args.definitions.read_text()
    with Session(args.library.resolve()) as session:
        start = initial(sources, "main.tua", [], definitions=definitions)
        start["nativeDomains"] = ["ecs", "game", "love"]
        for revision, (name, source, warning) in enumerate(cases, 1):
            if revision == 1:
                request = start
            else:
                request = delta(revision, revision - 1)
                request.update({"entry": "main.tua", "queries": [],
                    "sourceChanges": {"main.tua": {"version": revision, "text": source}}})
            result = session(request)
            assert result["status"] == "checked", (name, result)
            assert not [item for item in result["diagnostics"] if item["severity"] == "error"], (name, result["diagnostics"])
            warnings = [item for item in result["diagnostics"] if item.get("code") == "TL5007"]
            graph_request = delta(revision, revision)
            graph_request.update({"entry": "main.tua", "queries": query("object-pool-graph")})
            graph = session(graph_request)
            assert graph["status"] == "checked" and not graph["metrics"]["checkedModules"], (name, graph)
            insights = graph["poolGraphs"]["main.tua"]["insights"]
            report[name] = {"warnings": warnings, "insights": insights, "checked": result["metrics"]["checkedModules"]}
            assert len(warnings) == len(insights) == int(warning), (name, warnings, insights)
            if warning:
                assert "spawned" in warnings[0]["message"] and warnings[0]["span"] == insights[0]["span"], (name, warnings)
            if revision > 1:
                assert "ordinary.luau" not in result["metrics"]["checkedModules"], result["metrics"]


def ecs_ownership(args, report):
    cases = {
        "matching": ECS_CLEANUP,
        "missingDestroy": ECS_CLEANUP.replace("    world:destroy(entity)\n", ""),
        "wrongPool": ECS_CLEANUP.replace("pool:release(item)", "foreign:release(item)"),
        "wrongComponent": ECS_CLEANUP.replace("{Effect}", "{Other}"),
        "wrongWorld": ECS_CLEANUP.replace("ECS.system(world", "ECS.system(otherWorld"),
        "wrongEntity": ECS_CLEANUP.replace("world:destroy(entity)", "world:destroy(900)"),
        "differentObject": ECS_CLEANUP.replace("pool:release(item)", "pool:release({ hp = 0 })"),
        "restored": ECS_CLEANUP,
    }
    definitions = args.definitions.read_text()
    with Session(args.library.resolve()) as session:
        for revision, (label, source) in enumerate(cases.items(), 1):
            if revision == 1:
                params = initial({"main.luau": source}, "main.luau", [], definitions=definitions)
                params["nativeDomains"] = ["ecs", "game", "love"]
            else:
                params = delta(revision, revision - 1)
                params.update({"entry": "main.luau", "queries": [],
                               "sourceChanges": {"main.luau": {"version": revision, "text": source}}})
            checked = session(params)
            assert checked["status"] == "checked", checked
            assert not [item for item in checked["diagnostics"] if item["severity"] == "error"], checked
            warnings = [item for item in checked["diagnostics"] if item.get("code") == "TL5007"]
            graph_request = delta(revision, revision)
            graph_request.update({"entry": "main.luau", "queries": query("object-pool-graph")})
            graph = session(graph_request)
            assert graph["status"] == "checked" and not graph["metrics"]["checkedModules"], graph
            insights = graph["poolGraphs"]["main.luau"]["insights"]
            report[label] = {"warnings": warnings, "insights": insights}
            assert len(warnings) == len(insights) == int(source != ECS_CLEANUP), (label, report[label])
            if warnings:
                assert "Effect" in warnings[0]["message"] and "acquired" in warnings[0]["message"], warnings


def run(command, cwd):
    result = subprocess.run(list(map(str, command)), text=True, capture_output=True, cwd=cwd, timeout=90)
    assert result.returncode == 0, result
    return {"stdout": result.stdout, "stderr": result.stderr}


def editor(args, report):
    tua = args.tua.resolve()
    root = args.out / "project"
    src = root / "src"
    src.mkdir(parents=True)
    (src / "assets").mkdir()
    shutil.copyfile(ROOT / "examples/features/src/assets/player.png", src / "assets/sprites.png")
    (root / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n')
    for filename, text in (("main.tua", MAIN), ("components.luau", PROVIDER), ("side.luau", SIDE), ("ordinary.tua", "return 1\n")):
        (src / filename).write_text(text)
    report["format"] = run([tua, "fmt"], root)
    report["format_check"] = run([tua, "fmt", "--check"], root)
    checked = report["cli_check"] = run([tua, "check"], root)
    assert (checked["stdout"] + checked["stderr"]).count("TL5007:") == 1, checked
    assert "Actor" in checked["stdout"] + checked["stderr"]
    text = (src / "main.tua").read_text()
    lsp = Client(tua, root, os.environ.copy())
    try:
        lsp.request("initialize", {"processId": os.getpid(), "rootUri": root.as_uri(),
            "workspaceFolders": [{"uri": root.as_uri(), "name": "game-graph"}], "capabilities": {}})
        lsp.notify("initialized", {})
        uri = (src / "main.tua").as_uri()
        lsp.notify("textDocument/didOpen", {"textDocument": {"uri": uri, "languageId": "tua", "version": 1, "text": text}})
        pool = report["lspPool"] = lsp.request("tua/objectPoolGraph", None)
        pool = pool["graph"]
        assert len(pool["pools"]) == 3 and len(pool["insights"]) == 1, pool
        assert pool["insights"][0]["uri"] == uri and "Actor" in pool["insights"][0]["message"]
        ecs = report["lspEcs"] = lsp.request("tua/ecsGraph", None)
        ecs = ecs["graph"]
        position = next(component for component in ecs["components"] if component["runtimeName"] == "Position")
        system = next(system for system in ecs["systems"] if system["name"] == "move")
        assert system["components"][0]["componentId"] == position["id"]
        assert [item["access"] for item in system["components"]] == ["readWrite", "read"]
        assert any(item["kind"] == "wideQueryAllocation" for item in ecs["insights"])
        overlay = "-- 🧪 changed\r\n" + text.replace("p:release(returned)", "-- no release").replace("\n", "\r\n")
        lsp.notify("textDocument/didChange", {"textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": overlay}]})
        changed = report["lspPoolOverlay"] = lsp.request("tua/objectPoolGraph", None)
        assert len(changed["graph"]["insights"]) == 2, changed
        assert (src / "main.tua").read_text() == text
    finally:
        lsp.close()
    assert (src / "main.tua").read_text() == text
    report["build"] = run([tua, "build"], root)
    if args.lua51 and args.luajit:
        runtime = root / "build"
        runner = runtime / "proof.lua"
        runner.write_text('''local pool = require("main")
local item = pool:acquire()
assert(pool:release(item))
assert(not pool:release(item))
assert(not pool:release({hp = 0}))
pool:clear()
assert(pool:capacity() == 0)
''')
        for key, vm in (("lua51", args.lua51), ("luajit", args.luajit)):
            report[key] = run([vm.resolve(), runner], runtime)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--tua", type=Path)
    parser.add_argument("--lua51", type=Path)
    parser.add_argument("--luajit", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=False)
    report = {"library": hashlib.sha256(args.library.read_bytes()).hexdigest()}
    native(args, report)
    report["collectionOwnership"] = {}
    collection_ownership(args, report["collectionOwnership"])
    report["ecsOwnership"] = {}
    ecs_ownership(args, report["ecsOwnership"])
    if args.tua:
        editor(args, report)
    result = args.out / "report.json"
    result.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual ObjectPool and ECS graph/ownership:", hashlib.sha256(result.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
