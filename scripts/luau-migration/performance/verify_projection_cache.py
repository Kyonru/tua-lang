#!/usr/bin/env python3
"""Assert that disconnected ordinary edits do not scan the M1 domain graph."""

import argparse
import copy
import hashlib
import json
from pathlib import Path

from run import Engine, fixture, expected
from verify import query


def verify(engine, name):
    base, _, target, key, before, _ = fixture(name)
    # A disconnected ordinary import chain. Its shadowed ECS binding must
    # not count as a domain root. A later domain edit must not discard its
    # newest source bytes when merging the cached projection.
    unrelated = "--!strict\nlocal ECS = 7\nreturn { value = ECS }\n"
    consumer = (
        '--!strict\nlocal data = require("./unrelated")\n'
        'local current = data.value\nreturn current\n'
    )
    base["sources"]["unrelated.luau"] = unrelated
    base["sources"]["consumer.luau"] = consumer
    base["edges"].append({
        "from": "consumer.luau", "literal": "./unrelated", "to": "unrelated.luau",
    })
    count = len(base["sources"])
    report = {}
    samples = []

    with engine.session() as handle:
        def check(phase, request):
            response = engine.call(handle, request, phase, samples)
            report[phase] = response
            return response

        cold = check("cold", base)
        reference = expected(cold, key, before, True, count)
        assert cold["domainProjectionStats"]["modulesScanned"] == count - 2, cold
        assert cold["metrics"]["projectionRecomputed"], cold

        edited = copy.deepcopy(base)
        edited["revision"] += 1
        edited["sources"]["unrelated.luau"] = unrelated.replace("= 7", '= "seven"')
        result = check("unrelated-edit", edited)
        assert expected(result, key, before, True, count) == reference
        assert not result["metrics"]["projectionRecomputed"], result
        assert result["metrics"]["validatedModules"] == 1, result
        assert result["metrics"]["dirtyModules"] == ["unrelated.luau"], result
        assert not result["metrics"]["checkedModules"], result
        assert not result["metrics"]["frontendRebuilt"], result

        edited["revision"] += 1
        edited["sources"][target] += "\n-- domain comment edit\n"
        result = check("domain-edit", edited)
        assert expected(result, key, before, True, count) == reference
        assert result["metrics"]["projectionRecomputed"], result
        assert result["domainProjectionStats"]["modulesScanned"] == count - 2, result
        assert not result["metrics"]["frontendRebuilt"], result

        # An entry switch must see the edited ordinary module, not the old
        # bytes from the cached projected snapshot.
        ordinary = copy.deepcopy(edited)
        ordinary["revision"] += 1
        ordinary["entry"] = "consumer.luau"
        ordinary["queries"] = [query(consumer, "value", "return current", len("return c"))]
        result = check("ordinary-entry", ordinary)
        expected(result, "value", "string", True, count)

        # Now connect that formerly disconnected chain to the domain graph.
        # The conservative closure must include it, even though it has no
        # domain global of its own.
        edited["revision"] = ordinary["revision"] + 1
        edited["sources"][base["entry"]] += '\n'
        edited["edges"].append({
            "from": base["entry"], "literal": "./consumer", "to": "consumer.luau",
        })
        # Put the actual import before the original code (not after return).
        source = edited["sources"][base["entry"]]
        source = source.replace("--!strict\n", '--!strict\nlocal extra = require("./consumer")\n', 1)
        edited["sources"][base["entry"]] = source
        for q in edited["queries"]:
            q["line"] += 1
        result = check("new-edge", edited)
        expected(result, key, before, True, count)
        assert result["metrics"]["projectionRecomputed"], result
        assert result["domainProjectionStats"]["modulesScanned"] == count, result

    return {"responses": report, "samples": samples}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    engine = Engine(args.library, False)
    report = {
        "librarySha256": hashlib.sha256(args.library.read_bytes()).hexdigest(),
        "ecs": verify(engine, "ecs"),
        "signals": verify(engine, "signals"),
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("Disconnected ordinary edits reuse domain projection and preserve original snapshots")
    print(hashlib.sha256(args.output.read_bytes()).hexdigest(), args.output)


if __name__ == "__main__":
    main()
