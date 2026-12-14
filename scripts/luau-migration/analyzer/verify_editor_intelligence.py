#!/usr/bin/env python3
"""Owned upstream definition/signature operations and retained-session controls."""

import argparse
import json
from pathlib import Path

from verify_delta import Session, delta


def query(source, query_id, needle, offset, operation=None):
    prefix = source.encode()[:source.encode().index(needle.encode()) + offset]
    result = {
        "id": query_id,
        "line": prefix.count(b"\n"),
        "column": len(prefix.rsplit(b"\n", 1)[-1]),
        "complete": False,
    }
    if operation is not None:
        result["operation"] = operation
    return result


def initial(sources, entry, queries, definitions="", projection="", edges=None):
    result = delta(1, None)
    result.update({
        "entry": entry,
        "sourceChanges": {
            path: {"version": version, "text": text}
            for version, (path, text) in enumerate(sources.items(), 1)
        },
        "edgeChanges": edges or [],
        "queries": queries,
        "definitions": definitions,
        "strictness": "strict",
        "moduleStrictness": {},
        "nativeDomains": [],
        "domainProjection": projection,
        "allowIncomplete": True,
    })
    return result


def checked(response):
    assert response["status"] == "checked", response
    assert response["acceptedRevision"] == 1, response
    return {item["id"]: item for item in response["queries"]}


def verify_forwarded_types(library):
    entry = "main.tua"
    leaf = "leaf.luau"
    first = "layer_000.luau"
    source = '''local Types = require("./layer_000")
local player: Types.Player = { health = 7 }
local count: Types.Count = player.health
return count
'''
    sources = {entry: source, leaf: 'export type Player = { health: number }\nexport type Count = number\nreturn {}\n'}
    edges = [{"from": entry, "literal": "./layer_000", "to": first}]
    for index in range(256):
        layer = f"layer_{index:03}.luau"
        target = leaf if index == 255 else f"layer_{index + 1:03}.luau"
        literal = f"./{target.removesuffix('.luau')}"
        sources[layer] = (f'local Next = require("{literal}")\nexport type Player = Next.Player\n'
                          'export type Count = Next.Count\nreturn {}\n')
        edges.append({"from": layer, "literal": literal, "to": target})

    queries = [query(source, "record", "Types.Player", len("Types."), "type-definition"),
               query(source, "primitive", "Types.Count", len("Types."), "type-definition"),
               query(source, "direct", "Types.Player", len("Types."), "definition")]
    with Session(library) as session:
        cold = session(initial(sources, entry, queries, edges=edges))
        results = checked(cold)
        assert not cold["diagnostics"], cold["diagnostics"]
        for name, target, line, length in [("record", leaf, 0, 6), ("primitive", leaf, 1, 5), ("direct", first, 1, 6)]:
            assert results[name]["details"]["locations"] == [{
                "module": target, "span": {"start": [line, 12], "end": [line, 12 + length]},
            }], results[name]
        repeated = delta(1, 1)
        repeated.update({"entry": entry, "queries": queries, "allowIncomplete": True})
        warm = session(repeated)
        assert checked(warm) == results
        assert not warm["metrics"]["checkedModules"], warm
    return {"cold": cold, "warm": warm}


def verify_recovered_property_diagnostics(library):
    entry = "main.tua"
    source = '''local player = { hp = 10 }
local bad = player["%error-id%"]
local incomplete = player.
local health = player.hp
return bad, health
'''
    with Session(library) as session:
        result = session(initial({entry: source}, entry, []))
        checked(result)
        syntax = [item for item in result["diagnostics"] if item["origin"] == "syntax"]
        types = [item for item in result["diagnostics"] if item["origin"] == "type"]
        assert len(syntax) == 1 and syntax[0]["span"]["start"] == [3, 0], syntax
        assert len(types) == 1 and types[0]["span"] == {"start": [1, 12], "end": [1, 32]}, types
        assert "%error-id%" in types[0]["message"], types
    return result


def verify_store(library):
    entry = "main.tua"
    provider = "state.luau"
    state = 'local game = store({ score = 0, paused = false })\nreturn { wrapped = { game = game } }\n'
    source = '''local game = require("./state").wrapped.game
game:watch("paused", function(current, previous, state)
  local flag: boolean = current
  print(flag, previous, state.score)
end)
local watch = game.watch
watch(game, "score", function(score, previous)
  local total: number = score + previous
  print(total)
end)
game:watch("", function() end)
local shadow = {}
function shadow:get()
  return { paused = true }
end
function shadow:watch(_key: string, _listener: () -> ()) end
shadow:watch("paused", function() end)
'''
    key = query(source, "completion", 'watch(""', len('watch("'))
    key["complete"] = True
    queries = [key, query(source, "hover", 'watch("paused"', len('watch("pa')),
               query(source, "definition", 'watch("paused"', len('watch("pa'), "definition"),
               query(source, "signature", 'watch("paused"', len('watch("pa'), "signature"),
               query(source, "alias-definition", 'watch(game, "score"', len('watch(game, "sc'), "definition"),
               query(source, "shadow", 'shadow:watch("paused"', len('shadow:watch("pa'), "definition"),
               query(source, "callback", "boolean = current", len("boolean = cur"))]
    request = initial({entry: source, provider: state}, entry, queries,
                      definitions='''export type Store<S> = {
  get: (self: Store<S>) -> S,
  watch: (self: Store<S>, key: string, listener: unknown) -> (() -> ()),
}
declare function store<S>(initial: S): Store<S>
''', edges=[{"from": entry, "literal": "./state", "to": provider}])
    request["nativeDomains"] = ["store"]
    with Session(library) as session:
        first = session(request)
        replies = checked(first)
        assert set(replies["completion"]["completions"]) == {"paused", "score"}, replies["completion"]
        assert replies["hover"]["type"] == replies["callback"]["type"] == replies["definition"]["type"] == "boolean", replies
        selected = replies["hover"]["hoverSelection"]
        line = source.splitlines()[selected["start"][0]]
        assert line[selected["start"][1]:selected["end"][1]] == '"paused"', selected
        for label, spelling in [("definition", "paused"), ("alias-definition", "score")]:
            target, = replies[label]["details"]["locations"]
            column = state.index(spelling)
            assert target == {"module": provider,
                              "span": {"start": [0, column], "end": [0, column + len(spelling)]}}, target
        assert not replies["shadow"]["details"]["locations"], replies["shadow"]
        signature = replies["signature"]["details"]
        assert len(signature["signatures"]) == 2, signature
        selected = signature["signatures"][signature["activeSignature"]]
        assert selected["parameters"][0] == {"label": 'key: "paused"'}, signature
        assert "(boolean, boolean," in selected["parameters"][1]["label"], signature
        assert len(first["diagnostics"]) == 1 and "Unknown Store key" in first["diagnostics"][0]["message"], first

        overlay = delta(2, 1)
        overlay.update({"entry": entry, "queries": queries, "allowIncomplete": True,
                        "sourceChanges": {provider: {"version": 3, "text": state.replace("false", '"ready"')}}})
        edited = session(overlay)
        assert edited["status"] == "checked" and edited["acceptedRevision"] == 2, edited
        replies = {item["id"]: item for item in edited["queries"]}
        assert replies["hover"]["type"] == replies["callback"]["type"] == replies["definition"]["type"] == "string", replies
        assert any("boolean" in item["message"] for item in edited["diagnostics"]), edited
        assert edited["metrics"]["validatedModules"] == 1 and not edited["metrics"]["frontendRebuilt"], edited
        return {"initial": first, "overlay": edited}


def verify_contextual_record_callbacks(library):
    entry = "main.tua"
    leaf = "base.d.luau"
    relay = "relay.d.tua"
    base = '''export type Base = { transform: (number) -> number }
local function interface(): { Base: Base }
    error("analysis-only type interface")
end
return interface()
'''
    forwarded = '''type Base = index<typeof(require("./base")), "Base">
export type Relay = { apply: (Base) -> number }
local function interface(): { Relay: Relay }
    error("analysis-only type interface")
end
return interface()
'''
    body = '''
local base: Base = {
    transform = function(value)
        return value + 1
    end,
}
local relay: Relay = {
    apply = function(context)
        return context.transform(1)
    end,
}
return relay.apply(base)
'''
    edges = [
        {"from": entry, "literal": "./base", "to": leaf},
        {"from": entry, "literal": "./relay", "to": relay},
        {"from": relay, "literal": "./base", "to": leaf},
    ]
    selectors = {
        "index": 'index<typeof(require("./relay")), "Relay">',
        "dot": 'typeof(require("./relay").Relay)',
        "bracket": 'typeof(require("./relay")["Relay"])',
    }
    report = {}
    for name, selector in selectors.items():
        source = f'type Base = index<typeof(require("./base")), "Base">\ntype Relay = {selector}\n' + body
        queries = [
            query(source, "parameter", "value + 1", 1),
            query(source, "field", "context.transform(1)", len("context.tr")),
        ]
        with Session(library) as session:
            first = session(initial({entry: source, leaf: base, relay: forwarded}, entry, queries, edges=edges))
            replies = checked(first)
            assert not first["diagnostics"], first
            assert replies["parameter"]["type"] == "number", replies
            assert replies["field"]["type"] == "(number) -> number", replies

            warm = delta(1, 1)
            warm.update({"entry": entry, "queries": queries, "allowIncomplete": True})
            repeated = session(warm)
            assert checked(repeated) == replies, repeated
            assert not repeated["metrics"]["checkedModules"], repeated

            wrong = source.replace("context.transform(1)", 'context.transform("wrong")')
            overlay = delta(2, 1)
            overlay.update({"entry": entry, "queries": queries, "allowIncomplete": True,
                            "sourceChanges": {entry: {"version": 4, "text": wrong}}})
            changed = session(overlay)
            assert changed["status"] == "checked", changed
            assert changed["metrics"]["checkedModules"] == [entry], changed
            diagnostic, = changed["diagnostics"]
            assert diagnostic["message"] == "Type 'string' could not be converted into 'number'", diagnostic
            span = diagnostic["span"]
            line = wrong.splitlines()[span["start"][0]]
            assert line[span["start"][1]:span["end"][1]] == '"wrong"', diagnostic
            report[name] = {"initial": first, "warm": repeated, "overlay": changed}
    return report


def verify(library):
    dependency = '''--!strict
export type Actor = { hp: number }
local function attack(amount: number, reason: string): number
    return amount
end
local actor: Actor = { hp = 10 }
return { caption = "🧪", attack = attack, actor = actor }
'''
    source = '''--!strict
local dep = require("./dep")
local actor: dep.Actor = dep.actor
local value = dep.attack(1, "enemy")
local hp = actor.hp
local function id<T>(value: T, flag: boolean?): T
    return value
end
local n = id(3)
local invalid = id()
local function unpackField<T>(record: { value: T }): T
    return record.value
end
local text = unpackField({ value = "ready" })
local function echo<A...>(...: A...): A...
    return ...
end
local count, role = echo(7, "player")
local Actor = {}
function Actor:move(dx: number, dy: number): number
    return dx + dy
end
local moved = Actor:move(1, 2)
local chosen = choose("x")
local incomplete = choose("y",
'''
    queries = [
        query(source, "require", "./dep", 2, "definition"),
        query(source, "alias", "dep.Actor", 5, "type-definition"),
        query(source, "property", "dep.attack", 6, "definition"),
        query(source, "field", "actor.hp", 7, "definition"),
        query(source, "genericBeforeArguments", "id(3)", 3, "signature"),
        query(source, "generic", "id(3)", 4, "signature"),
        query(source, "invalidGeneric", "id()", 3, "signature"),
        query(source, "genericRecord", 'unpackField({ value = "ready" })', len('unpackField({ value = "ready" }'), "signature"),
        query(source, "genericPack", 'echo(7, "player")', len('echo(7, "player"'), "signature"),
        query(source, "method", "Actor:move(1, 2)", 14, "signature"),
        query(source, "overload", 'choose("x")', 8, "signature"),
        query(source, "incomplete", 'choose("y",', 11, "signature"),
        query(source, "ordinary", "actor.hp", 7),
    ]
    request = initial(
        {"main.tua": source, "dep.luau": dependency}, "main.tua", queries,
        definitions="declare choose: ((value: number) -> number) & ((value: string) -> string)\n",
        edges=[{"from": "main.tua", "literal": "./dep", "to": "dep.luau"}],
    )
    report = {}
    with Session(library) as session:
        report["initial"] = session(request)
        replies = checked(report["initial"])
        module = replies["require"]["details"]["locations"]
        assert module == [{
            "module": "dep.luau", "moduleEntry": True,
            "span": {"start": [0, 0], "end": [0, 0]},
        }], module
        alias = replies["alias"]["details"]["locations"]
        assert len(alias) == 1 and alias[0]["module"] == "dep.luau", alias
        alias_start, alias_end = alias[0]["span"]["start"], alias[0]["span"]["end"]
        assert alias_start[0] == alias_end[0] == 1, alias
        assert dependency.encode().splitlines()[1][alias_start[1]:alias_end[1]] == b"Actor", alias
        prop = replies["property"]["details"]["locations"][0]
        assert prop["module"] == "dep.luau", prop
        start, end = prop["span"]["start"], prop["span"]["end"]
        assert start[0] == end[0] == 6, prop
        assert dependency.encode().splitlines()[6][start[1]:end[1]] == b"attack", prop
        field = replies["field"]["details"]["locations"][0]
        assert field["module"] == "dep.luau" and field["span"]["start"][0] == 1, field

        generic = replies["generic"]["details"]
        assert len(generic["signatures"]) == 1, generic
        assert generic["signatures"][0]["label"] == "(value: number, flag: boolean?) -> number", generic
        assert generic["signatures"][0]["parameters"] == [{"label": "value: number"}, {"label": "flag: boolean?"}], generic
        for control in ("genericBeforeArguments", "invalidGeneric"):
            declaration = replies[control]["details"]["signatures"][0]
            assert declaration["label"] == "<T>(value: T, flag: boolean?) -> T", declaration
        generic_record = replies["genericRecord"]["details"]["signatures"][0]
        assert generic_record["label"] == "(record: { value: string }) -> string", generic_record
        generic_pack = replies["genericPack"]["details"]["signatures"][0]
        assert generic_pack["label"] == "(number, string) -> (number, string)", generic_pack
        method = replies["method"]["details"]
        assert len(method["signatures"]) == 1 and method["activeParameter"] == 1, method
        assert method["signatures"][0]["parameters"] == [
            {"label": "dx: number"}, {"label": "dy: number"},
        ], method
        assert "self" not in method["signatures"][0]["label"], method
        for name in ("overload", "incomplete"):
            overload = replies[name]["details"]
            assert len(overload["signatures"]) == 2, overload
            active = overload["signatures"][overload["activeSignature"]]
            assert active["parameters"] == [{"label": "value: string"}], overload
        assert "details" not in replies["ordinary"], replies["ordinary"]

        warm = delta(1, 1)
        warm.update({"entry": "main.tua", "queries": queries, "allowIncomplete": True})
        report["warm"] = session(warm)
        assert checked(report["warm"]) == replies
        assert not report["warm"]["metrics"]["checkedModules"], report["warm"]
        assert not report["warm"]["metrics"]["frontendRebuilt"], report["warm"]

        report["cancelled"] = session(warm, pre_cancel=True)
        assert report["cancelled"]["status"] == "cancelled" and not report["cancelled"]["queries"], report["cancelled"]
        bad = dict(warm)
        bad["queries"] = [query(source, "bad", "actor.hp", 7, "unknown-editor-operation")]
        report["invalidOperation"] = session(bad)
        assert report["invalidOperation"]["status"] != "checked" and not report["invalidOperation"]["queries"], report["invalidOperation"]

    fields = "".join(f"    slot{index} = {{ value = {index} }},\n" for index in range(300))
    wide_call = (
        "local function identity<T>(value: T): T\n    return value\nend\n\n"
        "local result = identity({\n" + fields + "})\nreturn result.slot0.value\n"
    )
    cursor = query(wide_call, "wide", "})", 1, "signature")
    with Session(library) as session:
        report["wideGenericCall"] = session(initial({"main.tua": wide_call}, "main.tua", [cursor]))
        replies = checked(report["wideGenericCall"])
        declaration = replies["wide"]["details"]["signatures"][0]
        assert declaration["label"] == "<T>(value: T) -> T", declaration
        assert not report["wideGenericCall"]["diagnostics"], report["wideGenericCall"]["diagnostics"]
        repeated = delta(1, 1)
        repeated.update({"entry": "main.tua", "queries": [cursor], "allowIncomplete": True})
        report["wideGenericWarm"] = session(repeated)
        assert checked(report["wideGenericWarm"]) == replies
        assert not report["wideGenericWarm"]["metrics"]["checkedModules"], report["wideGenericWarm"]

    # Actual upstream expression selection, not a token guessed from the
    # hover text. Re-export and lexical shadow preserve distinct types;
    # the authored Unicode prefix changes byte versus scalar columns.
    hover_source = '''local relay = require("./relay")
local mark = "🧪"; local observed = relay.create(1)
local function shadow(relay: { create: (string) -> string })
    return relay.create("text")
end
local stored = observed
'''
    with Session(library) as session:
        report["hoverSelection"] = session(initial(
            {"main.tua": hover_source,
             "relay.luau": 'return require("./dep")\n',
             "dep.luau": 'return { create = function(value: number): number return value end }\n'},
            "main.tua",
            [query(hover_source, "reexport", "local observed = relay.cre", len("local observed = relay.cre")),
             query(hover_source, "shadow", "return relay.cre", len("return relay.cre")),
             query(hover_source, "declaration-end", "local observed", len("local observed")),
             query(hover_source, "usage-end", "stored = observed", len("stored = observed"))],
            edges=[{"from": "main.tua", "literal": "./relay", "to": "relay.luau"},
                   {"from": "relay.luau", "literal": "./dep", "to": "dep.luau"}],
        ))
        selections = checked(report["hoverSelection"])
        for label, line in [("declaration-end", 1), ("usage-end", 5)]:
            fact = selections[label]
            assert fact["type"] == "number", fact
            start = hover_source.encode().splitlines()[line].index(b"observed")
            assert fact["hoverSelection"] == {"start": [line, start], "end": [line, start + len("observed")]}, fact
        for label, line, expected in [("reexport", 1, "number"), ("shadow", 3, "string")]:
            fact = selections[label]
            assert expected in fact["type"], fact
            assert ("string" if expected == "number" else "number") not in fact["type"], fact
            selection = fact["hoverSelection"]
            spelling = hover_source.encode().splitlines()[line]
            column = spelling.index(b"create")
            assert selection == {"start": [line, column], "end": [line, column + 6]}, fact

    signal_source = '''--!strict
local bus = signal()
bus:emit("score", 7)
bus:on("score", function(delta)
    local score: number = delta
    print(score)
end)
'''
    with Session(library) as session:
        report["signal"] = session(initial(
            {"main.tua": signal_source}, "main.tua",
            [query(signal_source, "signal", 'bus:on("score", ', len('bus:on("score", '), "signature")],
            definitions="declare function signal(): {}\n",
            projection="signals-index",
        ))
        signal = checked(report["signal"])["signal"]["details"]
        assert signal["activeParameter"] == 1, signal
        parameters = signal["signatures"][0]["parameters"]
        assert len(parameters) == 2 and "score" in parameters[0]["label"] and "number" in parameters[1]["label"], signal
    report["store"] = verify_store(library)
    report["forwardedTypes"] = verify_forwarded_types(library)
    report["recoveredPropertyDiagnostics"] = verify_recovered_property_diagnostics(library)
    report["contextualRecordCallbacks"] = verify_contextual_record_callbacks(library)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(verify(args.library), indent=2) + "\n")
    print("Native navigation, signatures, contextual callbacks, retained sessions, Signal and Store passed")


if __name__ == "__main__":
    main()
