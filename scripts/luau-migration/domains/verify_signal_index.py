#!/usr/bin/env python3
"""M2 automatic Signal site indexing, upstream inference and cache controls."""

import argparse
import copy
import ctypes
import hashlib
import json
from pathlib import Path
import sys


HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "performance"))
from run import Engine
from verify_native import signals_request, text, signal_assertions, result_queries, request
from verify import query


def base_request():
    base = signals_request()
    base["domainProjection"] = "signals-index"
    base["metrics"] = True
    producer = text("signals", "emitters.luau")
    base["sources"]["emitters.luau"] = producer.replace(
        "amount: number): boolean", "amount: number)",
    )
    return base


def check_types(result, types):
    assert result["status"] == "checked", result
    assert not result["diagnostics"], result
    assert result["domainProjection"], result
    assert not result["domainProjectionStats"]["unqualifiedEvents"], result
    for name, expected in types.items():
        assert result_queries(result)[name]["type"] == expected, result
    assert all(
        not item.startswith("__TuaM1Domain")
        for result in result["queries"]
        for item in result["completions"]
    ), result


def indexed_request(source, queries):
    base = request("signals-index", {"main.tua": source}, "main.tua", queries=queries)
    base["metrics"] = True
    return base


def increment(base, module, authored):
    edited = copy.deepcopy(base)
    edited["revision"] += 1
    edited["sources"][module] = authored
    return edited


def call(engine, report, handle, phase, data):
    response = engine.call(handle, data, phase, [])
    report[phase] = response
    return response


def verify_incremental(engine):
    report = {}
    base = base_request()
    target = "emitters.luau"
    producer = base["sources"][target]
    authored_listener = base["sources"]["listeners.tua"]
    with engine.session() as handle:
        cold = call(engine, report, handle, "cold", base)
        signal_assertions(cold)
        assert cold["domainProjectionStats"]["nonliteralEvents"] == 1, cold
        assert cold["domainProjectionStats"]["syntheticEdges"] == 1, cold
        assert cold["domainProjectionStats"]["modulesScanned"] == 4, cold
        assert cold["metrics"]["checkedModules"] == [
            "buses.tua", "bridge.luau", "emitters.luau", "listeners.tua",
        ], cold
        assert cold["imports"] == {"bridge": "bridge.luau"}, cold

        warm_input = copy.deepcopy(base)
        warm_input["revision"] += 1
        warm = call(engine, report, handle, "warm", warm_input)
        signal_assertions(warm)
        assert not warm["metrics"]["projectionRecomputed"], warm
        assert not warm["metrics"]["checkedModules"], warm
        assert not warm["metrics"]["validatedModules"], warm

        edited = increment(warm_input, target, producer.replace("return self.hp <= 0", "return self.hp"))
        overlay = call(engine, report, handle, "method-overlay", edited)
        assert overlay["status"] == "checked", overlay
        assert result_queries(overlay)["dead"]["type"] == "number", overlay
        assert result_queries(overlay)["amount"]["type"] == "number", overlay
        assert result_queries(overlay)["reason"]["type"] == "string", overlay
        assert overlay["domainProjectionStats"]["scannedModules"] == [target], overlay
        assert overlay["domainProjectionStats"]["modulesReused"] == 3, overlay
        assert overlay["metrics"]["dirtyModules"] == [target], overlay
        assert overlay["metrics"]["checkedModules"] == [target, "listeners.tua"], overlay
        assert not overlay["metrics"]["frontendRebuilt"], overlay
        start = query(authored_listener, "start", "local isDead: boolean = dead", len("local isDead: boolean = "))
        end = query(authored_listener, "end", "local isDead: boolean = dead", len("local isDead: boolean = dead"))
        assert any(
            diagnostic["module"] == "listeners.tua"
            and diagnostic["span"] == {
                "start": [start["line"], start["column"]], "end": [end["line"], end["column"]],
            }
            and all(marker in diagnostic["message"] for marker in ("number", "boolean"))
            for diagnostic in overlay["diagnostics"]
        ), overlay
        restored = increment(edited, target, producer)
        signal_assertions(call(engine, report, handle, "restored", restored))

        # Ordinary edit to a connected module: rescan just that module, not
        # importers whose exported domain identity fingerprint is unchanged.
        bridge = restored["sources"]["bridge.luau"]
        comment = increment(restored, "bridge.luau", bridge + "-- ordinary comment\n")
        result = call(engine, report, handle, "bridge-comment", comment)
        signal_assertions(result)
        assert result["domainProjectionStats"]["scannedModules"] == ["bridge.luau"], result
        assert result["domainProjectionStats"]["modulesReused"] == 3, result
        # The alias export now exchanges two distinct underlying bus IDs.
        changed_bridge = bridge.replace(
            "return { nested = buses }",
            "return { nested = { game = buses.menu, menu = buses.game } }",
        )
        rebound = increment(comment, "bridge.luau", changed_bridge)
        result = call(engine, report, handle, "bridge-rebind", rebound)
        signal_assertions(result)
        assert set(result["domainProjectionStats"]["scannedModules"]) == {
            "bridge.luau", "emitters.luau", "listeners.tua",
        }, result
        assert result["domainProjectionStats"]["modulesReused"] == 1, result

        # Known typed declaration in another module constrains this inferred
        # ordinary table value. No per-emitter source type annotation needed.
        reverse = producer.replace(
            "return dead\n",
            'local player = { hp = 10, name = "Ada" }\n'
            'game:emit("player.hit", player, 4)\nreturn dead\n',
        )
        reverse_input = increment(rebound, target, reverse)
        signal_assertions(call(engine, report, handle, "reverse", reverse_input))
        wrong = reverse.replace("hp = 10", 'hp = "bad"')
        reverse_wrong = increment(reverse_input, target, wrong)
        result = call(engine, report, handle, "reverse-wrong", reverse_wrong)
        assert result["status"] == "checked", result
        assert any(
            diagnostic["module"] == target and "string" in diagnostic["message"]
            and "number" in diagnostic["message"]
            and diagnostic["span"]["start"][0] == query(wrong, "emit", 'game:emit("player.hit"')["line"]
            for diagnostic in result["diagnostics"]
        ), result
        conflict = reverse.replace(
            "return dead\n",
            'game:declare("player.hit", function(player: string, damage: number)\n'
            '  print(player, damage)\nend)\nreturn dead\n',
        )
        result = call(engine, report, handle, "explicit-conflict", increment(reverse_wrong, target, conflict))
        diagnostics = [item for item in result["diagnostics"] if item.get("code") == "TL5005"]
        assert {item["module"] for item in diagnostics} == {"listeners.tua", target}, result

        # Actual authored reverse require: checked TypePack contracts avoid
        # the synthetic cycle. Same upstream callback precision, no fake
        # import edge, then restore the original acyclic strategy.
        cycle = increment(reverse_wrong, target, producer.replace(
            "--!strict\n", '--!strict\nlocal listeners = require("./listeners")\n',
        ))
        cycle["revision"] += 2
        cycle["edges"].append({"from": target, "literal": "./listeners", "to": "listeners.tua"})
        captured = call(engine, report, handle, "nonliteral-cycle", cycle)
        signal_assertions(captured)
        assert captured["domainProjectionStats"]["capturedEvents"] == 1, captured
        assert captured["domainProjectionStats"]["syntheticEdges"] == 0, captured
        assert not captured["domainProjectionStats"]["unqualifiedEvents"], captured
        restored = copy.deepcopy(base)
        restored["revision"] = cycle["revision"] + 1
        signal_assertions(call(engine, report, handle, "cycle-restored", restored))
    return report


def verify_multiple(engine):
    report = {}
    base = base_request()
    source = base["sources"]["listeners.tua"]
    source = source.replace(
        "  local isDead: boolean = dead\n  local total: number = amount + 1\n  print(isDead, total)\n",
        "  print(dead, amount)\n",
    )
    base["sources"]["listeners.tua"] = source
    base["queries"] = [
        query(source, "dead", "print(dead, amount)", len("print(d")),
        query(source, "amount", "print(dead, amount)", len("print(dead, a")),
    ]
    producer = '''--!strict
local bridge = require("./bridge")
local game = bridge.nested.game
local dead = 2 > 1
local amount = 2 + 2
game:emit("changed", dead, amount)
return true
'''
    base["sources"]["second.luau"] = producer
    base["edges"].append({"from": "second.luau", "literal": "./bridge", "to": "bridge.luau"})
    with engine.session() as handle:
        result = call(engine, report, handle, "consistent", base)
        check_types(result, {"dead": "boolean", "amount": "number"})
        assert result["domainProjectionStats"]["syntheticEdges"] == 2, result
        wrong = increment(base, "second.luau", producer.replace("local dead = 2 > 1", 'local dead = "dead"'))
        result = call(engine, report, handle, "contradictory", wrong)
        # No typed declaration here: inconsistent inferred packs must not
        # reject either establishing emitter or pick one arbitrarily.
        check_types(result, {"dead": "unknown", "amount": "unknown"})
        assert not result["metrics"]["frontendRebuilt"], result
        assert result["domainProjectionStats"]["scannedModules"] == ["second.luau"], result
        restored = increment(wrong, "second.luau", producer)
        check_types(call(engine, report, handle, "restored", restored), {"dead": "boolean", "amount": "number"})
    return report


def verify_local(engine):
    report = {}
    source = '''--!strict
local events = signal()
local function makePlayer()
  return { hp = 10, name = "Ada" }
end
local player = makePlayer()
events:emit("hit", player)
events:on("hit", function(target)
  target.hp -= 1
  print(target.name)
end)
return true
'''
    listener = '''events:on("hit", function(target)
  target.hp -= 1
  print(target.name)
end)
'''
    for phase, authored in [
        ("after-producer", source),
        ("before-producer", source.replace(listener, "").replace("local player = makePlayer()\n", listener + "local player = makePlayer()\n")),
    ]:
        base = indexed_request(authored, [
            query(authored, "hp", "target.hp -= 1", len("target."), True),
            query(authored, "name", "target.name", len("target."), True),
        ])
        with engine.session() as handle:
            result = call(engine, report, handle, phase, base)
            check_types(result, {"hp": "number", "name": "string"})
            assert result["domainProjectionStats"]["syntheticEdges"] == 0, result
            assert result_queries(result)["hp"]["completions"] == {"hp": "number", "name": "string"}, result

    feature = (HERE.parents[2] / "examples/features/src/signals.tua").read_text()
    base = indexed_request(feature, [
        query(feature, "hp", "player.hp -= damage", len("player."), True),
    ])
    with engine.session() as handle:
        check_types(call(engine, report, handle, "actual-feature", base), {"hp": "number"})

    divergent = '''--!strict
local events = signal()
events:emit("changed", 1)
events:emit("changed", "one")
events:on("changed", function(value)
  print(value)
end)
return true
'''
    base = indexed_request(divergent, [
        query(divergent, "value", "print(value)", len("print(v")),
    ])
    with engine.session() as handle:
        result = call(engine, report, handle, "literal-conflict", base)
        check_types(result, {"value": "unknown"})
        assert len(result["domainProjectionStats"]["inferredConflicts"]) == 1, result

    # Reassigned aliases and shadowed factories are ordinary Luau values,
    # not additional evidence for the originally resolved event contract.
    shadow = '''--!strict
local make = signal
local events = make()
local other = signal()
local alias = events
alias = other
alias:emit("café", "other")
do
  local signal = function()
    return {
      emit = function(_self: unknown, _event: string, payload: string)
        return payload
      end,
    }
  end
  local custom = signal()
  local text: string = custom:emit("café", "shadow")
  print(text)
end
local function publish()
  events:emit("café", 4)
end
events:on("café", function(value)
  local count: number = value
  print(count)
end)
return true
'''
    base = indexed_request(shadow, [
        query(shadow, "value", "local count: number = value", len("local count: number = v")),
    ])
    with engine.session() as handle:
        result = call(engine, report, handle, "shadow-reassign-unicode", base)
        check_types(result, {"value": "number"})
        assert result["domainProjectionStats"]["buses"] == 2, result
        assert not result["domainProjectionStats"]["inferredConflicts"], result

    # An explicit schema breaks the need for a synthetic reverse edge. A
    # producer may legitimately require the module that declares/listens to
    # its event; this source graph must not be rejected as a domain cycle.
    emitter = '''--!strict
local events = require("./events")
local listener = require("./listener")
local function ready()
  return true
end
local value = ready()
events:emit("ready", value)
return listener
'''
    listener = '''--!strict
local events = require("./events")
events:declare("ready", function(value: boolean) end)
events:on("ready", function(value)
  local flag: boolean = value
  print(flag)
end)
return true
'''
    base = request("signals-index", {
        "events.tua": "--!strict\nreturn signal()\n",
        "listener.luau": listener,
        "emitter.tua": emitter,
    }, "emitter.tua", edges=[
        {"from": "listener.luau", "literal": "./events", "to": "events.tua"},
        {"from": "emitter.tua", "literal": "./events", "to": "events.tua"},
        {"from": "emitter.tua", "literal": "./listener", "to": "listener.luau"},
    ], queries=[
        query(emitter, "value", 'events:emit("ready", value)', len('events:emit("ready", v')),
    ])
    base["metrics"] = True
    with engine.session() as handle:
        result = call(engine, report, handle, "explicit-reverse-dependency", base)
        check_types(result, {"value": "boolean"})
        assert result["domainProjectionStats"]["syntheticEdges"] == 0, result
        assert not result["domainProjectionStats"]["unqualifiedEvents"], result
    return report


def verify_captured_contracts(engine):
    # Actual production projection, retained Frontend, checked native
    # TypePack capture and the exact original query/diagnostic coordinates.
    report = {}
    emitter = """--!strict
local events = require("./events")
local listener = require("./listener")

local function payload()
  return { hp = 7, name = "Ada" }, 4
end

local function send()
  events:emit("hit", payload())
end

return send
"""
    listener = """--!strict
local events = require("./events")
events:on("hit", function(player, amount)
  local total = player.hp + amount
  print(player.name, total)
end)
return true
"""
    req = request("signals-index", {
        "events.luau": "return signal()\n", "producer.tua": emitter,
        "listener.luau": listener, "unrelated.tua": "return 1\n",
    }, "listener.luau", edges=[
        {"from": "producer.tua", "literal": "./events", "to": "events.luau"},
        {"from": "producer.tua", "literal": "./listener", "to": "listener.luau"},
        {"from": "listener.luau", "literal": "./events", "to": "events.luau"},
    ], queries=[
        query(listener, "player", "player.hp + amount", 1),
        query(listener, "amount", "player.hp + amount", len("player.hp + a")),
        query(listener, "fields", "player.name, total", len("player."), True),
    ])
    req["metrics"] = True
    expected = {"player": "{ hp: number, name: string }", "amount": "number", "fields": "string"}
    with engine.session() as handle:
        cold = call(engine, report, handle, "captured-nested-reverse", req)
        check_types(cold, expected)
        assert cold["domainProjectionStats"]["capturedEvents"] == 1, cold
        assert cold["domainProjectionStats"]["syntheticEdges"] == 0, cold
        assert result_queries(cold)["fields"]["completions"] == {"hp": "number", "name": "string"}, cold
        warm = copy.deepcopy(req)
        warm["revision"] += 1
        refreshed = call(engine, report, handle, "captured-warm", warm)
        check_types(refreshed, expected)
        assert not refreshed["metrics"]["checkedModules"], refreshed
        bad = increment(warm, "producer.tua", emitter.replace("hp = 7", 'hp = "bad"'))
        overlay = call(engine, report, handle, "captured-overlay", bad)
        assert overlay["status"] == "checked", overlay
        assert result_queries(overlay)["player"]["type"] == "{ hp: string, name: string }", overlay
        begin = query(listener, "begin", "player.hp + amount")
        end = query(listener, "end", "player.hp + amount", len("player.hp + amount"))
        assert any(item["module"] == "listener.luau" and "Operator '+'" in item["message"] and
            item["span"] == {"start": [begin["line"], begin["column"]], "end": [end["line"], end["column"]]}
            for item in overlay["diagnostics"]), overlay
        assert set(overlay["metrics"]["checkedModules"]) == {"producer.tua", "listener.luau"}, overlay
        assert not overlay["metrics"]["frontendRebuilt"], overlay
        restored = increment(bad, "producer.tua", emitter)
        check_types(call(engine, report, handle, "captured-restored", restored), expected)
        isolated = increment(restored, "unrelated.tua", "return 2\n")
        unrelated = call(engine, report, handle, "captured-unrelated", isolated)
        check_types(unrelated, expected)
        assert not unrelated["metrics"]["checkedModules"], unrelated

    variants = {
        "finite-heterogeneous": ("""local events = signal()
local function payload()
  return { hp = 7 }, 5, "Ada"
end
events:emit("hit", payload())
events:on("hit", function(...)
  local player, amount, name = ...
  print(player.hp, amount, name)
end)
""", "print(player.hp, amount, name)", {"player": "{ hp: number }", "amount": "number", "name": "string"}),
        "fixed-variadic": ("""local events = signal()
local function send(...: number)
  events:emit("numbers", ...)
end
events:on("numbers", function(first, second)
  print(first, second)
end)
""", "print(first, second)", {"first": "number", "second": "number"}),
        "uniform-variadic": ("""local events = signal()
local function send(...: number)
  events:emit("numbers", "tag", ...)
end
events:on("numbers", function(tag, ...)
  local first = ...
  print(tag, first)
end)
""", "print(tag, first)", {"tag": "string", "first": "number"}),
        "explicit-vararg": ("""local events = signal()
events:declare("hit", function(player: { hp: number }, amount: number) end)
events:on("hit", function(...)
  local player, amount = ...
  print(player.hp, amount)
end)
""", "print(player.hp, amount)", {"player": "{ hp: number }", "amount": "number"}),
        "declare-context": ("""local events = signal()
local function payload()
  return 5, "Ada"
end
events:emit("hit", payload())
events:declare("hit", function(amount, name)
  print(amount, name)
end)
""", "print(amount, name)", {"amount": "number", "name": "string"}),
        "off-context": ("""local events = signal()
local function payload()
  return 5, "Ada"
end
events:emit("hit", payload())
events:off("hit", function(amount, name)
  print(amount, name)
end)
""", "print(amount, name)", {"amount": "number", "name": "string"}),
        "listeners-result": ("""local events = signal()
local function payload()
  return 5, "Ada"
end
events:emit("hit", payload())
local listeners = events:listeners("hit")
local callback = listeners[1]
callback(5, "Ada")
""", 'callback(5, "Ada")', {"callback": "(number, string) -> ()"}),
    }
    for label, (authored, marker, expected) in variants.items():
        qs = [query(authored, name, marker, marker.index(name) + 1) for name in expected]
        req = indexed_request(authored, qs)
        with engine.session() as handle:
            result = call(engine, report, handle, label, req)
            check_types(result, expected)
            assert result["domainProjectionStats"]["syntheticEdges"] == 0, result
            req["revision"] += 1
            warm = call(engine, report, handle, label + "-warm", req)
            check_types(warm, expected)
            assert not warm["metrics"]["checkedModules"], warm

    # Exact callback result and off/listeners negatives, no duplicate
    # diagnostic from trusted validation plus ordinary overload handling.
    authored = """local events = signal()
local function payload()
  return 5, "Ada"
end
events:emit("hit", payload())
local handler = events:on("hit", function(amount, name)
  print(amount, name)
end)
handler("bad", 6)
local wrong = function(amount: string, name: number) end
events:off("hit", wrong)
local callbacks = events:listeners("hit")
callbacks[1]("bad", 6)
"""
    req = indexed_request(authored, [query(authored, "handler", 'handler("bad"', 1)])
    with engine.session() as handle:
        result = call(engine, report, handle, "captured-invalid-handlers", req)
        assert result["status"] == "checked", result
        assert result_queries(result)["handler"]["type"] == "(number, string) -> ()", result
        errors = result["diagnostics"]
        assert len(errors) == 5, result
        assert len({(item["message"], json.dumps(item["span"])) for item in errors}) == 5, result

    # Authored vararg site on the same UTF-8 line as the failing operator.
    authored = 'local events = signal()\nlocal function payload()\n  return 5, "Ada"\nend\n' + \
        'events:emit("💙", payload())\n' + \
        'events:on("💙", function(...) local amount, name = ...; print(amount, name + 1) end)\n'
    req = indexed_request(authored, [query(authored, "name", "name + 1", 1)])
    with engine.session() as handle:
        result = call(engine, report, handle, "utf8-exact-vararg-span", req)
        assert result["status"] == "checked", result
        assert result_queries(result)["name"]["type"] == "string", result
        begin = query(authored, "begin", "name + 1")
        end = query(authored, "end", "name + 1", len("name + 1"))
        assert any(item["span"] == {"start": [begin["line"], begin["column"]], "end": [end["line"], end["column"]]}
            and "Operator '+'" in item["message"] for item in result["diagnostics"]), result

    cycle = """local events = signal()
events:emit("start", 1)
events:on("start", function(value)
  events:emit("next", value)
end)
events:on("next", function(value)
  events:emit("start", value)
  print(value)
end)
"""
    req = indexed_request(cycle, [query(cycle, "value", "print(value)", len("print(v"))])
    with engine.session() as handle:
        result = call(engine, report, handle, "seed-cycle", req)
        check_types(result, {"value": "number"})
        warm = copy.deepcopy(req)
        warm["revision"] += 1
        result = call(engine, report, handle, "seed-cycle-warm", warm)
        check_types(result, {"value": "number"})
        assert not result["metrics"]["checkedModules"], result
        removed = increment(warm, "main.tua", cycle.replace('events:emit("start", 1)', "-- seed removed"))
        result = call(engine, report, handle, "seed-cycle-removed", removed)
        assert result["status"] == "domain-unqualified" and not result["queries"], result
        assert len(result["domainProjectionStats"]["unqualifiedEvents"]) == 2, result
        # Restore with a different seed, not a stale numeric contract.
        string_seed = increment(removed, "main.tua", cycle.replace('events:emit("start", 1)', 'events:emit("start", "Ada")'))
        check_types(call(engine, report, handle, "seed-cycle-string-restored", string_seed), {"value": "string"})
        restored = increment(string_seed, "main.tua", cycle)
        check_types(call(engine, report, handle, "seed-cycle-number-restored", restored), {"value": "number"})
    # A body annotation can produce an ordinary inferred structural shape
    # before its incoming Signal contract exists. Do not mistake that
    # provisional callback inference for a conflicting establishing emitter
    # against the actual imported record seed.
    actor = "--!strict\nexport type Actor = { hp: number }\nlocal actor: Actor = { hp = 1 }\nreturn actor\n"
    seeded = """local actor = require("./actor")
local bus = signal()
bus:emit("start", actor)
bus:on("start", function(payload)
  bus:emit("next", payload)
end)
bus:on("next", function(payload)
  bus:emit("start", payload)
  local observed: number = payload.hp
  print(observed)
end)
"""
    req = request("signals-index", {"actor.luau": actor, "main.tua": seeded}, "main.tua",
        edges=[{"from": "main.tua", "literal": "./actor", "to": "actor.luau"}],
        queries=[query(seeded, "payload", "payload.hp", 1),
            query(seeded, "hp", "payload.hp", len("payload."), True)])
    req["metrics"] = True
    with engine.session() as handle:
        cold = call(engine, report, handle, "seeded-imported-actor", req)
        check_types(cold, {"payload": "Actor", "hp": "number"})
        assert result_queries(cold)["hp"]["completions"]["hp"] == "number", cold
        warm = copy.deepcopy(req)
        warm["revision"] += 1
        result = call(engine, report, handle, "seeded-imported-actor-warm", warm)
        check_types(result, {"payload": "Actor", "hp": "number"})
        assert not result["metrics"]["checkedModules"], result
        changed = increment(warm, "actor.luau", actor.replace("hp: number", "hp: string").replace("hp = 1", 'hp = "bad"'))
        result = call(engine, report, handle, "seeded-imported-actor-overlay", changed)
        assert result["status"] == "checked", result
        assert result_queries(result)["hp"]["type"] == "string", result
        assert any("string" in item["message"] and "number" in item["message"] for item in result["diagnostics"]), result
        restored = increment(changed, "actor.luau", actor)
        check_types(call(engine, report, handle, "seeded-imported-actor-restored", restored), {"payload": "Actor", "hp": "number"})
        removed = increment(restored, "main.tua", seeded.replace('bus:emit("start", actor)', "-- seed removed"))
        result = call(engine, report, handle, "seeded-imported-actor-removed", removed)
        assert result["status"] == "domain-unqualified" and not result["queries"], result
        restored_seed = increment(removed, "main.tua", seeded)
        check_types(call(engine, report, handle, "seeded-imported-actor-seed-restored", restored_seed), {"payload": "Actor", "hp": "number"})
    return report


def verify_v2(library):
    # The production ABI owns authored deltas, never synthetic edges.
    engine = Engine(library, False)
    lib = ctypes.CDLL(str(library.resolve()))
    engine.analyze = Engine.bind(
        lib, "tua_luau_session_apply",
        [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p], ctypes.c_void_p,
    )
    base = base_request()
    request = {
        "version": 2, "revision": 1, "baseRevision": None,
        "entry": base["entry"], "queries": base["queries"],
        "sourceChanges": {
            module: {"version": 1, "text": source} for module, source in base["sources"].items()
        },
        "removedSources": [], "edgeChanges": base["edges"],
        "definitions": "declare function signal(): {}\n",
        "strictness": "strict", "moduleStrictness": {},
        "domainProjection": "signals-index", "nativeDomains": [],
    }
    report = {}
    with engine.session() as handle:
        result = call(engine, report, handle, "initial", request)
        signal_assertions(result)
        assert set(result["imports"]) == {"bridge"}, result
        assert {item["name"] for item in result["importBindings"]} == {"bridge"}, result
        assert not any(item["namespace"].startswith("__TuaM1Domain") for item in result["typeUses"]), result
        assert not any(item["name"].startswith("__TuaM1Domain") for item in result["globalUses"]), result
        # The synthetic require uses an ordinary spelling, not a reserved
        # generated name. Its inserted occurrence must also stay private.
        assert len([item for item in result["globalUses"] if item["name"] == "require"]) == 1, result
        for field in ("globalUses", "valueUses", "typeUses"):
            assert all(item["use"]["start"] != item["use"]["end"] for item in result[field]), result[field]
        # Entry switch without author source change proves that projection
        # retained the actual built-in constructor occurrence, required for
        # later runtime helper materialization and lexical shadowing checks.
        buses = {
            "version": 2, "revision": 2, "baseRevision": 1,
            "entry": "buses.tua", "queries": [], "sourceChanges": {},
            "removedSources": [], "edgeChanges": [],
        }
        result = call(engine, report, handle, "constructor-uses", buses)
        assert result["status"] == "checked", result
        assert not result["diagnostics"], result
        uses = [use for use in result["globalUses"] if use["name"] == "signal"]
        assert len(uses) == 2, result
        source = base["sources"]["buses.tua"]
        for use in uses:
            line, col = use["use"]["start"]
            assert source.splitlines()[line][col:col+6] == "signal", use
    # Dynamic contracts through the same v2 production source-delta
    # boundary, including generated private pack identity filtering.
    authored = """local events = signal()
local function payload()
  return { hp = 7 }, 5, "Ada"
end
events:emit("hit", payload())
events:on("hit", function(...)
  local player, amount, name = ...
  print(player.hp, amount, name)
end)
"""
    initial = {
        "version": 2, "revision": 1, "baseRevision": None, "entry": "main.tua",
        "queries": [
            query(authored, "player", "player.hp, amount, name", 1),
            query(authored, "amount", "player.hp, amount, name", len("player.hp, a")),
        ],
        "sourceChanges": {"main.tua": {"version": 1, "text": authored}},
        "removedSources": [], "edgeChanges": [],
        "definitions": "declare function signal(): {}\n", "strictness": "strict",
        "moduleStrictness": {}, "domainProjection": "signals-index", "nativeDomains": [],
    }
    with engine.session() as handle:
        result = call(engine, report, handle, "captured-v2", initial)
        check_types(result, {"player": "{ hp: number }", "amount": "number"})
        assert result["domainProjectionStats"]["capturedEvents"] == 1, result
        assert result["domainProjectionStats"]["syntheticEdges"] == 0, result
        for field in ("globalUses", "valueUses", "typeUses"):
            assert all(item["use"]["start"] != item["use"]["end"] for item in result[field]), result
            assert not any("__TuaM1Domain" in json.dumps(item) for item in result[field]), result
        changed = authored.replace("hp = 7", 'hp = "bad"')
        update = {"version": 2, "revision": 2, "baseRevision": 1, "entry": "main.tua",
            "queries": initial["queries"], "sourceChanges": {"main.tua": {"version": 2, "text": changed}},
            "removedSources": [], "edgeChanges": []}
        result = call(engine, report, handle, "captured-v2-edit", update)
        check_types(result, {"player": "{ hp: string }", "amount": "number"})
        assert not result["metrics"]["frontendRebuilt"], result
    return report


def verify_explicit_contracts(library):
    """Actual v2 explicit schema ownership, context, arity and edit controls."""
    engine = Engine(library, False)
    lib = ctypes.CDLL(str(library.resolve()))
    engine.analyze = Engine.bind(
        lib, "tua_luau_session_apply",
        [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p], ctypes.c_void_p,
    )
    report = {}

    def initial(source, queries=(), modules=None, edges=()):
        return {
            "version": 2, "revision": 1, "baseRevision": None, "entry": "main.tua",
            "queries": list(queries),
            "sourceChanges": {name: {"version": 1, "text": authored}
                              for name, authored in {"main.tua": source, **(modules or {})}.items()},
            "removedSources": [], "edgeChanges": [
                {"from": origin, "literal": literal, "to": target} for origin, literal, target in edges
            ],
            "definitions": "declare function signal(): {}\n", "strictness": "strict",
            "moduleStrictness": {}, "domainProjection": "signals-index", "nativeDomains": [],
        }

    def delta(previous, source_changes=None):
        revision = previous["revision"] + 1
        return {"version": 2, "revision": revision, "baseRevision": revision - 1,
                "entry": previous["entry"], "queries": previous["queries"],
                "sourceChanges": {name: {"version": revision, "text": authored}
                                  for name, authored in (source_changes or {}).items()},
                "removedSources": [], "edgeChanges": []}

    main = """local bus = require("bus")
bus:on("hit", function(payload, run)
  print(payload.value, run(payload.value))
end)
bus:emit("hit", { value = 1 }, function(n)
  return tostring(n)
end)
"""
    declaration = """local bus = require("bus")
local Types = require("types")
bus:declare("hit", function(payload: Types.Box<number>, run: (number) -> string)
  print(payload.value, run(payload.value))
end)
"""
    types = "export type Box<T> = { value: T }\nreturn true\n"
    queries = [query(main, "payload", "print(payload.value", len("print(")),
               query(main, "value", "print(payload.value", len("print(payload."), complete=True),
               query(main, "run", "run(payload.value))", 0),
               query(main, "emitter", "tostring(n)", len("tostring("))]
    base = initial(main, queries, {"bus.luau": "return signal()\n", "types.luau": types,
                                  "declaration.tua": declaration, "other.tua": "return 1\n"},
                   [("main.tua", "bus", "bus.luau"), ("declaration.tua", "bus", "bus.luau"),
                    ("declaration.tua", "types", "types.luau")])
    expected = {"payload": "Box<number>", "value": "number", "run": "(number) -> string", "emitter": "number"}
    with engine.session() as handle:
        cold = call(engine, report, handle, "explicit-imported", base)
        check_types(cold, expected)
        assert "value" in result_queries(cold)["value"]["completions"], cold
        assert cold["domainProjectionStats"]["syntheticEdges"] == 0, cold
        warm = delta(base)
        result = call(engine, report, handle, "explicit-warm", warm)
        check_types(result, expected)
        assert not result["metrics"]["checkedModules"], result
        wrong = delta(warm, {"main.tua": main.replace("value = 1", 'value = "bad"')})
        result = call(engine, report, handle, "explicit-wrong-emit", wrong)
        assert result["status"] == "checked", result
        assert any("Type pack" in d["message"] and d["module"] == "main.tua" and d["span"]["start"] == [4, 0]
                   for d in result["diagnostics"]), result
        restore = delta(wrong, {"main.tua": main})
        check_types(call(engine, report, handle, "explicit-restored-emit", restore), expected)
        changed = delta(restore, {"types.luau": types.replace("value: T", "value: string")})
        result = call(engine, report, handle, "explicit-type-overlay", changed)
        assert result["status"] == "checked" and result_queries(result)["value"]["type"] == "string", result
        assert result["diagnostics"] and not result["metrics"]["frontendRebuilt"], result
        restored = delta(changed, {"types.luau": types})
        check_types(call(engine, report, handle, "explicit-restored-type", restored), expected)
        unrelated = delta(restored, {"other.tua": "return 2\n"})
        result = call(engine, report, handle, "explicit-unrelated", unrelated)
        check_types(result, expected)
        assert not result["metrics"]["checkedModules"], result
        for field in ("globalUses", "valueUses", "typeUses"):
            assert not any("__TuaM1Domain" in json.dumps(item) for item in result[field]), result

    variants = {
        "explicit-varargs": ("""local bus = signal()
bus:declare("hit", function(prefix: string, ...: number)
  print(prefix, ...)
end)
bus:on("hit", function(prefix, ...)
  local first = ...
  print(prefix, first)
end)
bus:emit("hit", "str")
bus:emit("hit", "str", 1, 2, 3)
""", [("prefix", "print(prefix, first)", len("print(")), ("first", "print(prefix, first)", len("print(prefix, "))],
            {"prefix": "string", "first": "number"}),
        "explicit-partial": ("""local bus = signal()
bus:on("hit", function(value: number, label)
  print(value, label)
end)
bus:emit("hit", 2, "label")
""", [("label", "print(value, label)", len("print(value, "))], {"label": "string"}),
        "explicit-optional": ("""local bus = signal()
bus:declare("hit", function(fn: ((number) -> string)?) end)
bus:emit("hit")
bus:emit("hit", nil)
bus:emit("hit", function(n)
  return tostring(n)
end)
""", [("n", "tostring(n)", len("tostring("))], {"n": "number"}),
        "explicit-without-emitter": ("""local bus = signal()
bus:declare("hit", function(fn: (number) -> string) end)
bus:on("hit", function(fn)
  print(fn(1))
end)
""", [("fn", "print(fn(1))", len("print("))], {"fn": "(number) -> string"}),
    }
    for name, (source, positions, expected) in variants.items():
        base = initial(source, [query(source, *position) for position in positions])
        with engine.session() as handle:
            check_types(call(engine, report, handle, name, base), expected)
            result = call(engine, report, handle, name + "-warm", delta(base))
            check_types(result, expected)
            assert not result["metrics"]["checkedModules"], result

    conflict = """local Types = require("types")
local bus = signal()
bus:declare("hit", function(payload: Types.Box<number>) end)
bus:on("hit", function(payload: Types.Box<string>) end)
bus:on("hit", function(payload)
  print(payload)
end)
"""
    base = initial(conflict, modules={"types.luau": types}, edges=[("main.tua", "types", "types.luau")])
    with engine.session() as handle:
        result = call(engine, report, handle, "explicit-conflict", base)
        assert result["status"] == "checked", result
        conflicts = [item for item in result["diagnostics"] if item.get("code") == "TL5005"]
        assert {tuple(item["span"]["start"]) for item in conflicts} == {(2, 12), (3, 7)}, result
        assert len(result["diagnostics"]) == 2, result
    wrong = """local bus = signal()
bus:declare("hit", function(prefix: string, ...: number) end)
bus:emit("hit", "str", 1, "bad")
bus:emit("hit")
"""
    with engine.session() as handle:
        result = call(engine, report, handle, "explicit-wrong-variadics", initial(wrong))
        assert result["status"] == "checked", result
        assert len(result["diagnostics"]) == 2, result
        assert any("Type pack" in item["message"] for item in result["diagnostics"]), result
        assert any("Argument count mismatch" in item["message"] for item in result["diagnostics"]), result
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    engine = Engine(args.library, False)
    report = {
        "incremental": verify_incremental(engine),
        "multiple": verify_multiple(engine),
        "local": verify_local(engine),
        "capturedContracts": verify_captured_contracts(engine),
        "v2": verify_v2(args.library),
        "explicitContracts": verify_explicit_contracts(args.library),
    }
    evidence = args.out / "signal-index-report.json"
    evidence.write_text(json.dumps(report, indent=2) + "\n")
    print("Automatic resolved Signal index, upstream payload contracts, incremental cache and v2 authored facts passed")
    for path in (args.library, evidence):
        print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}")


if __name__ == "__main__":
    main()
