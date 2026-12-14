#!/usr/bin/env python3
"""Exact-pinned, isolated M5 native Signal TypePack contract controls."""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import textwrap


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
EVIDENCE = ROOT / "internal/luau-migration-evidence"
PIN = "54a2ea00831df4c791e6cfc896a98da75d1ae126"
LSP_PIN = "cfa5c378c6370f0eca852910e6fbdf8e4d8921c6"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source(text):
    return textwrap.dedent(text).lstrip("\n")


def query(text, label, marker, token, complete=False):
    line = next(i for i, value in enumerate(text.splitlines()) if marker in value)
    value = text.splitlines()[line]
    begin = value.index(marker) + marker.index(token)
    return {"id": label, "line": line, "column": len(value[:begin].encode()), "complete": complete}


def request(entry, sources, queries=(), edges=()):
    return {"entry": entry, "sources": sources, "queries": list(queries), "edges": [
        {"from": origin, "literal": literal, "to": target} for origin, literal, target in edges
    ]}


def run(binary, requests):
    result = subprocess.run(
        [str(binary)], input="".join(json.dumps(item) + "\n" for item in requests),
        capture_output=True, text=True, timeout=120, check=True,
    )
    responses = [json.loads(item) for item in result.stdout.splitlines()]
    assert len(responses) == len(requests), result
    return responses


def types(result, expected):
    assert result["status"] == "checked", result
    actual = {item["id"]: item["type"] for item in result["queries"]}
    assert actual == expected, result


def clean(result, expected):
    types(result, expected)
    assert not result["diagnostics"], result


def fixture_controls(binary):
    report = {}
    listener = source("""
        local events = require("bus")

        events:on("hit", function(player, amount)
            local total = player.hp + amount
            print(player.name, amount, total)
        end)

        return true
    """)
    producer = source("""
        local events = require("bus")

        local function payload()
            return { hp = 10, name = "Ada" }, 4
        end

        local function send()
            events:emit("hit", payload())
        end

        return send
    """)
    qs = [
        query(listener, "player", "print(player.name, amount, total)", "player"),
        query(listener, "amount", "print(player.name, amount, total)", "amount"),
        query(listener, "fields", "print(player.name, amount, total)", "name", True),
    ]
    base = request("listener.tua", {"bus.luau": "return signal()\n", "producer.luau": producer,
        "listener.tua": listener, "unrelated.tua": "return 1\n"}, qs, [
            ("producer.luau", "bus", "bus.luau"), ("listener.tua", "bus", "bus.luau"),
        ])
    expected = {"player": "{ hp: number, name: string }", "amount": "number", "fields": "string"}
    cold, warm = report["nested_remote"] = run(binary, [base, base])
    clean(cold, expected)
    clean(warm, expected)
    assert cold["checkedModules"] == ["bus.luau", "producer.luau", "listener.tua"], cold
    assert not warm["checkedModules"], warm
    fields = next(item["completions"] for item in cold["queries"] if item["id"] == "fields")
    assert fields == {"hp": "number", "name": "string"}, fields

    reverse = copy.deepcopy(base)
    reverse["sources"]["producer.luau"] = 'local listener = require("listener")\n' + producer
    reverse["edges"].append({"from": "producer.luau", "literal": "listener", "to": "listener.tua"})
    changed = copy.deepcopy(reverse)
    changed["sources"]["producer.luau"] = changed["sources"]["producer.luau"].replace("hp = 10", 'hp = "bad"')
    unrelated = copy.deepcopy(reverse)
    unrelated["sources"]["unrelated.tua"] = "return 2\n"
    cold, warm, edit, restored, isolated = report["reverse_dependency"] = run(binary, [
        reverse, reverse, changed, reverse, unrelated,
    ])
    clean(cold, expected)
    clean(warm, expected)
    types(edit, {"player": "{ hp: string, name: string }", "amount": "number", "fields": "string"})
    assert any(item["module"] == "listener.tua" and "Operator '+'" in item["message"] and
        item["span"] == {"start": [3, 18], "end": [3, 36]} for item in edit["diagnostics"]), edit
    clean(restored, expected)
    clean(isolated, expected)
    assert not warm["checkedModules"] and not isolated["checkedModules"], (warm, isolated)
    assert set(edit["checkedModules"]) == {"producer.luau", "listener.tua"}, edit
    assert not any("unrelated.tua" in row["checkedModules"] for row in report["reverse_dependency"]), report

    variants = {
        "nonfinal_adjustment": (source("""
            local events = signal()
            local function payload()
                return { hp = 7 }, 5
            end

            events:emit("hit", payload(), payload())
            events:on("hit", function(first, second, amount)
                print(first.hp, second.hp, amount)
            end)
        """), {"first": "{ hp: number }", "second": "{ hp: number }", "amount": "number"}),
        "uniform_vararg": (source("""
            local events = signal()
            local function send(...: number)
                events:emit("numbers", "tag", ...)
            end

            events:on("numbers", function(tag, ...)
                local first = ...
                print(tag, first)
            end)
        """), {"tag": "string", "first": "number"}),
        "fixed_params_from_vararg": (source("""
            local events = signal()
            local function send(...: number)
                events:emit("numbers", ...)
            end

            events:on("numbers", function(first, second)
                print(first, second)
            end)
        """), {"first": "number", "second": "number"}),
        "heterogeneous_vararg": (source("""
            local events = signal()
            local function payload()
                return { hp = 7 }, 5, "Ada"
            end

            events:emit("hit", payload())
            events:on("hit", function(...)
                local player, amount, name = ...
                print(player.hp, amount, name)
            end)
        """), {"player": "{ hp: number }", "amount": "number", "name": "string"}),
        "mixed_fixed_vararg": (source("""
            local events = signal()
            local function payload()
                return { hp = 7 }, 5, "Ada"
            end

            events:emit("hit", payload())
            events:on("hit", function(first, ...)
                local amount, name = ...
                print(first.hp, amount, name)
            end)
        """), {"first": "{ hp: number }", "amount": "number", "name": "string"}),
    }
    for case, (authored, expected) in variants.items():
        marker = next(line.strip() for line in authored.splitlines() if "print(" in line)
        qs = [query(authored, name, marker, name) for name in expected]
        req = request("main.tua", {"main.tua": authored}, qs)
        cold, warm = report[case] = run(binary, [req, req])
        clean(cold, expected)
        clean(warm, expected)
        assert not warm["checkedModules"], warm

    # Inline layout intentionally exercises a diagnostic on the same line
    # as the inserted pack alias, after UTF-8 bytes in an event literal.
    authored = 'local events = signal()\nlocal function payload()\n    return 5, "Ada"\nend\n' + \
        'events:emit("💙", payload())\n' + \
        'events:on("💙", function(...) local amount, name = ...; print(amount, name + 1) end)\n'
    marker = "print(amount, name + 1)"
    req = request("main.tua", {"main.tua": authored}, [
        query(authored, "amount", marker, "amount"), query(authored, "name", marker, "name"),
    ])
    result, warm = report["utf8_inline_anchor"] = run(binary, [req, req])
    types(result, {"amount": "number", "name": "string"})
    types(warm, {"amount": "number", "name": "string"})
    line = authored.splitlines()[5]
    begin = len(line[:line.index("name + 1")].encode())
    end = begin + len("name + 1")
    assert result["diagnostics"] == warm["diagnostics"], (result, warm)
    assert any(item["span"] == {"start": [5, begin], "end": [5, end]} and "Operator '+'" in item["message"]
        for item in result["diagnostics"]), result

    cycle = source("""
        local events = signal()
        events:emit("start", 1)
        events:on("start", function(value)
            events:emit("next", value)
        end)
        events:on("next", function(value)
            events:emit("start", value)
            print(value)
        end)
    """)
    rows = []
    for authored in [cycle, cycle, cycle.replace('events:emit("start", 1)', "-- seed removed"),
            cycle.replace('events:emit("start", 1)', 'events:emit("start", "Ada")'), cycle, cycle]:
        rows.append(request("main.tua", {"main.tua": authored, "unrelated.tua": "return 1\n"},
            [query(authored, "last", "print(value)", "value")]))
    cold, warm, removed, string_seed, restored, warm_restored = report["seeded_cycle"] = run(binary, rows)
    clean(cold, {"last": "number"})
    clean(warm, {"last": "number"})
    assert removed["status"] == "domain-unqualified" and not removed["queries"] and not removed["contracts"], removed
    assert {item["event"] for item in removed["resetContracts"]} == {"start", "next"}, removed
    clean(string_seed, {"last": "string"})
    clean(restored, {"last": "number"})
    clean(warm_restored, {"last": "number"})
    assert not warm["checkedModules"] and not warm_restored["checkedModules"], (warm, warm_restored)
    assert all(len(row["checkedModules"]) <= 3 for row in report["seeded_cycle"]), report["seeded_cycle"]

    # Contradiction isn't a successful concrete contract; restoration is
    # based on actual mutually subtype-compatible checked packs.
    consensus = source("""
        local events = signal()
        local function payload()
            return { hp = 7 }, 5
        end
        local function second()
            return { hp = 9 }, 6
        end
        events:emit("hit", payload())
        events:emit("hit", second())
        events:on("hit", function(player, amount)
            print(player.hp, amount)
        end)
    """)
    def consensus_request(authored):
        return request("main.tua", {"main.tua": authored}, [
            query(authored, "player", "print(player.hp, amount)", "player"),
            query(authored, "amount", "print(player.hp, amount)", "amount"),
        ])
    good, bad, restored = report["consensus"] = run(binary, [
        consensus_request(consensus),
        consensus_request(consensus.replace("hp = 9", 'hp = "different"')),
        consensus_request(consensus),
    ])
    clean(good, {"player": "{ hp: number }", "amount": "number"})
    assert bad["conflicts"] and not bad["contracts"], bad
    clean(restored, {"player": "{ hp: number }", "amount": "number"})
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=EVIDENCE / "m5/signal-contract-spike")
    parser.add_argument("--libs", type=Path, default=EVIDENCE / "m2/native-libs/static")
    parser.add_argument("--context", type=Path, default=EVIDENCE / "m2/native-build/context/Analysis/include")
    parser.add_argument("--compiler", default="c++")
    parser.add_argument("--skip-build", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    binary = args.out / "signal-contract"
    luau = EVIDENCE / "m1/deps" / f"luau-{PIN}"
    json_headers = EVIDENCE / "m1/deps" / f"luau-lsp-{LSP_PIN}" / "extern/json/include"
    archives = [args.libs / f"libLuau.{name}.a" for name in ["Analysis", "Ast", "Config", "Compiler", "VM", "Common"]]
    command = [args.compiler, "-std=c++17", "-O1", "-frtti", "-Wall", "-Wextra", "-Werror",
        "-Wno-unused-parameter", "-Wno-missing-field-initializers", "-I", str(args.context), "-isystem", str(json_headers)]
    for name in ["Ast", "Analysis", "Common", "Config", "Compiler", "VM"]:
        command += ["-isystem", str(luau / name / "include")]
    command += [str(HERE / "signal_contract_spike.cpp"), *map(str, archives), "-o", str(binary)]
    if not args.skip_build:
        subprocess.run(command, check=True)
    report = {
        "luauPin": PIN, "luauLspJsonPin": LSP_PIN,
        "binarySha256": digest(binary),
        "archiveSha256": {path.name: digest(path) for path in archives},
        "sourceSha256": {path.name: digest(path) for path in [
            HERE / "signal_contract_spike.cpp", HERE / "signal_contract_spike.hpp", HERE / "signal_index.hpp",
            args.context / "Luau/MagicFunctionExpectedArguments.h",
        ]},
        "controls": fixture_controls(binary),
    }
    path = args.out / "report.json"
    path.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n")
    print(f"PASS {len(report['controls'])} persistent fixture groups; report SHA-256 {digest(path)}")


if __name__ == "__main__":
    main()
