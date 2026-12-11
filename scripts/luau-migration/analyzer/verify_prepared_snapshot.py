#!/usr/bin/env python3
"""Same retained Frontend, exact cursor facts, no full snapshot prepare on warm deltas."""
import argparse
import copy
import json
from pathlib import Path
from statistics import median
from time import monotonic_ns

from verify_delta import Session, delta
from verify_editor_intelligence import initial, query


def request(revision, base, entry, queries, recovery=True):
    result = delta(revision, base)
    result.update(entry=entry, queries=queries, allowIncomplete=recovery)
    return result


def same_semantics(actual, fresh):
    assert actual["status"] == fresh["status"] == "checked", (actual, fresh)
    # These are independently generated real facts, compared across fresh
    # and warm sessions; never compare only names or success status.
    omit = {"metrics", "revision", "acceptedRevision"}
    def facts(result):
        result = copy.deepcopy({k: v for k, v in result.items() if k not in omit})
        # Projection wall clock/cache counters describe work, not semantic
        # facts. Keep all domain contracts, conflicts and authored spans.
        stats = result.get("domainProjectionStats", {})
        for key in ("projectionMicros", "modulesReused", "modulesScanned", "scannedModules"):
            stats.pop(key, None)
        return result
    assert facts(actual) == facts(fresh), (actual, fresh)


def reused(result):
    assert result["status"] == "checked", result
    metrics = result["metrics"]
    assert metrics.get("preparedSnapshotReused") is True, metrics
    assert metrics["validatedModules"] == 0 and metrics["checkedModules"] == [], metrics
    assert not metrics["frontendRebuilt"] and not metrics["projectionRecomputed"], metrics
    assert metrics["receivedSources"] == 0 and metrics["receivedEdges"] == 0, metrics


def verify(library):
    report = {}
    dependency = "return {hp = 7, name = \"Ada\"}\n"
    main = """local actor = require("./actor")
local hp = actor.hp
local name = actor.name
return hp, name
"""
    # Modules must return a single value for Luau's require. The entry uses
    # a normal table return; this fixture is checker-only, not game execution.
    main = main.replace("return hp, name", "return {hp = hp, name = name}")
    disconnected = 'local score = 9\nreturn {value = score}\n'
    sources = {"main.tua": main, "actor.luau": dependency, "other.luau": disconnected}
    edges = [{"from": "main.tua", "literal": "./actor", "to": "actor.luau"}]
    q1 = query(main, "health", "actor.hp", len("actor.hp") - 1)
    q2 = query(main, "name", "actor.name", len("actor.name") - 1)
    q3 = query(main, "member", "actor.name", len("actor."))
    q3["complete"] = True
    q4 = query(main, "definition", "actor.hp", len("actor.h"), "definition")
    first = initial(sources, "main.tua", [q1], edges=edges)
    with Session(library) as native:
        report["initial"] = native(first)
        assert report["initial"]["status"] == "checked", report["initial"]
        assert report["initial"]["queries"][0]["type"] == "number"
        for i, cursor in enumerate((q2, q3, q4), 2):
            row = native(request(1, 1, "main.tua", [cursor]))
            reused(row)
            with Session(library) as fresh:
                fresh_request = copy.deepcopy(first)
                fresh_request["queries"] = [cursor]
                same_semantics(row, fresh(fresh_request))
            report[f"varied{i}"] = row
        assert report["varied2"]["queries"][0]["type"] == "string"
        assert report["varied3"]["queries"][0]["completions"] == {"hp": "number", "name": "string"}
        # A root-free prepared snapshot can retain the one resolver across
        # actual entry switches, including an unchecked disconnected module.
        other = native(request(1, 1, "actor.luau", []))
        reused(other)
        assert other["metrics"]["preparedEntryChanged"] is True, other
        with Session(library) as fresh:
            fresh_request = copy.deepcopy(first)
            fresh_request.update(entry="actor.luau", queries=[])
            same_semantics(other, fresh(fresh_request))
        report["entryChange"] = other
        other_query = query(disconnected, "other", "value = score", len("value = sco"))
        cancelled = native(request(1, 1, "other.luau", [other_query]), pre_cancel=True)
        assert cancelled["status"] == "cancelled" and cancelled["acceptedRevision"] == 1
        other = native(request(1, 1, "other.luau", [other_query]))
        assert other["status"] == "checked" and other["queries"][0]["type"] == "number", other
        assert other["metrics"]["preparedSnapshotReused"] and other["metrics"]["preparedEntryChanged"], other
        assert other["metrics"]["checkedModules"] == ["other.luau"], other["metrics"]
        assert other["metrics"]["validatedModules"] == 0 and not other["metrics"]["frontendRebuilt"], other
        with Session(library) as fresh:
            fresh_request = copy.deepcopy(first)
            fresh_request.update(entry="other.luau", queries=[other_query])
            same_semantics(other, fresh(fresh_request))
        report["disconnectedEntry"] = other
        back = native(request(2, 1, "main.tua", [q1]))
        reused(back)
        assert back["metrics"]["preparedEntryChanged"], back
        reused(native(request(2, 2, "main.tua", [q2])))
        changed = request(3, 2, "main.tua", [q1])
        changed["sourceChanges"]["actor.luau"] = {"version": 4, "text": 'return {hp = "seven", name = "Ada"}\n'}
        cancelled = native(changed, pre_cancel=True)
        assert cancelled["status"] == "cancelled" and cancelled["acceptedRevision"] == 2, cancelled
        row = native(changed)
        assert row["status"] == "checked" and row["queries"][0]["type"] == "string", row
        assert not row["metrics"].get("preparedSnapshotReused"), row
        report["changed"] = row
        reused(native(request(3, 3, "main.tua", [q2])))
        # Definitions and source-independent settings invalidate the token.
        configured = request(4, 3, "main.tua", [q1])
        configured["strictness"] = "nonstrict"
        row = native(configured)
        assert row["status"] == "checked" and not row["metrics"].get("preparedSnapshotReused"), row
        report["settingsChange"] = row

    # Production Love projects select signals-index even without any
    # recognized domain roots. Its no-projection result may reuse the exact
    # validated input across entries, without pretending to rescan the new
    # entry's projection statistics.
    with Session(library) as native:
        root_free = copy.deepcopy(first)
        root_free["domainProjection"] = "signals-index"
        row = native(root_free)
        assert row["status"] == "checked" and row["domainProjection"] is False, row
        cross = native(request(1, 1, "other.luau", [other_query]))
        assert cross["status"] == "checked" and cross["domainProjection"] is False, cross
        assert cross["metrics"]["preparedEntryChanged"] is True, cross
        assert cross["metrics"]["checkedModules"] == ["other.luau"], cross
        with Session(library) as fresh:
            fresh_request = copy.deepcopy(root_free)
            fresh_request.update(entry="other.luau", queries=[other_query])
            fresh = fresh(fresh_request)
            # Only observational projection preparation sizes differ because
            # the validated root-free generation was not rescanned.
            for item in (cross, fresh):
                for key in ("originalBytes", "projectedBytes"):
                    item.get("domainProjectionStats", {}).pop(key, None)
            same_semantics(cross, fresh)
        report["rootFreeSignalsEntry"] = cross

    incomplete = "local actor = {hp = 7}\nlocal value = actor.\n"
    cursor = query(incomplete, "recover", "actor.", len("actor."))
    cursor["complete"] = True
    with Session(library) as native:
        first = initial({"main.tua": incomplete}, "main.tua", [cursor])
        row = native(first)
        assert row["status"] == "checked" and row["queries"][0]["completions"] == {"hp": "number"}, row
        reused(native(request(1, 1, "main.tua", [cursor])))
        strict = native(request(1, 1, "main.tua", [], recovery=False))
        assert strict["status"] == "preflight-rejected" and not strict["queries"], strict
        report["strictAfterRecovery"] = strict
        restored = native(request(1, 1, "main.tua", [cursor]))
        same_semantics(restored, row)
        assert not restored["metrics"].get("preparedSnapshotReused"), restored
        reused(native(request(1, 1, "main.tua", [cursor])))

    # Signal projection remaps actual authored coordinates; each new cursor
    # must be transformed exactly once using the retained mapping.
    signal_source = """--!strict
local bus = signal()
bus:emit("score", 7)
bus:on("score", function(delta)
    local score: number = delta
    print(score)
end)
"""
    s1 = query(signal_source, "signature", 'bus:on("score", ', len('bus:on("score", '), "signature")
    s2 = query(signal_source, "payload", "number = delta", len("number = delta") - 1)
    first = initial({"main.tua": signal_source, "other.luau": disconnected}, "main.tua", [s1],
                    definitions="declare function signal(): {}\n", projection="signals-index")
    with Session(library) as native:
        report["signalFirst"] = native(first)
        assert report["signalFirst"]["status"] == "checked", report["signalFirst"]
        row = native(request(1, 1, "main.tua", [s2]))
        reused(row)
        with Session(library) as fresh:
            fresh_request = copy.deepcopy(first)
            fresh_request["queries"] = [s2]
            same_semantics(row, fresh(fresh_request))
        assert row["queries"][0]["type"] == "number", row
        report["signalVaried"] = row
        restored = native(request(1, 1, "main.tua", [s1]))
        reused(restored)
        same_semantics(restored, report["signalFirst"])
        other = native(request(1, 1, "other.luau", [other_query]))
        assert other["status"] == "checked" and other["queries"][0]["type"] == "number", other
        assert not other["metrics"].get("preparedSnapshotReused"), other["metrics"]
        report["projectedEntrySwitch"] = other
        back = native(request(1, 1, "main.tua", [s1]))
        assert not back["metrics"].get("preparedSnapshotReused"), back["metrics"]
        same_semantics(back, report["signalFirst"])
    return report


def profile(library, module_count):
    # A varied-position discovery comparison, not the final matched protocol
    # budget. Identical actual typed fixture across old/new native libraries.
    sources = {f"module_{i}.luau": f"return {{value = {i}}}\n" for i in range(module_count)}
    lines = []
    for begin in range(0, module_count, 50):
        lines.append("do")
        end = min(begin + 50, module_count)
        lines.extend(f'    local A{i} = require("module_{i}")' for i in range(begin, end))
        lines.extend(f"    local v{i} = A{i}.value" for i in range(begin, end))
        lines.append("end")
    main = "\n".join(lines) + "\nreturn {}\n"
    sources["main.tua"] = main
    edges = [{"from": "main.tua", "literal": f"module_{i}", "to": f"module_{i}.luau"}
             for i in range(module_count)]
    positions = [query(main, f"v{i}", f"A{i}.value", len(f"A{i}.value") - 1) for i in range(min(module_count, 32))]
    samples = []
    with Session(library) as native:
        first = native(initial(sources, "main.tua", [positions[0]], edges=edges))
        assert first["status"] == "checked", first
        for cursor in positions:
            start = monotonic_ns()
            result = native(request(1, 1, "main.tua", [cursor]))
            samples.append((monotonic_ns() - start) / 1e6)
            assert result["queries"][0]["type"] == "number", result["queries"]
    return {"samplesMs": samples, "medianMs": median(samples), "lastMetrics": result["metrics"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--control", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = verify(args.library)
    if args.control:
        report["variedNonquietDiscovery"] = {
            str(count): {"before": profile(args.control, count), "after": profile(args.library, count)}
            for count in (100, 1000)
        }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("PASS exact retained preparation, varied cursors, settings/revision/mode invalidation and projected coordinates")


if __name__ == "__main__":
    main()
