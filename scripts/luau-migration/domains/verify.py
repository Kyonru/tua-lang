#!/usr/bin/env python3
"""Exercise domain-projected signatures with the pinned upstream new solver.

These selected source ranges and schema facts are explicit test inputs, not a
production domain resolver. Only generated analysis copies are transformed.
"""

import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess


HERE = Path(__file__).resolve().parent
FIXTURES = HERE / "fixtures"


def replace_once(source, original, replacement):
    assert source.count(original) == 1, original
    return source.replace(original, replacement, 1)


def require_markers(text, markers):
    for marker in markers:
        assert marker in text, (marker, text)


def analyze(server, root, definition, entry, log, expect):
    result = subprocess.run(
        [
            server,
            "analyze",
            "--platform",
            "standard",
            "--flag:LuauSolverV2=true",
            "--definitions",
            f"@tua={definition}",
            "--annotate",
            entry,
        ],
        cwd=root,
        capture_output=True,
        text=True,
        timeout=30,
    )
    log.write_text(result.stdout + result.stderr)
    assert result.returncode == expect, (result.returncode, expect, log)
    print(f"{log.name}: exit {result.returncode}; SHA-256 {hashlib.sha256(log.read_bytes()).hexdigest()}")
    return result.stdout + result.stderr


def run(server, out):
    out.mkdir(parents=True, exist_ok=False)
    ecs = out / "ecs"
    shutil.copytree(FIXTURES / "ecs", ecs)
    # Upstream generic return/index relationships infer successfully, but
    # the generic input value type reduces to never during add inference.
    generic = analyze(
        server, ecs, "generic-add.d.luau", "initial.luau",
        out / "ecs-generic-add.log", 1,
    )
    require_markers(generic, ["Expected this to be unreachable", "attached:PositionPayload"])
    initial = analyze(
        server, ecs, "host.d.luau", "initial.luau",
        out / "ecs-initial.log", 0,
    )
    require_markers(
        initial,
        [
            "attached:PositionPayload",
            "position:PositionPayload?",
            "readVelocity:(number)->(VelocityPayload?)",
            "function(entity:number,position:PositionPayload,velocity:VelocityPayload,dt:number)",
            "function(entity:number,position:PositionPayload,velocity:VelocityPayload)",
        ],
    )

    # The naive declaration gives the wrong callback type for this valid
    # authoring pattern. Its array union can't represent runtime list order.
    wrong = analyze(
        server, ecs, "host.d.luau", "main.luau",
        out / "ecs-naive-reverse.log", 1,
    )
    require_markers(wrong, ["Key 'x' not found in table 'VelocityPayload'"])
    unsafe = analyze(
        server, ecs, "host.d.luau", "unsafe-order.luau",
        out / "ecs-unsafe-order.log", 0,
    )
    require_markers(unsafe, ["position:PositionPayload,velocity:VelocityPayload"])

    # Proof of a source-backed, per-list signature SELECTOR. These ranges are
    # checked-in fixture facts from already inspected syntax/identity; the
    # production adapter must supply them from its shared resolver, never
    # use a source-string heuristic.
    source = (ecs / "main.luau").read_text()
    analysis_copy = replace_once(
        source, "ECS.system(world, { Velocity, Position },",
        "__tua_m1_system_vp(world, { Velocity, Position },",
    )
    analysis_copy = replace_once(
        analysis_copy, "world:query({ Velocity, Position })",
        "__tua_m1_query_vp(world, { Velocity, Position })",
    )
    (ecs / "projected.luau").write_text(analysis_copy)
    wrapper_result = analyze(
        server, ecs, "host.d.luau", "projected.luau",
        out / "ecs-wrapper-blocked.log", 1,
    )
    require_markers(
        wrapper_result,
        [
            "findVelocity(entity: number): nil",
            "Expected this to be 'nil', but got 'VelocityPayload?'",
        ],
    )

    # Isolate independent successful reader and callback proofs. Keep the
    # original wrapper fixture and its failure above; this is NOT a substitute
    # for the required unannotated nullable wrapper parity.
    wrapper = """local function findVelocity(entity: number)
  local velocity = readVelocity(entity)
  if velocity and velocity.dx < 0 then
    return nil
  end
  return velocity
end
local velocity = findVelocity(id)"""
    direct = replace_once(analysis_copy, wrapper, "local velocity = readVelocity(id)")
    direct = replace_once(direct, "findVelocity = findVelocity, ", "")
    (ecs / "projected-direct.luau").write_text(direct)
    projected = analyze(
        server, ecs, "host.d.luau", "projected-direct.luau",
        out / "ecs-project-direct.log", 0,
    )
    require_markers(
        projected,
        [
            "Position:Component<'Position'>",
            "Velocity:Component<'Velocity'>",
            "attached:PositionPayload",
            "position:PositionPayload?",
            "velocity:VelocityPayload?",
            "function(entity:number,position:PositionPayload,velocity:VelocityPayload,dt:number)",
            "function(entity:number,velocity:VelocityPayload,position:PositionPayload,dt:number)",
            "function(entity:number,velocity:VelocityPayload,position:PositionPayload)",
            "removed:PositionPayload?",
        ],
    )
    negative = analyze(
        server, ecs, "host.d.luau", "negative.luau", out / "ecs-negative.log", 1,
    )
    require_markers(negative, ["overloads", "nil", "dx", "string", "number"])
    unsafe_source = (ecs / "unsafe-order.luau").read_text()
    (ecs / "unsafe-order-projected.luau").write_text(
        replace_once(
            unsafe_source, "ECS.system(world, { Velocity, Position },",
            "__tua_m1_system_vp(world, { Velocity, Position },",
        )
    )
    rejected = analyze(
        server, ecs, "host.d.luau", "unsafe-order-projected.luau",
        out / "ecs-projected-unsafe-negative.log", 1,
    )
    require_markers(rejected, ["VelocityPayload", "PositionPayload", "x", "dx"])

    signals = out / "signals"
    shutil.copytree(FIXTURES / "signals", signals)
    first = analyze(
        server, signals, "first-pass.d.luau", "emitters.luau",
        out / "signals-inference.log", 0,
    )
    # Actual upstream local/return inference supports the payload fact.
    # The projection fixture writes this known bool/number and string schema
    # as ordinary overloads, rather than using a user-defined type function.
    require_markers(first, ["dead:boolean", "game:emit('changed', dead, 4)", "menu:emit('changed', 'pause')"])
    buses = (signals / "buses.luau").read_text()
    buses = replace_once(buses, "local game = signal()", "local game = __tua_m1_game_bus()")
    buses = replace_once(buses, "local menu = signal()", "local menu = __tua_m1_menu_bus()")
    (signals / "buses.luau").write_text(buses)
    overloaded = analyze(
        server, signals, "projected.d.luau", "listeners.luau",
        out / "signals-overload-context-blocked.log", 1,
    )
    require_markers(overloaded, ["damage:unknown", "amount:unknown", "Expected this to be 'number'"])
    indexed = analyze(
        server, signals, "index.d.luau", "listeners.luau",
        out / "signals-generic-index-blocked.log", 1,
    )
    require_markers(indexed, ["Expected this to be unreachable", "amount:unknown"])

    # Otherwise-identical source, but the proven bus+event identity selects
    # a monomorphic signature rather than an overloaded callback context.
    listeners_source = (signals / "listeners.luau").read_text()
    listeners_source = replace_once(listeners_source, 'game:on("player.hit",', '__tua_m1_game_on_hit(game, "player.hit",')
    listeners_source = replace_once(listeners_source, 'game:on("changed",', '__tua_m1_game_on_changed(game, "changed",')
    (signals / "listeners-projected.luau").write_text(listeners_source)
    listeners = analyze(
        server, signals, "projected.d.luau", "listeners-projected.luau",
        out / "signals-projected-listeners.log", 0,
    )
    require_markers(
        listeners,
        [
            "game:GameBus",
            "menu:MenuBus",
            "function(target:Player,damage:number)",
            "function(dead:boolean,amount:number)",
            "function(reason:string)",
        ],
    )
    analyze(
        server, signals, "projected.d.luau", "emitters.luau",
        out / "signals-projected-emitters.log", 0,
    )
    negative_source = (signals / "negative.luau").read_text()
    negative_source = replace_once(negative_source, 'game:on("changed",', '__tua_m1_game_on_changed(game, "changed",')
    (signals / "negative-projected.luau").write_text(negative_source)
    negative = analyze(
        server, signals, "projected.d.luau", "negative-projected.luau",
        out / "signals-negative.log", 1,
    )
    require_markers(negative, ["boolean", "string", "number"])
    print("Domain projection feasibility: selected contracts pass; production extraction, identity and parity remain open")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    run(str(args.server.resolve()), args.out.resolve())
