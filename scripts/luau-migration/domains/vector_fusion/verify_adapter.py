#!/usr/bin/env python3
"""Actual v2 checked Vec2 recipes and native target syntax composition."""
from __future__ import annotations
import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import sys

from verify_native import ROOT, SOURCE, COMPOUND, IMPORTED, PROVIDER, CONTROLS
sys.path.insert(0, str(ROOT / "scripts/luau-migration/analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial

COMPOSED = """local a: Vec2 = vec2(1, 2)
local b = vec2(3, 4)
local c: Vec2 = (a + b * 0x2) :: Vec2
local obj = { p = a, v = b }
local d: Vec2 = obj.p + obj.v * (0b10 :: number)
a += b * 0x2
obj.p += obj.v * 0b10
assert(c.x == 7 and d.y == 10 and a.x == 7 and obj.p.x == 7)
print("composition-ok")
"""
ECS_VECTOR = """local Position = ECS.component("Position", { value = "Vec2" })
local Velocity = ECS.component("Velocity", { value = "Vec2" })
local world = ECS.world()
local entity = world:create()
world:add(entity, Position, { value = vec2(1, 2) })
world:add(entity, Velocity, { value = vec2(3, 4) })
local movement = ECS.system(world, { Position, Velocity }, function(_, position, velocity, dt)
  position.value += velocity.value * dt
end)
movement:update(2)
local read = world:reader(Position)
local position = read(entity)
assert(position and position.value.x == 7 and position.value.y == 10)
print("ecs-vector-ok")
"""
CONTINUE = """local v = vec2(3, 4)
local p = vec2(1, 2)
for i = 1, 2 do
  local obj = { p = p, v = v }
  local current = obj.p + obj.v
  if i == 1 then
    continue
  end
  p += current * 0x2
end
assert(p.x == 9 and p.y == 14)
print("continue-ok")
"""


def compose(library, source, facts, annotations=False):
    function = library.tua_luau_lowering_plan_with_fusions
    function.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_bool]
    function.restype = ctypes.c_void_p
    free = library.tua_luau_spike_free
    free.argtypes = [ctypes.c_void_p]
    free.restype = None
    raw, payload = source.encode(), json.dumps(facts).encode()
    pointer = function(raw, len(raw), payload, len(payload), annotations)
    assert pointer
    try:
        plan = json.loads(ctypes.string_at(pointer))
    finally:
        free(pointer)
    assert plan["status"] == "checked" and not plan["diagnostics"], plan
    cursor = 0
    result = bytearray()
    for operation in plan["operations"]:
        begin, end = operation["range"]
        assert cursor <= begin <= end <= len(raw)
        result += raw[cursor:begin]
        for part in operation["segments"]:
            if "copy" in part:
                a, b = part["copy"]
                assert begin <= a < b <= end
                result += raw[a:b]
            else:
                result += part["text"].encode()
        cursor = end
    result += raw[cursor:]
    return plan, result.decode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--definitions", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    definitions = args.definitions.read_text()
    library = ctypes.CDLL(str(args.library.resolve()))
    report = {}
    with Session(args.library) as session:
        request = initial({"main.tua": SOURCE, "unrelated.luau": "return 1"}, "main.tua", [], definitions=definitions)
        request["nativeDomains"] = ["game", "love"]
        request["allowIncomplete"] = False
        def checked(label, request):
            result = report[label] = session(request)
            assert result["status"] == "checked" and not result["diagnostics"], result
            return result
        cold = checked("cold", request)
        assert cold["metrics"]["checkedModules"] == ["main.tua"] and cold["metrics"]["vectorFusionCaptured"]
        facts = cold["vectorFusions"]
        assert len(facts["operations"]) == 4
        def next_request(revision, base, source=None, queries=None):
            request = delta(revision, base)
            request.update({"entry": "main.tua", "queries": queries or [], "allowIncomplete": False})
            if source is not None:
                request["sourceChanges"] = {"main.tua": {"version": 20 + revision, "text": source}}
            return request
        warm = checked("warm", next_request(1, 1))
        assert not warm["metrics"]["checkedModules"] and "vectorFusionCaptured" not in warm["metrics"] and warm["vectorFusions"] == facts
        cursor = checked("cursor", next_request(1, 1, queries=[{"id": "hover", "line": 3, "column": 16, "complete": False}]))
        assert "vectorFusions" not in cursor
        editor = next_request(1, 1)
        editor["allowIncomplete"] = True
        assert "vectorFusions" not in checked("editorDiagnostic", editor)
        overlay = "-- 🧪 authored\r\n" + SOURCE.replace("local dt = 2", "local dt = 3").replace("\n", "\r\n")
        edited = checked("overlay", next_request(2, 1, overlay))
        assert edited["metrics"]["checkedModules"] == ["main.tua"] and edited["vectorFusions"]["operations"][0]["span"]["start"][0] == facts["operations"][0]["span"]["start"][0] + 1
        restored = checked("restored", next_request(3, 2, SOURCE))
        assert restored["vectorFusions"] == facts
        for i, (label, source) in enumerate({"compound": COMPOUND, "composition": COMPOSED, "continue": CONTINUE, **CONTROLS}.items(), 4):
            answer = checked(label, next_request(i, i - 1, source))
            if label in CONTROLS:
                assert "vectorFusions" not in answer, answer
            else:
                plan, output = compose(library, source, answer["vectorFusions"], annotations=True)
                report[label]["actualPlan"] = plan
                report[label]["actualOutput"] = output
                assert "__tua_vecfusion_ctor_" in output and "+=" not in output
                assert any(segment.get("kind") == "vector-fusion" and segment.get("span") for operation in plan["operations"] for segment in operation["segments"])
                assert any(operation["kind"] == "runtime-prelude" and any(segment.get("kind") == "vector-fusion" and segment.get("anchor") is None for segment in operation["segments"]) for operation in plan["operations"])
        revision = 4 + 3 + len(CONTROLS)
        request = next_request(revision, revision - 1, IMPORTED)
        request["sourceChanges"]["provider.luau"] = {"version": 90, "text": PROVIDER}
        request["edgeChanges"] = [{"from": "main.tua", "literal": "provider", "to": "provider.luau"}]
        imported = checked("imported", request)
        assert set(imported["metrics"]["checkedModules"]) == {"main.tua", "provider.luau"} and len(imported["vectorFusions"]["operations"]) == 1
    mixed_source = """-- 🧪 mixed source
local bus = signal()
bus:emit("tick", vec2(1, 2))
local p = vec2(3, 4)
bus:on("tick", function(v)
  local result = p + v * 2
  assert(result.x == 5)
end)
return p
"""
    with Session(args.library) as mixed:
        request = initial({"main.tua": mixed_source}, "main.tua", [], definitions=definitions, projection="signals-index")
        request["nativeDomains"] = ["game", "love"]
        request["allowIncomplete"] = False
        answer = report["mixedSignal"] = mixed(request)
        assert answer["status"] == "checked" and not answer["diagnostics"], answer
        operations = answer["vectorFusions"]["operations"]
        assert len(operations) == 1 and operations[0]["span"] == {"start": [5, 17], "end": [5, 26]}, operations
        plan, output = compose(library, mixed_source, answer["vectorFusions"])
        assert "p.x" in output and "v.x" in output and "__TuaM1Domain" not in output
        report["mixedSignal"]["actualPlan"] = plan
    with Session(args.library) as ecs:
        request = initial({"main.tua": ECS_VECTOR}, "main.tua", [], definitions=definitions)
        request["nativeDomains"] = ["game", "love", "ecs"]
        request["allowIncomplete"] = False
        answer = report["ecsVector"] = ecs(request)
        assert answer["status"] == "checked" and not answer["diagnostics"], answer
        assert len(answer["vectorFusions"]["operations"]) == 1
        plan, output = compose(library, ECS_VECTOR, answer["vectorFusions"])
        assert "position.value +=" not in output and "__tua_vecfusion_ctor_" in output
        report["ecsVector"]["actualPlan"] = plan
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual v2 confirmed Vec2 recipe cache and native syntax ABI:", hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
