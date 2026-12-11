#!/usr/bin/env python3
"""Exercise trusted ECS MagicFunction hooks through the native snapshot adapter."""

import argparse
import copy
import json
from pathlib import Path

from verify import Native, query, request


COMPONENTS = '''--!strict
export type Label = string
local factory = ECS.component
local Position = factory("Position", { x = "number", label = "Label" })
local Velocity = ECS.component("Velocity", { dx = "number", enabled = "boolean" })
return { Position = Position, Velocity = Velocity }
'''
REEXPORT = '''--!strict
local C = require("components")
return { nested = C }
'''
MAIN = '''--!strict
local Components = require("./reexport").nested
local world = ECS.world()
local id = world:create()
local added = world:add(id, Components.Position, { x = 1, label = "ready" })
local x = added.x
local label = added.label
local position = world:get(id, Components.Position)
if position then
  position.x += 1
end
local readVelocity = world:reader(Components.Velocity)
local velocity = readVelocity(id)
if velocity then
  local enabled = velocity.enabled
  print(enabled)
end
local removed = world:remove(id, Components.Velocity)
if removed then
  print(removed.dx)
end
local function shadow()
  local ECS = { component = function(name: string) return name end }
  local plain = ECS.component("plain scene")
  return plain
end
return { x = x, label = label, velocity = velocity, shadow = shadow() }
'''


def fixture():
    base = request()
    base["domainProjection"] = "native-ecs"
    base["sources"] = {"main.tua": MAIN, "components.luau": COMPONENTS, "reexport.tua": REEXPORT}
    base["edges"] = [
        {"from": "main.tua", "literal": "./reexport", "to": "reexport.tua"},
        {"from": "reexport.tua", "literal": "components", "to": "components.luau"},
    ]
    base["queries"] = [
        query(MAIN, "number", "added.x", len("added."), True),
        query(MAIN, "string", "added.label", len("added.la"), True),
        query(MAIN, "guard", "position.x", len("position."), True),
        query(MAIN, "reader", "velocity.enabled", len("velocity.en"), True),
        query(MAIN, "removed", "removed.dx", len("removed.d")),
        query(MAIN, "shadow", "return plain", len("return pl")),
    ]
    return base


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    native = Native(args.library)
    base = fixture()
    valid = native(base)
    assert valid["status"] == "checked" and not valid["diagnostics"], valid
    results = {item["id"]: item for item in valid["queries"]}
    for name, expected in {
        "number": "number", "string": "string", "guard": "number", "reader": "boolean",
        "removed": "number", "shadow": "string",
    }.items():
        assert results[name]["type"] == expected, results
    assert results["number"]["completions"]["label"] == "string", results
    assert results["reader"]["completions"]["dx"] == "number", results

    negatives = []
    for replacement, expected in [
        (('x = 1, label = "ready"', 'x = "wrong", label = "ready"'), "number"),
        (('added.x', 'added.dx'), "dx"),
        (('velocity.enabled', 'velocity.label'), "label"),
    ]:
        candidate = copy.deepcopy(base)
        candidate["sources"]["main.tua"] = MAIN.replace(*replacement)
        candidate["queries"] = []
        invalid = native(candidate)
        assert invalid["status"] == "checked" and invalid["diagnostics"], invalid
        assert any(expected in error["message"] for error in invalid["diagnostics"]), invalid
        negatives.append(invalid)
    invalid_schema = copy.deepcopy(base)
    invalid_schema["sources"]["components.luau"] = COMPONENTS.replace('"Label"', '"NoSuchType"')
    invalid_schema["queries"] = []
    bad = native(invalid_schema)
    assert any("Unknown ECS schema type" in error["message"] for error in bad["diagnostics"]), bad

    # Truly dynamic, unknown schemas retain their declared boundary rather
    # than inventing static fields. The fixture never evaluates game code.
    dynamic = copy.deepcopy(base)
    dynamic["sources"] = {"main.tua": '''--!strict
local function getDynamic(schema: { [string]: string })
  local component = ECS.component("Dynamic", schema)
  local world = ECS.world()
  local payload = world:get(world:create(), component)
  return payload
end
return getDynamic
'''}
    dynamic["edges"] = []
    dynamic["queries"] = [query(dynamic["sources"]["main.tua"], "unknown", "return payload", len("return p"))]
    fallback = native(dynamic)
    assert fallback["status"] == "checked" and not fallback["diagnostics"], fallback
    assert fallback["queries"][0]["type"] == "unknown", fallback

    args.output.write_text(json.dumps({"valid": valid, "invalid": negatives, "badSchema": bad, "dynamic": fallback}, indent=2) + "\n")
    print("Native ECS schema/payload get/add/reader/remove, alias, cross-module type, shadow and actual Luau typeCheck passed")


if __name__ == "__main__":
    main()
