#!/usr/bin/env python3
"""Actual retained v2 Signal editor/graph source identity and freshness."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial


MAIN = '''local bus = require("bus")
bus:on("hit💥", function(actor, amount)
    print(actor.hp, amount)
end)
bus:has("hit💥")
local other = signal()
other:emit("hit💥", false)
other:register("hit💥", function(flag)
    print(flag)
end)
'''
PRODUCER = '''local bus = require("bus")
local actor = { hp = 12 }
bus:emit("hit💥", actor, 4)
bus:emit("player.move", "left")
'''
SCHEMA = '''local bus = require("bus")
bus:declare("typed", function(value: number) end)
bus:emit("typed", 1)
'''
GRAPH = {"id": "graph", "line": 0, "column": 0, "complete": False, "operation": "signal-graph"}


def checked(result):
    assert result["status"] == "checked", result
    return result


def graph(result):
    checked(result)
    assert all("__TuaM1Domain" not in json.dumps(event) for event in result["signalEvents"]), result
    return {(event["busModule"], event["name"]): event for event in result["signalEvents"]}


def source_slice(sources, call, field):
    span = call[field]
    lines = sources[call["module"]].encode().splitlines()
    start, end = span["start"], span["end"]
    assert start[0] == end[0], span
    return lines[start[0]][start[1]:end[1]]


def verify(library):
    sources = {"main.tua": MAIN, "bus.luau": "return signal()\n", "producer.luau": PRODUCER,
               "schema.tua": SCHEMA, "disconnected.tua": 'local d = signal()\nd:emit("other.event", true)\n'}
    edges = [{"from": module, "literal": "bus", "to": "bus.luau"}
             for module in ("main.tua", "producer.luau", "schema.tua")]
    report = {}
    # A signals-enabled target without any actual Signal constructor has
    # no projected source bytes. Ordinary queries must keep their authored
    # coordinates, including upstream incomplete recovery.
    ordinary = "local value = { hp = 4 }\nprint(value.hp)\n"
    with Session(library) as session:
        request = initial({"main.tua": ordinary}, "main.tua", [
            {"id": "hp", "line": 1, "column": 13, "complete": False}],
            definitions="declare function signal(): {}\n", projection="signals-index")
        result = report["rootFree"] = checked(session(request))
        assert result["queries"][0]["type"] == "number" and "signalEvents" not in result, result
        recovery = delta(2, 1)
        recovery.update({"entry": "main.tua", "sourceChanges": {"main.tua": {"version": 2, "text": ordinary + 'print("partial'}},
            "allowIncomplete": True, "queries": [{"id": "hp", "line": 1, "column": 13, "complete": False}]})
        result = report["rootFreeRecovery"] = checked(session(recovery))
        assert result["queries"][0]["type"] == "number" and "signalEvents" not in result, result
    with Session(library) as session:
        request = initial(sources, "main.tua", [], definitions="declare function signal(): {}\n",
                          projection="signals-index", edges=edges)
        result = report["ordinary"] = checked(session(request))
        assert "signalEvents" not in result and "disconnected.tua" not in result["metrics"]["checkedModules"], result
        assert not result["diagnostics"] and result["domainProjectionStats"]["syntheticEdges"] == 0, result
        assert result["domainProjectionStats"]["capturedEvents"] == 1, result
        positional = delta(1, 1)
        positional.update({"entry": "main.tua", "queries": [{"id": "name", "line": 4, "column": 10, "complete": False}], "allowIncomplete": True})
        name = report["positional"] = checked(session(positional))
        assert set(name["metrics"]["editorSignalModules"]) == {"main.tua", "producer.luau"}, name
        assert "disconnected.tua" not in name["metrics"]["checkedModules"], name
        assert graph(name)[("bus.luau", "hit💥")]["resolvedPayload"][0]["type"] == "{ hp: number }", name
        explicit = delta(1, 1)
        explicit.update({"entry": "main.tua", "queries": [GRAPH], "allowIncomplete": True})
        cold = report["graph"] = checked(session(explicit))
        events = graph(cold)
        assert not cold["diagnostics"] and len(events) == 5, cold
        shared = events[("bus.luau", "hit💥")]
        assert shared["resolvedPayload"] == [{"name": "actor", "type": "{ hp: number }", "insertType": "{ hp: number }"},
                                             {"name": "amount", "type": "number", "insertType": "number"}], shared
        assert {call["method"] for call in shared["calls"]} == {"on", "has", "emit"}, shared
        assert {call["method"] for call in events[("main.tua", "hit💥")]["calls"]} == {"emit", "register"}, events
        assert all(source_slice(sources, call, "nameSpan").decode() == event["name"]
                   for event in events.values() for call in event["calls"]), events
        assert {"disconnected.tua", "schema.tua"} <= set(cold["metrics"]["checkedModules"]), cold
        warm = report["warm"] = checked(session(explicit))
        assert graph(warm) == events and not warm["metrics"]["checkedModules"], warm
        change = delta(2, 1)
        change["sourceChanges"] = {"producer.luau": {"version": 10, "text": PRODUCER.replace("hp = 12", 'hp = "bad"')}}
        change.update({"entry": "main.tua", "queries": [GRAPH], "allowIncomplete": True})
        edited = report["overlay"] = checked(session(change))
        assert graph(edited)[("bus.luau", "hit💥")]["resolvedPayload"][0]["type"] == "{ hp: string }", edited
        assert set(edited["metrics"]["checkedModules"]) == {"producer.luau", "main.tua"}, edited
        restore = delta(3, 2)
        restore["sourceChanges"] = {"producer.luau": {"version": 11, "text": PRODUCER}}
        restore.update({"entry": "main.tua", "queries": [GRAPH], "allowIncomplete": True})
        report["restore"] = checked(session(restore))
        assert graph(report["restore"]) == events
        incomplete = MAIN + 'bus:on("pla'
        row = delta(4, 3)
        row["sourceChanges"] = {"main.tua": {"version": 12, "text": incomplete}}
        row.update({"entry": "main.tua", "allowIncomplete": True,
                    "queries": [{"id": "partial", "line": len(MAIN.splitlines()), "column": len('bus:on("pla'), "complete": True}]})
        partial = report["partial"] = checked(session(row))
        assert partial["signalSlots"] == [{"busId": shared["busId"], "module": "main.tua", "prefix": "pla",
            "span": {"start": [len(MAIN.splitlines()), 8], "end": [len(MAIN.splitlines()), 11]}}], partial
        assert "pla" not in {event["name"] for event in partial["signalEvents"]}, partial
        assert set(partial["metrics"]["checkedModules"]) == {"main.tua"}, partial

    # Same ordinary one-value module return remains eligible for the
    # inexpensive existing acyclic projection; returnless variants above
    # use the retained exact checked pack instead.
    valid_module_sources = {**sources, "producer.luau": PRODUCER + "return true\n"}
    with Session(library) as session:
        result = report["moduleReturn"] = checked(session(initial(valid_module_sources, "main.tua", [GRAPH],
            definitions="declare function signal(): {}\n", projection="signals-index", edges=edges)))
        assert not result["diagnostics"] and result["domainProjectionStats"]["syntheticEdges"] == 1, result
        assert graph(result)[("bus.luau", "hit💥")]["resolvedPayload"][0]["type"] == "{ hp: number }", result

    shorthand = '''local bus = signal()
bus:declare("hit", function(value: number) end)
bus:emit "hit"
bus:emit [[ping]]
bus:on("ping", function() end)
bus:has "hit"
'''
    with Session(library) as session:
        request = initial({"main.tua": shorthand}, "main.tua", [GRAPH],
                          definitions="declare function signal(): {}\n", projection="signals-index")
        result = report["shorthand"] = checked(session(request))
        events = graph(result)
        assert events[("main.tua", "ping")]["resolvedPayload"] == [], result
        assert any("Argument count mismatch" in diagnostic["message"] and diagnostic["span"] == {
            "start": [2, 4], "end": [2, 8]} for diagnostic in result["diagnostics"]), result
    # Closed checked packs and conflicting explicit schemas use the same
    # graph presentation, without a private generated alias or guessed type.
    captured = """local bus = signal()
type Box<T> = { value: T }
bus:declare("typed💥", function(payload: Box<number>, run: (number) -> string) end)
bus:on("typed💥", function(payload, run)
    print(payload.value, run(3))
end)
local function payload()
    return { hp = 3 }, 4, "Ada"
end
local function send()
    bus:emit("tail", payload())
end
bus:on("tail", function(...)
    local player, amount, name = ...
    print(player.hp, amount, name)
end)
bus:onPattern("player.*", function(value: number)
    print(value)
end)
"""
    with Session(library) as session:
        result = report["captured"] = checked(session(initial({"main.tua": captured}, "main.tua", [GRAPH],
            definitions="declare function signal(): {}\n", projection="signals-index")))
        events = graph(result)
        assert set(name for _, name in events) == {"typed💥", "tail"}, result
        assert events[("main.tua", "typed💥")]["resolvedPayload"] == [
            {"name": "payload", "type": "Box<number>", "insertType": "{ value: number }"}, {"name": "run", "type": "(number) -> string", "insertType": "(number) -> string"}], result
        assert [item["type"] for item in events[("main.tua", "tail")]["resolvedPayload"]] == ["{ hp: number }", "number", "string"], result
        assert all(source_slice({"main.tua": captured}, call, "nameSpan").decode() == event["name"]
            for event in events.values() for call in event["calls"]), result
    conflict = """local bus = signal()
bus:declare("hit", function(value: number) end)
bus:on("hit", function(value: string) end)
bus:emit("hit", 1)
"""
    with Session(library) as session:
        result = report["conflict"] = checked(session(initial({"main.tua": conflict}, "main.tua", [GRAPH],
            definitions="declare function signal(): {}\n", projection="signals-index")))
        event = graph(result)[("main.tua", "hit")]
        assert event["schemaConflict"] and event["resolvedPayload"] is None and len(event["calls"]) == 3, result
        assert len([item for item in result["diagnostics"] if item.get("code") == "TL5005"]) == 2, result
    return report


def signatures(library):
    source = """local bus = signal()
type Box<T> = { value: T }
bus:declare("hit", function(payload: Box<number>, run: (number) -> string) end)
bus:emit("hit", { value = 1 }, function(n)
    return tostring(n)
end)
bus:declare("tail", function(prefix: string, ...: number) end)
bus:emit("tail", "first", 1, 2)
"""
    queries = [{"id": "captured", "line": 3, "column": 16, "complete": False, "operation": "signature"},
        {"id": "tail", "line": 7, "column": 28, "complete": False, "operation": "signature"}]
    report = {}
    with Session(library) as session:
        result = report["captured"] = checked(session(initial({"main.tua": source}, "main.tua", queries,
            definitions="declare function signal(): {}\n", projection="signals-index")))
        assert not result["diagnostics"], result
        captured, tail = [query["details"] for query in result["queries"]]
        assert captured["signatures"][0]["label"] == '("hit", Box<number>, (number) -> string) -> ()', result
        assert captured["activeParameter"] == 1, result
        assert tail["signatures"][0]["label"] == '("tail", string, ...number) -> ()' and tail["activeParameter"] == 2, result
    static = """local bus = signal()
local actor = { hp = 3 }
bus:emit("hit", actor, 4)
bus:on("hit", function(payload, amount)
    print(payload.hp, amount)
end)
return true
"""
    with Session(library) as session:
        result = report["projected"] = checked(session(initial({"main.tua": static}, "main.tua", [
            {"id": "public", "line": 2, "column": 17, "complete": False, "operation": "signature"}],
            definitions="declare function signal(): {}\n", projection="signals-index")))
        query = result["queries"][0]
        assert "__TuaM1Domain" not in json.dumps(query) and query["type"] == "{ hp: number }", result
        assert query["details"]["signatures"][0]["parameters"][1]["label"] == "{ hp: number }", result
    return report


def diagnostic_labels(library):
    local = """local bus = signal()
local actor = { hp = 3 }
bus:emit("hit", actor, 4)
bus:on("hit", function(payload, amount)
    local wrong: { hp: string } = payload
    print(wrong, amount)
end)
return true
"""
    producer = """local bus = require("bus")
local actor = { hp = 3 }
bus:emit("hit", actor, 4)
return true
"""
    listener = """local bus = require("bus")
bus:on("hit", function(payload, amount)
    local wrong: { hp: string } = payload
    print(wrong, amount)
end)
"""
    variants = [("local", {"main.tua": local}, [], 4),
        ("imported", {"main.tua": listener, "producer.luau": producer, "bus.luau": "return signal()\n"},
            [{"from": module, "literal": "bus", "to": "bus.luau"} for module in ("main.tua", "producer.luau")], 2)]
    report = {}
    for name, sources, edges, line in variants:
        with Session(library) as session:
            result = report[name] = checked(session(initial(sources, "main.tua", [], edges=edges,
                definitions="declare function signal(): {}\n", projection="signals-index")))
            assert len(result["diagnostics"]) == 1, result
            diagnostic = result["diagnostics"][0]
            assert diagnostic["span"] == {"start": [line, 34], "end": [line, 41]}, diagnostic
            assert ("__TuaM1Domain" not in diagnostic["message"] and "{ hp: number }" in diagnostic["message"] and
                "{ hp: string }" in diagnostic["message"] and "accessing `hp`" in diagnostic["message"]), diagnostic
    return report


def root_free_game_domains(library, definitions):
    """The real generated full host catalog, not mock declarations."""
    fixtures = [
        ("behavior_tree", "basic.luau", "runner.context.health", len("runner.context."), "number", {}),
        ("object_pool", "inline.luau", "item.hp +=", len("item."), "number", {}),
        ("save", "basic.luau", "record.score +", len("record."), "number", {"schema.luau": "schema.luau"}),
        ("state_machine", "basic.luau", "door.current", len("door."), '\"closed\" | \"locked\" | \"open\"', {}),
        ("input", "basic.luau", "return amount", len("return "), "number", {}),
        ("shaderscan", "assignment.luau", "replacement:send", 0, "Shader", {}),
    ]
    report = {}
    for domain, filename, marker, relative, expected, dependencies in fixtures:
        folder = HERE / domain / "fixtures"
        source = (folder / filename).read_text()
        line, text = next((i, text) for i, text in enumerate(source.splitlines()) if marker in text)
        query = {"id": domain, "line": line, "column": len(text[:text.index(marker)+relative].encode()), "complete": True}
        sources = {"main.tua": source, **{name: (folder / file).read_text() for name, file in dependencies.items()}}
        edges = [{"from": "main.tua", "literal": name.removesuffix(".luau"), "to": name} for name in dependencies]
        request = initial(sources, "main.tua", [query], definitions=definitions, projection="signals-index", edges=edges)
        request["nativeDomains"] = ["game", "love", "ecs", "store", "love-config"]
        with Session(library) as session:
            result = report[domain] = checked(session(request))
            actual = result["queries"][0]["type"]
            if domain == "state_machine":
                assert set(actual.split(" | ")) == set(expected.split(" | ")), result
            else:
                assert actual == expected, result
            assert "signalEvents" not in result and not result["diagnostics"], result
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--definitions", type=Path, help="actual generated complete host catalog for unrelated game domain regressions")
    args = parser.parse_args()
    report = verify(args.library)
    report["signatures"] = signatures(args.library)
    report["diagnosticLabels"] = diagnostic_labels(args.library)
    if args.definitions:
        report["rootFreeGameDomains"] = root_free_game_domains(args.library, args.definitions.read_text())
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print("PASS actual retained Signal graph, exact source names, overlay and incomplete event slot",
          hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
