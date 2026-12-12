#!/usr/bin/env python3
"""M1 analyzer contract tests. Only inert checked-in fixtures reach Luau."""

import argparse
import copy
import ctypes
import json
from pathlib import Path
import statistics
import subprocess
import time


ROOT = Path(__file__).resolve().parent
FIXTURES = ROOT / "fixtures"


def query(source, identifier, needle, offset=0, complete=False):
    byte = source.index(needle) + offset
    prefix = source[:byte]
    return {
        "id": identifier,
        "line": prefix.count("\n"),
        "column": len(prefix.rsplit("\n", 1)[-1].encode()),
        "complete": complete,
    }


def request():
    sources = {
        name: (FIXTURES / name).read_text()
        for name in ("main.tua", "stats.luau", "legacy.lua")
    }
    main = sources["main.tua"]
    return {
        "version": 1,
        "revision": 1,
        "entry": "main.tua",
        "sources": sources,
        "definitions": (FIXTURES / "host.d.luau").read_text(),
        "edges": [
            {"from": "main.tua", "literal": literal, "to": target}
            for literal, target in (
                ("./stats", "stats.luau"),
                ("stats", "stats.luau"),
                ("legacy", "legacy.lua"),
            )
        ],
        "queries": [
            query(main, "vector", "position + velocity", 1),
            query(main, "generic", "game:get().score", 1),
            query(main, "field", "game:get().score", len("game:get().s"), True),
            query(main, "shadow", "return vec2(1)", len("return v")),
            query(main, "pack", "width * height", 1),
            query(main, "module", "initial.score", 1),
            query(main, "plain", "Lua.measure()", len("Lua.m")),
        ],
    }


class Native:
    def __init__(self, path):
        self.lib = ctypes.CDLL(str(path.resolve()))
        self.lib.tua_luau_spike_analyze.argtypes = [
            ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p,
        ]
        self.lib.tua_luau_spike_analyze.restype = ctypes.c_void_p
        self.lib.tua_luau_spike_cancellation_new.restype = ctypes.c_void_p
        self.lib.tua_luau_spike_cancel.argtypes = [ctypes.c_void_p]
        self.lib.tua_luau_spike_cancellation_free.argtypes = [ctypes.c_void_p]
        self.lib.tua_luau_spike_free.argtypes = [ctypes.c_void_p]

    def __call__(self, request, cancelled=False):
        data = json.dumps(request).encode()
        cancellation = self.lib.tua_luau_spike_cancellation_new()
        assert cancellation
        try:
            if cancelled:
                self.lib.tua_luau_spike_cancel(cancellation)
            response = self.lib.tua_luau_spike_analyze(data, len(data), cancellation)
            assert response
            try:
                return json.loads(ctypes.string_at(response))
            finally:
                self.lib.tua_luau_spike_free(response)
        finally:
            self.lib.tua_luau_spike_cancellation_free(cancellation)


def one_source(base, source):
    result = copy.deepcopy(base)
    result["sources"] = {"main.tua": source}
    result["queries"] = []
    result["edges"] = []
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--worker", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    native = Native(args.library)
    base = request()
    response = native(base)
    assert response["status"] == "checked", response
    assert not response["diagnostics"], response
    assert response["imports"] == {
        "Stats": "stats.luau", "AlsoStats": "stats.luau", "Lua": "legacy.lua",
    }, response
    queries = {entry["id"]: entry for entry in response["queries"]}
    assert queries["vector"]["type"] == "Vec2", queries
    assert queries["vector"]["binding"]["span"]["start"] == [4, 6], queries
    assert queries["field"]["type"] == "number", queries
    assert "score" in queries["field"]["completions"], queries
    assert queries["shadow"]["type"] == "(number) -> string", queries
    assert queries["pack"]["type"] == "number", queries
    assert queries["plain"]["type"].endswith("-> number"), queries
    assert {usage["namespace"] for usage in response["typeUses"]} == {"Stats", "AlsoStats"}
    assert not any(use["name"] == "AlsoStats" for use in response["valueUses"])

    peer = copy.deepcopy(base)
    peer["sources"]["main.luau"] = peer["sources"].pop("main.tua")
    peer["entry"] = "main.luau"
    for edge in peer["edges"]:
        edge["from"] = "main.luau"
    assert native(peer) == response

    edited = copy.deepcopy(base)
    edited["revision"] = 2
    edited["sources"]["stats.luau"] = edited["sources"]["stats.luau"].replace(
        "score: number", "score: string",
    ).replace("score = 7", 'score = "seven"')
    overlay = native(edited)
    assert overlay["revision"] == 2 and overlay["diagnostics"], overlay
    assert native(base) == response  # The prior owned result is unchanged.
    assert native(edited, cancelled=True)["status"] == "cancelled"

    # Explicit unsupported direct use remains a target error under nocheck.
    for directive in ("strict", "nonstrict", "nocheck"):
        target = native(one_source(base, f"--!{directive}\nlocal f = table['freeze']\n"))
        assert target["status"] == "preflight-rejected", target
        assert target["diagnostics"][0]["origin"] == "target", target
    shadow = native(one_source(base, "--!strict\nlocal table = { freeze = 7 }\nreturn table.freeze\n"))
    assert not shadow["diagnostics"], shadow
    ordinary = native(one_source(base, '--!nocheck\nlocal n: number = "text"\nreturn n\n'))
    assert ordinary["status"] == "checked" and not ordinary["diagnostics"], ordinary

    # Inert type function syntax: never pass the node to an analyzer. Check
    # transitive/unreferenced sources, definitions and malformed text alike.
    inert = "type function Identity(t)\n  return t\nend\ntype T = Identity<number>\n"
    for key in ("main.tua", "unreachable.luau", "stats.luau", "legacy.lua"):
        dangerous = copy.deepcopy(base)
        dangerous["sources"][key] = inert
        rejected = native(dangerous)
        assert rejected["status"] == "preflight-rejected", rejected
        assert any(item["origin"] == "target" for item in rejected["diagnostics"]), rejected
    definitions = copy.deepcopy(base)
    definitions["definitions"] += inert
    assert native(definitions)["status"] == "preflight-rejected"
    malformed = native(one_source(base, "type function Identity("))
    assert malformed["status"] == "preflight-rejected", malformed
    harmless = native(one_source(base, '-- type function Identity(t)\nreturn "type function"\n'))
    assert harmless["status"] == "checked" and not harmless["diagnostics"], harmless

    for source in ("break\n", "continue\n", "declare x: number\n"):
        illegal = native(one_source(base, "--!nocheck\n" + source))
        assert illegal["status"] == "preflight-rejected", illegal
        assert illegal["diagnostics"][0]["origin"] in {"syntax", "compiler"}, illegal

    # Compare equivalent in-process/worker results with the same owned data
    # and same analyzer build. Tiny-project timings are directional only.
    rounds = 20
    timings = {"in_process_ms": [], "worker_ms": []}
    serialized = json.dumps(base)
    with subprocess.Popen(
        [str(args.worker.resolve())], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        text=True,
    ) as worker:
        for _ in range(rounds):
            start = time.perf_counter()
            assert native(base) == response
            timings["in_process_ms"].append((time.perf_counter() - start) * 1000)
            start = time.perf_counter()
            worker.stdin.write(serialized + "\n")
            worker.stdin.flush()
            assert json.loads(worker.stdout.readline()) == response
            timings["worker_ms"].append((time.perf_counter() - start) * 1000)
        worker.stdin.close()
        assert worker.wait(timeout=5) == 0
    report = {
        "response": response,
        "overlay": overlay,
        "timings": {key: {"samples": times, "median": statistics.median(times)} for key, times in timings.items()},
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("Analyzer contract assertions passed; timings:", {key: item["median"] for key, item in report["timings"].items()})


if __name__ == "__main__":
    main()
