#!/usr/bin/env python3
"""Exact ordinary cursor response parity without unused entry occurrence inventory."""
import argparse
import copy
import json
from pathlib import Path
from statistics import median
from time import monotonic_ns

from verify_delta import Session, delta
from verify_editor_intelligence import initial, query

USAGE = {"valueUses", "typeUses", "globalUses", "iteratorUses", "importBindings", "imports"}
OBSERVATION = {"metrics", "usageFactsIncluded"}


def equivalent(full, minimal):
    assert full["status"] == minimal["status"] == "checked", (full, minimal)
    assert minimal["usageFactsIncluded"] is False, minimal
    assert full.get("usageFactsIncluded", True) is True, full
    assert not (USAGE & minimal.keys()), minimal
    # All actual cursor, diagnostic, asset/shader/Signal, and provenance
    # fields except the *explicitly omitted inventory* remain exact.
    def facts(result):
        result = copy.deepcopy({k: v for k, v in result.items() if k not in USAGE | OBSERVATION})
        stats = result.get("domainProjectionStats", {})
        for key in ("projectionMicros", "modulesReused", "modulesScanned", "scannedModules"):
            stats.pop(key, None)
        return result
    assert facts(full) == facts(minimal), (full, minimal)


def warm(entry, queries, minimal):
    result = delta(1, 1)
    result.update(entry=entry, queries=queries, allowIncomplete=True)
    if minimal:
        result["includeUsageFacts"] = False
    return result


def check_cases(library, sources, queries, definitions="", native_domains=None, projection="", edges=None, extra=None):
    first = initial(sources, "main.tua", queries, definitions=definitions,
                    projection=projection, edges=edges)
    first["nativeDomains"] = native_domains or []
    first.update(extra or {})
    report = {}
    with Session(library) as native:
        full = native(first)
        assert full["status"] == "checked", full
        assert "valueUses" in full and "imports" in full, full
        small = native(warm("main.tua", queries, True))
        equivalent(full, small)
        assert small["metrics"]["preparedSnapshotReused"] is True, small["metrics"]
        assert small["metrics"]["checkedModules"] == [], small["metrics"]
        full_again = native(warm("main.tua", queries, False))
        equivalent(full_again, small)
        for key in USAGE:
            assert full_again.get(key) == full.get(key), (key, full_again, full)
        report.update(full=full, minimal=small, restoredFull=full_again)
    with Session(library) as native:
        minimal_first = copy.deepcopy(first)
        minimal_first["includeUsageFacts"] = False
        row = native(minimal_first)
        equivalent(full, row)
        report["minimalCold"] = row
    return report


def verify_cancelled_inlays(library):
    entry = "main.tua"
    source = ['local Dep = require("./dep")']
    for block in range(60):
        source.append("do")
        for local in range(30):
            source.append(f"    local value{local} = Dep.value + {block}")
            source.append(f"    print(value{local})")
        source.append("end")
    source.extend(("return Dep.value", ""))
    queries = [
        {
            "id": f"hint-{line}", "line": 0, "column": 0, "complete": False,
            "operation": "inlay-hints",
            "range": {"start": [line, 0], "end": [len(source) - 1, 0]},
        }
        for line in range(64)
    ]
    seed = initial({entry: "\n".join(source), "dep.luau": "return { value = 42 }\n"},
                   entry, queries[:1], projection="signals-index",
                   edges=[{"from": entry, "literal": "./dep", "to": "dep.luau"}])
    with Session(library) as native:
        first = native(seed)
        assert first["status"] == "checked" and first["queries"][0]["details"]["hints"]
        for delay in (0.020, 0.008, 0.030):
            cancelled = native(warm(entry, queries, True), cancel_after=delay)
            if cancelled["status"] != "cancelled" or not cancelled["metrics"].get("preparedSnapshotReused"):
                continue
            assert not cancelled["queries"] and not cancelled["diagnostics"], cancelled
            resumed = native(warm(entry, queries[:1], True))
            assert resumed["status"] == "checked" and resumed["queries"] == first["queries"]
            assert not resumed["metrics"]["frontendRebuilt"] and not resumed["metrics"]["checkedModules"], resumed["metrics"]
            return {"cancelled": cancelled["metrics"], "resumed": resumed["metrics"]}
    raise AssertionError("did not observe cancellation during retained inlay analysis")


def verify(library, definitions_path=None):
    source = """local dep = require("./dep")
local actor: dep.Actor = dep.actor
local score = actor.hp
local name = actor.name
local amount = dep.attack(score)
return amount
"""
    dep = """export type Actor = {hp: number, name: string}
local actor: Actor = {hp = 7, name = "Ada"}
local function attack(amount: number): number
    return amount
end
return {actor = actor, attack = attack}
"""
    member = query(source, "member", "actor.name", len("actor."))
    member["complete"] = True
    path = query(source, "path", "./dep", len("./d"))
    path["complete"] = True
    queries = [
        member, path,
        query(source, "hover", "actor.hp", len("actor.h")),
        query(source, "definition", "actor.hp", len("actor.h"), "definition"),
        query(source, "type", "dep.Actor", len("dep.Act"), "type-definition"),
        query(source, "signature", "dep.attack(score)", len("dep.attack("), "signature"),
        {"id": "symbols", "line": 0, "column": 0, "complete": False, "operation": "document-symbols"},
        {"id": "folding", "line": 0, "column": 0, "complete": False, "operation": "folding-ranges"},
        {"id": "inlays", "line": 0, "column": 0, "complete": False, "operation": "inlay-hints",
         "range": {"start": [0, 0], "end": [6, 0]}},
    ]
    report = {"ordinary": check_cases(library, {"main.tua": source, "dep.luau": dep}, queries,
                                     edges=[{"from":"main.tua","literal":"./dep","to":"dep.luau"}])}
    report["cancelledInlays"] = verify_cancelled_inlays(library)
    facts = {item["id"]: item for item in report["ordinary"]["minimal"]["queries"]}
    assert facts["member"]["completions"] == {"hp": "number", "name": "string"}
    assert facts["hover"]["type"] == "number"
    assert facts["path"]["requireContext"]["prefix"] == "./d"
    assert facts["definition"]["details"]["locations"] and facts["inlays"]["details"]["hints"]

    signal = """local bus = signal()
bus:emit("score", {hp = 7})
bus:on("score", function(payload)
    local hp = payload.hp
    print(hp)
end)
"""
    hover = query(signal, "payload", "payload.hp", len("payload.h"))
    signature = query(signal, "signature", 'bus:on("score", ', len('bus:on("score", '), "signature")
    completion = query(signal, "fields", "payload.hp", len("payload."))
    completion["complete"] = True
    report["signal"] = check_cases(library, {"main.tua": signal}, [hover, signature, completion],
                                   definitions="declare function signal(): {}\n", projection="signals-index")
    result = {item["id"]: item for item in report["signal"]["minimal"]["queries"]}
    assert result["payload"]["type"] == "number" and result["fields"]["completions"]["hp"] == "number"
    assert result["signature"]["details"]["signatures"]

    # Use the actual generated project catalog, not fabricated library
    # shapes, to prove the omitted inventory is independent of loader facts.
    if definitions_path:
        asset_source = 'local image = love.graphics.newImage("sprites/hero.png")\nlocal width = image:getWidth()\nreturn width\n'
        hover = query(asset_source, "asset", "sprites/hero.png", 5, "definition")
        width = query(asset_source, "width", "image:getWidth()", len("image:getW"))
        report["asset"] = check_cases(library, {"main.tua": asset_source}, [hover, width],
                                      definitions=definitions_path.read_text(), native_domains=["love", "game", "ecs", "store"],
                                      projection="signals-index")
        assert report["asset"]["minimal"]["assetLoaders"], report["asset"]["minimal"]

    bad_cases = [
        ("no-queries", [], True),
        ("strict", [member], False),
        ("semantic-tokens", [{"id":"tokens","line":0,"column":0,"complete":False,
                              "operation":"semantic-tokens"}], True),
        ("code-actions", [{"id":"actions","line":0,"column":0,"complete":False,
                           "operation":"code-actions"}], True),
    ]
    report["rejected"] = {}
    for label, queries, recovery in bad_cases:
        request = initial({"main.tua": source, "dep.luau": dep}, "main.tua", queries,
                          edges=[{"from":"main.tua","literal":"./dep","to":"dep.luau"}])
        request.update(includeUsageFacts=False, allowIncomplete=recovery)
        with Session(library) as native:
            response = native(request)
            assert response["status"] == "adapter-error" and not response["queries"], response
            report["rejected"][label] = response
    return report


def profile(library, count):
    modules = {f"module_{i}.luau": f"return {{value = {i}}}\n" for i in range(count)}
    lines = []
    for begin in range(0, count, 50):
        lines.append("do")
        end = min(begin+50, count)
        lines.extend(f'    local A{i} = require("module_{i}")' for i in range(begin,end))
        lines.extend(f"    local v{i} = A{i}.value" for i in range(begin,end))
        lines.append("end")
    source = "\n".join(lines) + "\nreturn {}\n"
    modules["main.tua"] = source
    edges = [{"from":"main.tua","literal":f"module_{i}","to":f"module_{i}.luau"} for i in range(count)]
    cursors = [query(source,f"c{i}",f"A{i}.value",len(f"A{i}.value")-1) for i in range(min(count,32))]
    report = {}
    with Session(library) as native:
        first = native(initial(modules,"main.tua",[cursors[0]],edges=edges))
        assert first["status"] == "checked"
        for minimal in (False, True):
            samples, sizes = [], []
            for cursor in cursors:
                start = monotonic_ns()
                row = native(warm("main.tua",[cursor],minimal))
                samples.append((monotonic_ns()-start)/1e6)
                assert row["queries"][0]["type"] == "number", row
                sizes.append(len(json.dumps(row).encode()))
            report["minimal" if minimal else "full"] = {
                "medianMs":median(samples), "samplesMs":samples, "medianEncodedBytes":median(sizes),
            }
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--definitions", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--profile", action="store_true")
    args = parser.parse_args()
    report = verify(args.library, args.definitions)
    if args.profile:
        report["nonquietVariedDiscovery"]={str(count):profile(args.library,count) for count in (100,1000)}
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(report,indent=2)+"\n")
    print("PASS exact minimal ordinary cursor facts, full response restoration, hard unsupported-shape rejection")


if __name__ == "__main__":
    main()
