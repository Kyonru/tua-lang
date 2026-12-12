#!/usr/bin/env python3
"""M1-only one-frontend Signal typeof export capture experiment."""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import sys


HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from verify_native import signals_request, text, signal_assertions, result_queries
from verify import query


def build(deps, output):
    pins = json.loads((HERE.parent.parent / "analyzer" / "pins.json").read_text())
    luau = deps / ("luau-" + pins["luau"]["revision"])
    lsp = deps / ("luau-lsp-" + pins["luau_lsp"]["revision"])
    suffix = "dylib" if platform.system() == "Darwin" else "so"
    library = deps / "adapter-build" / f"libtua_luau_spike.{suffix}"
    executable = output / "capture-worker"
    subprocess.run(
        [
            "c++", "-std=c++17", "-O2", "-Werror",
            "-I" + str(luau / "Ast/include"), "-I" + str(luau / "Common/include"),
            "-isystem", str(lsp / "extern/json/include"),
            str(HERE / "capture.cpp"), str(library), "-o", str(executable),
        ],
        check=True,
    )
    return executable, library


def captured_request(producer, revision):
    request = signals_request()
    request["sources"]["emitters.luau"] = producer
    request["revision"] = revision
    # The already-resolved fixture bus identity and two source-backed sites
    # are the domain-index inputs to this proposal. No payload type is passed.
    # The C++ worker validates their AST call shape and event literal.
    identity = {"busIdentity": "buses.tua#game", "event": "changed"}
    request["capture"] = {
        "emitter": {
            **query(producer, "emit", 'game:emit("changed"'),
            **identity, "module": "emitters.luau",
        },
        "listener": {
            **query(request["sources"]["listeners.tua"], "on", 'game:on("changed"'),
            **identity, "module": "listeners.tua",
        },
    }
    return request


def assert_capture(response):
    assert response["status"] == "checked", response
    assert response["capture"]["syntheticNamespaceTypeUses"] == 3, response
    assert response["capture"]["syntheticNamespaceValueUses"] == 0, response
    assert set(response["imports"]) == {"bridge"}, response["imports"]
    assert all(
        not item.startswith("__TuaM1")
        for result in response["queries"]
        for item in result["completions"]
    ), response["queries"]


def assert_incremental(response):
    metrics = response["metrics"]
    assert metrics["frontendRebuilt"] is False, metrics
    assert metrics["dirtyModules"] == ["emitters.luau"], metrics
    assert metrics["checkedModules"] == ["emitters.luau", "listeners.tua"], metrics
    assert metrics["retainedModules"] == 4, metrics


def verify(executable):
    producer = text("signals", "emitters.luau")
    unannotated = producer.replace("amount: number): boolean", "amount: number)")
    assert unannotated != producer
    changed = unannotated.replace("return self.hp <= 0", "return self.hp")
    assert changed != unannotated
    # The counter-direction's type comes from the listener's explicit
    # declaration in another module, not a manually supplied host type.
    reverse = producer.replace(
        "return dead\n",
        'local player = { hp = 10, name = "Ada" }\n'
        'game:emit("player.hit", player, 4)\n'
        "return dead\n",
    )
    reverse_wrong = reverse.replace("hp = 10", 'hp = "bad"')
    conflict = reverse.replace(
        "return dead\n",
        'game:declare("player.hit", function(target: string, damage: number)\n'
        '  print(target, damage)\n'
        'end)\n'
        "return dead\n",
    )
    cycle = producer.replace(
        "--!strict\n", '--!strict\nlocal listeners = require("./listeners")\n',
    )
    requests = {
        "initial": captured_request(producer, 1),
        "warm": captured_request(producer, 2),
        "unannotated": captured_request(unannotated, 3),
        "overlay": captured_request(changed, 4),
        "restored": captured_request(producer, 5),
        "reverse": captured_request(reverse, 6),
        "reverse_wrong": captured_request(reverse_wrong, 7),
        "conflict": captured_request(conflict, 8),
        "cycle": captured_request(cycle, 9),
        "after_rejection": captured_request(producer, 10),
    }
    requests["cycle"]["edges"].append({
        "from": "emitters.luau", "literal": "./listeners", "to": "listeners.tua",
    })
    process = subprocess.run(
        [str(executable)],
        input="".join(json.dumps(request) + "\n" for request in requests.values()),
        text=True, capture_output=True, check=True, timeout=30,
    )
    responses = [json.loads(line) for line in process.stdout.splitlines()]
    assert len(responses) == len(requests), process
    report = dict(zip(requests, responses))
    for key in ("initial", "warm", "unannotated", "restored", "reverse", "after_rejection"):
        assert_capture(report[key])
        signal_assertions(report[key])
    initial = report["initial"]
    assert initial["metrics"]["checkedModules"] == [
        "buses.tua", "bridge.luau", "emitters.luau", "listeners.tua",
    ], initial["metrics"]
    assert initial["metrics"]["frontendRebuilt"] is True
    assert initial["capture"]["projectionRecomputed"] is True
    warm = report["warm"]
    assert warm["metrics"]["frontendRebuilt"] is False
    assert warm["metrics"]["checkedModules"] == []
    assert warm["metrics"]["validatedModules"] == 0
    assert warm["capture"]["projectionRecomputed"] is False
    assert warm["queries"] == initial["queries"]
    for key in ("unannotated", "overlay", "restored", "reverse", "reverse_wrong"):
        assert_incremental(report[key])
    overlay = report["overlay"]
    assert_capture(overlay)
    assert result_queries(overlay)["dead"]["type"] == "number", overlay
    assert result_queries(overlay)["amount"]["type"] == "number", overlay
    assert result_queries(overlay)["reason"]["type"] == "string", overlay
    listener = requests["initial"]["sources"]["listeners.tua"]
    start = query(listener, "start", "local isDead: boolean = dead", len("local isDead: boolean = "))
    end = query(listener, "end", "local isDead: boolean = dead", len("local isDead: boolean = dead"))
    assert any(
        diagnostic["module"] == "listeners.tua"
        and "number" in diagnostic["message"] and "boolean" in diagnostic["message"]
        and diagnostic["span"] == {
            "start": [start["line"], start["column"]], "end": [end["line"], end["column"]],
        }
        for diagnostic in overlay["diagnostics"]
    ), overlay["diagnostics"]
    parameter = query(listener, "dead", 'game:on("changed", function(dead', len('game:on("changed", function('))
    assert any(
        use["name"] == "dead"
        and use["binding"]["start"] == [parameter["line"], parameter["column"]]
        for use in overlay["valueUses"]
    ), overlay["valueUses"]
    assert report["restored"]["queries"] == initial["queries"]
    wrong = report["reverse_wrong"]
    assert_capture(wrong)
    wrong_start = query(
        reverse_wrong, "start", 'game:emit("player.hit", player', len('game:emit("player.hit", '),
    )
    wrong_end = query(
        reverse_wrong, "end", 'game:emit("player.hit", player', len('game:emit("player.hit", player'),
    )
    assert any(
        diagnostic["module"] == "emitters.luau"
        and diagnostic["origin"] == "type"
        and all(name in diagnostic["message"] for name in ("hp", "string", "number"))
        and diagnostic["span"] == {
            "start": [wrong_start["line"], wrong_start["column"]],
            "end": [wrong_end["line"], wrong_end["column"]],
        }
        for diagnostic in wrong["diagnostics"]
    ), wrong["diagnostics"]
    assert any(
        diagnostic["origin"] == "domain"
        and "Conflicting static signal payload schema" in diagnostic["message"]
        for diagnostic in report["conflict"]["diagnostics"]
    ), report["conflict"]
    assert report["cycle"]["status"] == "capture-rejected", report["cycle"]
    assert "cycle" in report["cycle"]["message"]
    assert report["after_rejection"]["queries"] == initial["queries"]
    assert text("signals", "emitters.luau") == producer
    assert text("signals", "listeners.luau") == listener
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    worker, library = build(args.deps.resolve(), out)
    report = verify(worker)
    evidence = out / "capture-report.json"
    evidence.write_text(json.dumps(report, indent=2) + "\n")
    print("Single-frontend nonliteral Signal inference, contextual callbacks, edit/revert and rejection checks passed")
    for path in (worker, library, evidence):
        print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}")


if __name__ == "__main__":
    main()
