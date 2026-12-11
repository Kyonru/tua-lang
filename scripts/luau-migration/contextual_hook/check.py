#!/usr/bin/env python3
"""Prove actual contextual Luau callback types with the isolated native hook."""

import argparse
import copy
import ctypes
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify import Native, query, request  # noqa: E402
from verify_magic import fixture as single_component  # noqa: E402

COMPONENTS = '''--!strict
local Position = ECS.component("Position", { x = "number", label = "string" })
local Velocity = ECS.component("Velocity", { dx = "number", enabled = "boolean" })
return { Position = Position, Velocity = Velocity }
'''

STATE = '''--!strict
local game = store({ score = 0, paused = false, playerName = "Ada" })
return { game = game }
'''

FACADE = '''--!strict
local Components = require("components")
local State = require("state")
return { components = Components, game = State.game }
'''

MAIN = '''--!strict
local scene = require("facade")
local Components = scene.components
local world = ECS.world()
local system = ECS.system
local movement = system(world, { Components.Position, Components.Velocity }, function(id, position, velocity, dt)
  position.x += velocity.dx * dt
  print(id, position.label:upper(), velocity.enabled)
end)
movement:update(1 / 60)
local visible = world:query({ Components.Velocity, Components.Position })
visible:each(function(id, velocity, position)
  print(id, velocity.enabled, position.label:upper())
end)
movement.query:each(function(id, position, velocity)
  print(id, position.x + 1, velocity.dx * 2)
end)

local game = scene.game
local stop = game:watch("score", function(score, previous, state)
  print(score + 1, previous, state.playerName:upper())
end)
game:watch("paused", function(paused, before, state)
  print(not paused, before, state.score + 2)
end)
local watch = game.watch
watch(game, "playerName", function(name, oldName, state)
  print(name:upper(), oldName, state.paused)
end)
game:update(function(state)
  state.score += 1
end)
stop()

local function shadow()
  local ECS = { system = function(value: number) return value end }
  local ordinary = ECS.system(7)
  local store = function(value: string) return value end
  local text = store("local")
  return ordinary, text
end
return { world = world, visible = visible, shadow = shadow }
'''


def fixture():
    return {
        "version": 1, "revision": 1, "entry": "main.tua", "definitions": "",
        "domainProjection": "native-context",
        "sources": {
            "main.tua": MAIN, "facade.tua": FACADE,
            "components.luau": COMPONENTS, "state.luau": STATE,
        },
        "edges": [
            {"from": "main.tua", "literal": "facade", "to": "facade.tua"},
            {"from": "facade.tua", "literal": "components", "to": "components.luau"},
            {"from": "facade.tua", "literal": "state", "to": "state.luau"},
        ],
        "queries": [
            query(MAIN, "systemPosition", "position.x +=", len("position."), True),
            query(MAIN, "systemVelocity", "velocity.dx * dt", len("velocity."), True),
            query(MAIN, "systemDt", "* dt", len("* d")),
            query(MAIN, "systemId", "print(id, position.label", len("print(i")),
            query(MAIN, "queryVelocity", "print(id, velocity.enabled", len("print(id, velocity.en"), True),
            query(MAIN, "queryPosition", "velocity.enabled, position.label", len("velocity.enabled, position.la"), True),
            query(MAIN, "queryId", "print(id, velocity.enabled", len("print(i")),
            query(MAIN, "systemQueryPosition", "position.x + 1", len("position."), True),
            query(MAIN, "storeScore", "print(score +", len("print(sc")),
            query(MAIN, "storePrevious", "previous, state.playerName", 1),
            query(MAIN, "storeState", "state.playerName", len("state.pl"), True),
            query(MAIN, "storePaused", "not paused", len("not p")),
            query(MAIN, "storeBefore", "before, state.score", 1),
            query(MAIN, "storeName", "name:upper()", 1),
            query(MAIN, "storeOldName", "oldName, state.paused", 1),
            query(MAIN, "storeStateAlias", "state.paused", len("state.pa"), True),
            query(MAIN, "shadowEcs", "return ordinary, text", len("return ord")),
            query(MAIN, "shadowStore", "return ordinary, text", len("return ordinary, te")),
        ],
    }


def check_positive(result):
    assert result["status"] == "checked" and not result["diagnostics"], result
    queries = {item["id"]: item for item in result["queries"]}
    for name, ty in {
        "systemPosition": "number", "systemVelocity": "number", "systemDt": "number",
        "systemId": "number", "queryVelocity": "boolean", "queryPosition": "string",
        "queryId": "number", "systemQueryPosition": "number",
        "storeScore": "number", "storePrevious": "number", "storeState": "string",
        "storePaused": "boolean", "storeBefore": "boolean", "storeName": "string",
        "storeOldName": "string", "storeStateAlias": "boolean",
        "shadowEcs": "number", "shadowStore": "string",
    }.items():
        assert queries[name]["type"] == ty, (name, queries[name])
    position = {"label": "string", "x": "number"}
    velocity = {"dx": "number", "enabled": "boolean"}
    state = {"score": "number", "paused": "boolean", "playerName": "string"}
    for names, expected in (
        (("systemPosition", "queryPosition", "systemQueryPosition"), position),
        (("systemVelocity", "queryVelocity"), velocity),
        (("storeState", "storeStateAlias"), state),
    ):
        for name in names:
            assert queries[name]["completions"] == expected, (name, queries[name])
    # No generated positions or annotations: the binding points to the
    # authored lambda parameter, and hover agrees with the local's type.
    for name in ("queryId", "storePaused", "storeBefore", "storeName", "storeOldName"):
        binding = queries[name]["binding"]
        assert binding and binding["type"] == queries[name]["type"], queries[name]
        start, end = binding["span"]["start"], binding["span"]["end"]
        assert start[0] == end[0]
        assert MAIN.splitlines()[start[0]][start[1]:end[1]].isidentifier(), binding
    return queries


def check_negative(native, base):
    tests = {
        "ecsWrongFirst": ("position.x +=", "position.dx +=", "dx"),
        "ecsWrongSecond": ("velocity.dx * dt", "velocity.x * dt", "x"),
        "ecsExplicitDt": ("velocity, dt)", "velocity, dt: string)", "number"),
        "queryWrongOrder": ("print(id, velocity.enabled", "print(id, velocity.label", "label"),
        "queryWrongArgs": ("visible:each(function(id, velocity, position)", "visible:each(function(id: string, velocity, position)", "number"),
        "storeBadKey": ('watch("score",', 'watch("unlisted",', "Unknown Store key"),
        "storeWrongField": ("state.playerName:upper()", "state.unlisted:upper()", "unlisted"),
        "storeInvalidValue": ("score + 1", "score:upper()", "upper"),
        "storeExplicitParameter": ("function(paused, before, state)", "function(paused: string, before, state)", "boolean"),
    }
    negatives = {}
    for name, (before, after, expected) in tests.items():
        assert before in MAIN
        item = copy.deepcopy(base)
        item["sources"]["main.tua"] = MAIN.replace(before, after, 1)
        item["queries"] = []
        result = native(item)
        assert result["status"] == "checked" and result["diagnostics"], (name, result)
        assert any(expected in error["message"] for error in result["diagnostics"]), (name, result)
        assert all(error["module"] == "main.tua" for error in result["diagnostics"]), (name, result)
        negatives[name] = result
    key_error = next(err for err in negatives["storeBadKey"]["diagnostics"] if "Unknown Store key" in err["message"])
    start, end = key_error["span"]["start"], key_error["span"]["end"]
    source = MAIN.replace(*tests["storeBadKey"][:2], 1)
    assert start[0] == end[0] and source.splitlines()[start[0]][start[1]:end[1]] == '"unlisted"', key_error
    return negatives


class SessionNative(Native):
    """Same C ABI; only the Frontend session lifetime changes."""

    def __enter__(self):
        self.lib.tua_luau_spike_session_new.restype = ctypes.c_void_p
        self.lib.tua_luau_spike_session_free.argtypes = [ctypes.c_void_p]
        self.lib.tua_luau_spike_session_analyze.argtypes = [
            ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p,
        ]
        self.lib.tua_luau_spike_session_analyze.restype = ctypes.c_void_p
        self.handle = self.lib.tua_luau_spike_session_new()
        assert self.handle
        return self

    def __exit__(self, *exc):
        self.lib.tua_luau_spike_session_free(self.handle)

    def __call__(self, request, cancelled=False):
        data = json.dumps(request).encode()
        token = self.lib.tua_luau_spike_cancellation_new()
        assert token
        try:
            if cancelled:
                self.lib.tua_luau_spike_cancel(token)
            result = self.lib.tua_luau_spike_session_analyze(self.handle, data, len(data), token)
            assert result
            try:
                return json.loads(ctypes.string_at(result))
            finally:
                self.lib.tua_luau_spike_free(result)
        finally:
            self.lib.tua_luau_spike_cancellation_free(token)


def check_session(library, base, edited):
    base = copy.deepcopy(base)
    edited = copy.deepcopy(edited)
    base["metrics"] = edited["metrics"] = True
    # Keep a disconnected authored module in the immutable snapshot; a domain
    # edit must not require rechecking it or a new Frontend/projection.
    base["sources"]["unrelated.luau"] = edited["sources"]["unrelated.luau"] = "--!strict\nreturn 7\n"
    with SessionNative(library) as session:
        cold = session(base)
        check_positive(cold)
        warm = session(base)
        assert warm["metrics"]["validatedModules"] == 0, warm["metrics"]
        assert not warm["metrics"]["checkedModules"], warm["metrics"]
        edit = session(edited)
        assert edit["revision"] == 2 and edit["diagnostics"], edit
        updated = {q["id"]: q for q in edit["queries"]}
        assert updated["storePrevious"]["type"] == "string", updated
        metrics = edit["metrics"]
        assert metrics["validatedModules"] == 1, metrics
        assert not metrics["projectionRecomputed"] and not metrics["frontendRebuilt"], metrics
        assert set(metrics["checkedModules"]) == {"state.luau", "facade.tua", "main.tua"}, metrics
        assert session(base)["status"] == "stale"
        restored = copy.deepcopy(base)
        restored["revision"] = 3
        assert session(restored, cancelled=True)["status"] == "cancelled"
        recovered = session(restored)
        check_positive(recovered)
        assert cold["queries"] == recovered["queries"]
    return {key: result["metrics"] for key, result in (
        ("cold", cold), ("warm", warm), ("edit", edit), ("recovered", recovered)
    )}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--unpatched", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    native = Native(args.library)
    control = Native(args.unpatched)
    base = fixture()
    valid = native(base)
    check_positive(valid)
    # Same hooks/declarations and adapter, but unmodified upstream solver
    # lacks the early expected-argument hook. A real body error demonstrates
    # late infer/typeCheck alone did NOT solve contextual inference.
    without_early = control(base)
    assert without_early["status"] == "checked" and without_early["diagnostics"], without_early
    control_types = {q["id"]: q["type"] for q in without_early["queries"]}
    assert control_types["storePrevious"] != "number", control_types
    # In modes without the optional interface, the patch is behaviorally
    # inert: ordinary upstream semantics and pre-existing native ECS agree.
    ordinary = request()
    assert native(ordinary) == control(ordinary)
    previous_magic = single_component()
    assert native(previous_magic) == control(previous_magic)
    invalid = check_negative(native, base)
    # A changed dependency is analyzed with the updated schema, not a
    # globally cached callback expectation from the prior owned result.
    edited = copy.deepcopy(base)
    edited["revision"] = 2
    edited["sources"]["state.luau"] = STATE.replace('score = 0', 'score = "zero"')
    edit = native(edited)
    assert edit["revision"] == 2 and edit["diagnostics"], edit
    updated = {q["id"]: q for q in edit["queries"]}
    assert updated["storePrevious"]["type"] == "string", updated
    assert native(base) == valid
    assert native(edited, cancelled=True)["status"] == "cancelled"
    session_metrics = check_session(args.library, base, edited)
    report = {
        "sessionMetrics": session_metrics,
        "librarySha256": hashlib.sha256(args.library.read_bytes()).hexdigest(),
        "unpatchedLibrarySha256": hashlib.sha256(args.unpatched.read_bytes()).hexdigest(),
        "valid": valid, "withoutEarlyHook": without_early, "invalid": invalid, "edited": edit,
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("Native ECS ordered contexts/Store key-dependent contexts; types, completions, authored bindings, "
          "negatives, alias/shadow, module edit, cancellation and unmodified control passed")


if __name__ == "__main__":
    main()
