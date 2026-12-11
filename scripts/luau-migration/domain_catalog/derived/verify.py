#!/usr/bin/env python3
"""M1-EXT-05: source-backed state machine and Store watcher specialization."""

import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify import Native  # noqa: E402

LUAU = "54a2ea00831df4c791e6cfc896a98da75d1ae126"
LSP = "cfa5c378c6370f0eca852910e6fbdf8e4d8921c6"
BASE = {
    "version": 1,
    "entry": "main.tua",
    "edges": [
        {"from": "main.tua", "literal": "facade", "to": "facade.tua"},
        {"from": "facade.tua", "literal": "state", "to": "state.luau"},
    ],
}
GENERIC_STORE = """export type Store<S> = {
  get: (Store<S>) -> S,
  update: (Store<S>, (S) -> ()) -> S,
}
declare function store<S>(initial: S): Store<S>
"""


def offset(source, position):
    assert source.isascii()
    line, column = position
    return sum(len(row) for row in source.splitlines(keepends=True)[:line]) + column


def position(source, index):
    prefix = source[:index]
    return [prefix.count("\n"), len(prefix.rsplit("\n", 1)[-1])]


def raw_span(source, span):
    return source[offset(source, span["start"]):offset(source, span["end"])]


class Projection:
    def __init__(self, source, edits):
        self.source = source
        text = source
        mapping = list(range(len(source)))
        previous = len(source)
        for start, end, replacement in sorted(edits, reverse=True):
            assert end <= previous and start <= end
            previous = start
            text = text[:start] + replacement + text[end:]
            mapping = mapping[:start] + [None] * len(replacement) + mapping[end:]
        self.text = text
        self.mapping = mapping

    def query_at(self, identifier, original_index, complete=False):
        index = self.mapping.index(original_index)
        line, column = position(self.text, index)
        return {"id": identifier, "line": line, "column": column, "complete": complete}

    def query(self, identifier, needle, shift=0, complete=False):
        return self.query_at(identifier, self.source.index(needle) + shift, complete)

    def authored_span(self, span):
        start = offset(self.text, span["start"])
        end = offset(self.text, span["end"])
        mapped = [index for index in self.mapping[start:end] if index is not None]
        if not mapped:
            return None
        return {"start": position(self.source, min(mapped)),
                "end": position(self.source, max(mapped) + 1)}


def facts(executable, source):
    return json.loads(subprocess.check_output([str(executable)], input=source.encode()))


def responses(items):
    return {item["id"]: item for item in items["queries"]}


def request(sources, definitions, queries, revision, entry="main.tua"):
    return {
        **BASE, "sources": sources, "definitions": definitions,
        "queries": queries, "revision": revision, "entry": entry,
    }


def type_probe(native, state, revision):
    # Only the constructor/ordinary generic Store surface is involved. Luau
    # infers the state types; Python does not inspect or infer initializer values.
    source = Projection(state, [])
    query = source.query("shape", "game:get().score", len("game:get().s"), True)
    result = native(request({"state.luau": state}, GENERIC_STORE, [query], revision, "state.luau") |
                    {"edges": []})
    assert result["status"] == "checked" and not result["diagnostics"], result
    return responses(result)["shape"]["completions"]


def string_union(values):
    return " | ".join(json.dumps(value) for value in sorted(set(values)))


def member_edit(source, span, expected, replacement):
    start = offset(source, span["start"])
    end = offset(source, span["end"])
    assert source[start:end] == expected
    return start, end, replacement


def parameter_edits(source, parameters, types):
    assert len(parameters) <= len(types)
    edits = []
    for parameter, expected in zip(parameters, types):
        if not parameter["annotated"]:
            end = offset(source, parameter["span"]["end"])
            edits.append((end, end, f": {expected}"))
    return edits


def store_definitions(source, site, completions):
    keys = [key["value"] for key in site["keys"]]
    # The qualified range is a flat initial record. Never fabricate unknown
    # names or coerce an unavailable upstream type into any. Production must
    # pass owned native type handles rather than serialize display strings.
    shape = {key: completions[key] for key in keys}
    assert set(shape.values()) <= {"number", "boolean", "string"}, shape
    fields = ", ".join(f"{key}: {ty}" for key, ty in shape.items())
    watches = " & ".join(
        f'((SpikeStore, {json.dumps(key)}, ({ty}, {ty}, SpikeState) -> ()) -> (() -> ()))'
        for key, ty in shape.items()
    )
    definitions = f"""export type SpikeState = {{ {fields} }}
export type SpikeStore = {{
  get: (SpikeStore) -> SpikeState,
  set: (SpikeStore, SpikeState) -> SpikeState,
  update: (SpikeStore, (SpikeState) -> ()) -> SpikeState,
  subscribe: (SpikeStore, (SpikeState, SpikeState) -> ()) -> (() -> ()),
  watch: {watches},
  revision: (SpikeStore) -> number,
}}
declare function __tua_spike_store(initial: SpikeState): SpikeStore
"""
    edit = member_edit(source, site["callee"], "store", "__tua_spike_store")
    return definitions, shape, Projection(source, [edit])


def machine_definitions(source, site):
    states = {site["initial"]["value"]}
    events = {entry["name"]["value"] for entry in site["transitions"]}
    origins = {"states": [site["initial"]], "events": []}
    for transition in site["transitions"]:
        states.add(transition["to"]["value"])
        origins["states"].append(transition["to"])
        for origin in transition["from"]:
            if origin["value"] != "*":
                states.add(origin["value"])
                origins["states"].append(origin)
        origins["events"].append(transition["name"])
    for item in origins["states"] + origins["events"]:
        assert json.loads(raw_span(source, item["span"])) == item["value"]
    methods = "\n".join(
        f"  {event}: (SpikeMachine, ...unknown) -> boolean,"
        for event in sorted(events)
    )
    callbacks = {}
    allowed = {"onstatechange"}
    for event in events:
        allowed.update(f"on{prefix}{event}" for prefix in ("", "before", "after"))
    for state in states:
        allowed.update(f"on{prefix}{state}" for prefix in ("", "enter", "leave"))
    callback_type = "(SpikeMachine, SpikeEvent, SpikeMachineState, SpikeMachineState, ...unknown) -> (boolean | \"async\" | nil)"
    edits = [member_edit(source, site["callee"], "stateMachine", "__tua_spike_machine")]
    for callback in site["callbacks"]:
        name = callback["name"]["value"]
        assert name in allowed, "unsupported/invalid callback fixture"
        callbacks[name] = callback_type
        edits.extend(parameter_edits(source, callback["parameters"], [
            "SpikeMachine", "SpikeEvent", "SpikeMachineState", "SpikeMachineState",
        ]))
    callback_fields = ", ".join(f"{name}: {ty}" for name, ty in callbacks.items())
    definitions = f"""export type SpikeMachineState = {string_union(states)}
export type SpikeEvent = {string_union(events)}
export type SpikeMachine = {{
  current: SpikeMachineState,
  currentTransitioningEvent: SpikeEvent?,
  ASYNC: "async",
  NONE: "none",
  is: (SpikeMachine, SpikeMachineState) -> boolean,
  can: (SpikeMachine, SpikeEvent) -> (boolean, SpikeMachineState?),
  cannot: (SpikeMachine, SpikeEvent) -> boolean,
  transition: (SpikeMachine, SpikeEvent) -> boolean?,
  cancelTransition: (SpikeMachine, SpikeEvent) -> (),
  todot: (SpikeMachine, string) -> (),
{methods}
}}
export type SpikeMachineConfig = {{
  initial: SpikeMachineState,
  events: {{ {{ name: SpikeEvent, from: SpikeMachineState | {{SpikeMachineState}} | "*", to: SpikeMachineState }} }},
  callbacks: {{ {callback_fields} }},
}}
declare function __tua_spike_machine(options: SpikeMachineConfig): SpikeMachine
"""
    return definitions, edits, origins


def run_case(native, executable, sources, revision, queries_enabled=True):
    state = sources["state.luau"]
    source = sources["main.tua"]
    module_facts = facts(executable, state)
    sites = facts(executable, source)
    assert len(module_facts["stores"]) == 1 and not sites["stores"]
    assert len(sites["machines"]) == 1
    shape_completions = type_probe(native, state, revision)
    store_defs, shape, state_projected = store_definitions(
        state, module_facts["stores"][0], shape_completions,
    )
    machine_defs, machine_edits, origins = machine_definitions(source, sites["machines"][0])
    definitions = store_defs + machine_defs

    # Bounded second phase: ask the real upstream analyzer for receiver
    # identities at watch calls. This sees the nested import/re-export and
    # ordinary lexical bindings; no independent module or type solver.
    first_main = Projection(source, machine_edits)
    receiver_queries = []
    for index, site in enumerate(sites["watches"]):
        end = offset(source, site["receiver"]["end"])
        receiver_queries.append(first_main.query_at(f"watch_{index}", end - 1))
    first_sources = {
        **sources, "state.luau": state_projected.text, "main.tua": first_main.text,
    }
    receiver_response = native(request(first_sources, definitions, receiver_queries, revision))
    assert receiver_response["status"] == "checked", receiver_response
    receiver_facts = responses(receiver_response)
    edits = list(machine_edits)
    for index, site in enumerate(sites["watches"]):
        receiver = receiver_facts[f"watch_{index}"]
        key = site["key"]["value"]
        if receiver["type"] != "SpikeStore" or key not in shape:
            continue
        ty = shape[key]
        edits.extend(parameter_edits(source, site["parameters"], [ty, ty, "SpikeState"]))
    projected = Projection(source, edits)
    final_sources = {**first_sources, "main.tua": projected.text}
    queries = []
    if queries_enabled:
        queries = [
            projected.query("value", "value + 1", 1),
            projected.query("previous", "previous + 2", 1),
            projected.query("watch_state", "state.playerName", 1),
            projected.query("watch_fields", "state.playerName", len("state.p"), True),
            projected.query("paused", "not paused", len("not p")),
            projected.query("watch_before", "not before", len("not b")),
            projected.query("mutator", "state.score +=", 1),
            projected.query("store_member", "State.game", len("State.g"), True),
            projected.query("watch_key", '"score", function', 2, True),
            projected.query("machine", "trafficLight:warn", 1),
            projected.query("event_method", "trafficLight:warn", len("trafficLight:w"), True),
            projected.query("self", "self.current", 1),
            projected.query("callback_event", "current, event", len("current, e")),
            projected.query("callback_from", "current, event, from, to)", len("current, event, f")),
            projected.query("callback_to", "current, event, from, to)", len("current, event, from, t")),
            projected.query("destination", "destination = destination", len("destination = d")),
            projected.query("shadow_machine", "shadow + 1", 1),
            projected.query("shadow_store", "shadow.score:upper", len("shadow.s")),
        ]
    final = native(request(final_sources, definitions, queries, revision))
    return {
        "response": final, "projection": projected, "state": state_projected,
        "shape": shape, "receiver_facts": receiver_facts, "origins": origins,
        "definitions": definitions, "sites": sites,
        "initial_fields": module_facts["stores"][0]["keys"],
        "first_receiver_diagnostics": receiver_response["diagnostics"],
        "final_request": request(final_sources, definitions, queries, revision),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    deps = args.deps.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    executable = output / "sites"
    luau = deps / f"luau-{LUAU}"
    lsp = deps / f"luau-lsp-{LSP}"
    libraries = deps / "build/luau"
    command = [
        "clang++", "-std=c++17", "-O2", "-Wall", "-Wextra", "-Werror",
        "-isystem", str(luau / "Ast/include"),
        "-isystem", str(luau / "Common/include"),
        "-isystem", str(lsp / "extern/json/include"),
        str(HERE / "sites.cpp"),
        str(libraries / "libLuau.Ast.a"), str(libraries / "libLuau.Common.a"),
        "-o", str(executable),
    ]
    subprocess.run(command, check=True)
    native = Native(args.library)
    sources = {name: (HERE / name).read_text() for name in ("state.luau", "facade.tua", "main.tua")}
    result = run_case(native, executable, sources, 1)
    final = result["response"]
    output.joinpath("first.json").write_text(json.dumps(final, indent=2) + "\n")
    output.joinpath("definitions.d.luau").write_text(result["definitions"])
    output.joinpath("projected-main.luau").write_text(result["projection"].text)
    output.joinpath("projected-state.luau").write_text(result["state"].text)
    assert final["status"] == "checked" and not final["diagnostics"], final
    items = responses(final)
    for key, expected in (
        ("value", "number"), ("previous", "number"), ("watch_state", "SpikeState"),
        ("paused", "boolean"), ("watch_before", "boolean"), ("mutator", "SpikeState"),
        ("machine", "SpikeMachine"), ("self", "SpikeMachine"),
        ("shadow_machine", "number"), ("shadow_store", "string"),
    ):
        assert items[key]["type"] == expected, (key, items[key])
    assert set(items["event_method"]["completions"]) >= {"warn", "panic", "clear", "can"}, items
    for event in ('"clear"', '"panic"', '"warn"'):
        assert event in items["callback_event"]["type"], items
    for key in ("callback_from", "callback_to", "destination"):
        assert all(name in items[key]["type"] for name in ('"green"', '"red"', '"yellow"')), (key, items[key])
    assert "?" in items["destination"]["type"]
    assert items["store_member"]["completions"]["game"] == "SpikeStore"
    assert items["watch_fields"]["completions"] == {
        "score": "number", "paused": "boolean", "playerName": "string",
    }, items["watch_fields"]
    assert final["imports"] == {"State": "facade.tua"}
    assert set(item["type"] for item in result["receiver_facts"].values()) == {"SpikeStore"}
    assert result["shape"] == {"score": "number", "paused": "boolean", "playerName": "string"}

    projection = result["projection"]
    original = sources["main.tua"].index("value, previous")
    # The adapter's lexical AST valueUses supplies the original parameter
    # binding even where findBindingAtPosition has no nested closure result.
    value_use = next(use for use in final["valueUses"] if use["name"] == "value"
                     and use["use"]["start"][0] == position(sources["main.tua"], sources["main.tua"].index("value + 1"))[0])
    mapped = projection.authored_span(value_use["binding"])
    assert mapped == {"start": position(sources["main.tua"], original),
                      "end": position(sources["main.tua"], original + len("value"))}, mapped

    negatives = {}
    for name, before, after in (
        ("wrong_watch_value", "value + 1", "value.upper"),
        ("wrong_watch_key", 'shared:watch("score",', 'shared:watch("missing",'),
        ("wrong_explicit_watcher", "function(value, previous, state)", "function(value: string, previous, state)"),
        ("wrong_machine_member", 'trafficLight:warn("pedestrian waiting")', 'trafficLight:missing()'),
        ("wrong_machine_event", 'trafficLight:can("panic")', 'trafficLight:can("bogus")'),
        ("wrong_callback_self", "self:clear()", "self:missing()"),
    ):
        changed = dict(sources, **{"main.tua": sources["main.tua"].replace(before, after)})
        assert changed != sources
        failure = run_case(native, executable, changed, 2, False)
        result_diagnostics = failure["response"]["diagnostics"]
        assert result_diagnostics, (name, failure["response"])
        negatives[name] = result_diagnostics

    changed = dict(sources, **{"state.luau": sources["state.luau"].replace("score = 0", 'score = "high"')})
    overlay_store = run_case(native, executable, changed, 3, False)
    assert overlay_store["shape"]["score"] == "string" and overlay_store["response"]["diagnostics"]
    changed = dict(sources, **{"main.tua": sources["main.tua"].replace('name = "warn"', 'name = "alarm"')})
    overlay_machine = run_case(native, executable, changed, 4, False)
    assert overlay_machine["response"]["diagnostics"]
    assert native(result["final_request"]) == final
    assert native(result["final_request"], cancelled=True)["status"] == "cancelled"

    timings = []
    for _ in range(10):
        start = time.perf_counter()
        newest = run_case(native, executable, sources, 1)
        assert newest["response"] == final
        timings.append((time.perf_counter() - start) * 1000)
    report = {
        "luau": LUAU, "luau_lsp": LSP,
        "native_sha256": hashlib.sha256(args.library.read_bytes()).hexdigest(),
        "command": command,
        "shape": result["shape"],
        "receiver_facts": result["receiver_facts"], "source_origins": result["origins"],
        "initial_field_origins": result["initial_fields"], "mapped_watch_binding": mapped,
        "first_receiver_diagnostics": result["first_receiver_diagnostics"],
        "final": final, "negatives": negatives,
        "overlay_store": overlay_store["response"], "overlay_machine": overlay_machine["response"],
        "full_projection_samples_ms": timings, "full_projection_median_ms": statistics.median(timings),
    }
    output.joinpath("report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("EXT-05 derived Store and state-machine proof passed", report["full_projection_median_ms"])


if __name__ == "__main__":
    main()
