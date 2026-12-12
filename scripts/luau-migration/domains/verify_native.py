#!/usr/bin/env python3
"""Run domain inference through the same owned native adapter and Tua VFS probe."""

import argparse
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
FIXTURES = HERE / "fixtures"
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify import Native, query
from verify_core import Client


def edge(source, literal, target):
    return {"from": source, "literal": literal, "to": target}


def request(mode, sources, entry, edges=(), queries=()):
    return {
        "version": 1,
        "revision": 1,
        "entry": entry,
        "sources": sources,
        "definitions": "",
        "edges": list(edges),
        "queries": list(queries),
        "domainProjection": mode,
    }


def text(group, name):
    return (FIXTURES / group / name).read_text()


def ecs_request():
    source = text("ecs", "main.luau")
    sources = {
        "main.tua": source,
        "bridge.luau": text("ecs", "bridge.luau"),
        "components.tua": text("ecs", "components.luau"),
    }
    queries = [
        query(source, "position", "position.x += velocity.dx", 1, True),
        query(source, "position_fields", "position.x += velocity.dx", len("position."), True),
        query(source, "velocity", "velocity.dx * dt", 1, True),
        query(source, "velocity_fields", "velocity.dx * dt", len("velocity."), True),
        query(
            source, "reverse_position_fields",
            "function(entity, velocity, position, dt)\n  position.x",
            len("function(entity, velocity, position, dt)\n  position."),
            True,
        ),
        query(
            source, "wrapper_fields", "local label: string = velocity.label",
            len("local label: string = velocity."), True,
        ),
    ]
    return request(
        "ecs-context", sources, "main.tua",
        [
            edge("main.tua", "./bridge", "bridge.luau"),
            edge("bridge.luau", "./components", "components.tua"),
        ],
        queries,
    )


def signals_request():
    source = text("signals", "listeners.luau")
    sources = {
        "listeners.tua": source,
        "bridge.luau": text("signals", "bridge.luau"),
        "buses.tua": text("signals", "buses.luau"),
        "emitters.luau": text("native", "emitters.luau"),
    }
    queries = [
        query(source, "target", "target.hp -= damage", 1, True),
        query(source, "target_fields", "target.hp -= damage", len("target."), True),
        query(
            source, "dead", "local isDead: boolean = dead",
            len("local isDead: boolean = d"),
        ),
        query(source, "amount", "amount + 1", 1),
        query(source, "reason", "local text: string = reason", len("local text: string = r")),
    ]
    return request(
        "signals-context", sources, "listeners.tua",
        [
            edge("listeners.tua", "./bridge", "bridge.luau"),
            edge("emitters.luau", "./bridge", "bridge.luau"),
            edge("bridge.luau", "./buses", "buses.tua"),
        ],
        queries,
    )


def result_queries(result):
    return {query["id"]: query for query in result["queries"]}


def member_types(result, fields):
    return {name: result["completions"][name] for name in fields}


def checked(result):
    assert result["status"] == "checked", result
    assert not result["diagnostics"], result
    assert result["domainProjection"], result


def ecs_assertions(response):
    checked(response)
    queries = result_queries(response)
    position = {"x": "number", "y": "number"}
    velocity = {"dx": "number", "dy": "number", "label": "string"}
    assert queries["position_fields"]["type"] == "number"
    assert member_types(queries["position_fields"], position) == position
    assert "dx" not in queries["position_fields"]["completions"]
    assert member_types(queries["velocity_fields"], velocity) == velocity
    assert "x" not in queries["velocity_fields"]["completions"]
    assert member_types(queries["reverse_position_fields"], position) == position
    assert member_types(queries["wrapper_fields"], velocity) == velocity
    assert queries["wrapper_fields"]["type"] == "string"
    # No generated selector name should leak into ordinary completion menus.
    assert all(
        not name.startswith("__TuaM1Domain")
        for query in queries.values()
        for name in query["completions"]
    )


def signal_assertions(response):
    checked(response)
    queries = result_queries(response)
    assert member_types(queries["target_fields"], ["hp", "name"]) == {
        "hp": "number", "name": "string",
    }
    assert queries["dead"]["type"] == "boolean"
    assert queries["amount"]["type"] == "number"
    assert queries["reason"]["type"] == "string"


def negative(native, request_value, entry, source, markers):
    changed = copy.deepcopy(request_value)
    changed["sources"][entry] = source
    changed["queries"] = []
    result = native(changed)
    assert result["status"] == "checked", result
    diagnostics = json.dumps(result["diagnostics"])
    for marker in markers:
        assert marker in diagnostics, (marker, diagnostics)
    return result


def core_probe(binary, project, base, query_id, expected):
    project.mkdir()
    src = project / "src"
    src.mkdir()
    for name, source in base["sources"].items():
        (src / name).write_text(source)
    (project / "tua.toml").write_text(
        'source = "src"\nout = "build"\ntarget = "love11-luajit"\n'
        + 'main = ' + json.dumps(base["entry"]) + '\nextension = "tua"\n'
    )
    env = {
        **os.environ,
        "TUA_LUAU_MIGRATION_SPIKE": "1",
        "TUA_LUAU_SPIKE_DOMAIN": base["domainProjection"],
    }
    result = subprocess.run(
        [str(binary), "check"], cwd=project, env=env, capture_output=True,
        text=True, timeout=30, check=True,
    )
    cli = json.loads(result.stdout)
    checked(cli)
    client = Client(binary, project, env)
    try:
        client.request(
            "initialize",
            {
                "processId": os.getpid(), "rootUri": project.as_uri(),
                "workspaceFolders": [{"uri": project.as_uri(), "name": "domain-spike"}],
                "capabilities": {},
            },
        )
        client.notify("initialized", {})
        for name, source in base["sources"].items():
            client.notify(
                "textDocument/didOpen",
                {"textDocument": {
                    "uri": (src / name).as_uri(), "languageId": "tua",
                    "version": 1, "text": source,
                }},
            )
        def probe(identifier):
            q = next(query for query in base["queries"] if query["id"] == identifier)
            params = {
                "textDocument": {"uri": (src / base["entry"]).as_uri()},
                "position": {"line": q["line"], "character": q["column"]},
            }
            return client.request("tua/luauMigrationProbe", params)

        lsp = probe(query_id)
        checked(lsp)
        for key in ("diagnostics", "imports", "valueUses", "typeUses"):
            assert lsp[key] == cli[key], (key, lsp[key], cli[key])
        assert lsp["queries"][0]["type"] == expected, lsp
        contextual_queries = {}
        if base["domainProjection"] == "ecs-context":
            position = {"x": "number", "y": "number"}
            velocity = {"dx": "number", "dy": "number", "label": "string"}
            for identifier, fields in [
                ("position_fields", position),
                ("reverse_position_fields", position),
                ("velocity_fields", velocity),
                ("wrapper_fields", velocity),
            ]:
                response = probe(identifier)
                checked(response)
                result = response["queries"][0]
                assert member_types(result, fields) == fields, result
                absent = velocity if fields == position else position
                assert not set(absent) & set(result["completions"]), result
                contextual_queries[identifier] = response
            assert lsp["queries"][0]["type"] == "string"
        if base["domainProjection"] == "signals-context":
            for identifier, expected_type in [("dead", "boolean"), ("amount", "number")]:
                response = probe(identifier)
                checked(response)
                assert response["queries"][0]["type"] == expected_type, response
                contextual_queries[identifier] = response
            target = probe("target_fields")
            checked(target)
            assert member_types(target["queries"][0], ["hp", "name"]) == {
                "hp": "number", "name": "string",
            }, target
            contextual_queries["target_fields"] = target

            emitter = src / "emitters.luau"
            original = emitter.read_text()
            client.notify(
                "textDocument/didChange",
                {"textDocument": {"uri": emitter.as_uri(), "version": 2},
                 "contentChanges": [{"text": original.replace('"pause"', "false")}]},
            )
            overlay = probe(query_id)
            assert overlay["revision"] > lsp["revision"], overlay
            assert overlay["queries"][0]["type"] == "boolean", overlay
            assert overlay["diagnostics"], overlay
            client.notify(
                "textDocument/didChange",
                {"textDocument": {"uri": emitter.as_uri(), "version": 3},
                 "contentChanges": [{"text": original}]},
            )
            restored = probe(query_id)
            checked(restored)
            assert restored["revision"] > overlay["revision"], restored
            assert restored["queries"] == lsp["queries"], restored
            assert emitter.read_text() == original
            return {
                "cli": cli, "lsp": lsp, "contextualQueries": contextual_queries,
                "overlay": overlay, "restored": restored,
            }
        return {"cli": cli, "lsp": lsp, "contextualQueries": contextual_queries}
    finally:
        client.close()


def run(native, out, binary):
    out.mkdir(parents=True, exist_ok=False)
    report = {}
    ecs = ecs_request()
    report["ecs"] = native(ecs)
    ecs_assertions(report["ecs"])
    # The native value-usage facts must name the authored callback parameter
    # binding, not the shifted position in its projected function call.
    source = ecs["sources"]["main.tua"]
    parameter = query(source, "position", "function(entity, position, velocity, dt)", len("function(entity, "))
    assert any(
        use["name"] == "position" and use["binding"]["start"] == [parameter["line"], parameter["column"]]
        for use in report["ecs"]["valueUses"]
    ), report["ecs"]["valueUses"]

    report["ecs_negative"] = negative(
        native, ecs, "main.tua", text("ecs", "negative.luau"),
        ["overload", "nil", "dx", "string", "number"],
    )
    report["ecs_order_negative"] = negative(
        native, ecs, "main.tua", text("ecs", "unsafe-order.luau"),
        ["x", "dx"],
    )

    for fixture in ["ecs-alias-schema.luau", "ecs-import-schema.tua", "ecs-duplicate-name.luau", "ecs-shadow.luau"]:
        source = text("native", fixture)
        sources = {fixture: source}
        edges = []
        if fixture == "ecs-import-schema.tua":
            sources["types.luau"] = text("native", "types.luau")
            edges.append(edge(fixture, "./types", "types.luau"))
        response = native(request("ecs-context", sources, fixture, edges))
        checked(response)
        report[fixture] = response

    # A deliberately one-line malformed member use with UTF-8 and CRLF
    # tests coordinate composition after a length-changing synthetic callee.
    # This is a position/diagnostic fixture, not authored project style.
    unicode_source = """--!strict
local Position = ECS.component("Position", { x = "number" })
local Velocity = ECS.component("Velocity", { dx = "number" })
local world = ECS.world()
local system = ECS.system(world, { Position, Velocity }, function(entity, position, velocity, dt) print("café", position.missing) end)
return system
""".replace("\n", "\r\n")
    member = query(unicode_source, "member", "position.missing", len("position."), True)
    unicode_request = request("ecs-context", {"main.tua": unicode_source}, "main.tua", queries=[member])
    report["unicode_crlf"] = native(unicode_request)
    diagnostic = report["unicode_crlf"]["diagnostics"][0]
    expected_start = query(unicode_source, "start", "position.missing")
    expected_end = query(unicode_source, "end", "position.missing", len("position.missing"))
    assert diagnostic["span"] == {
        "start": [expected_start["line"], expected_start["column"]],
        "end": [expected_end["line"], expected_end["column"]],
    }, diagnostic
    assert member_types(result_queries(report["unicode_crlf"])["member"], ["x"]) == {"x": "number"}

    signals = signals_request()
    report["signals"] = native(signals)
    signal_assertions(report["signals"])

    overlay = copy.deepcopy(signals)
    overlay["revision"] = 2
    overlay["sources"]["emitters.luau"] = overlay["sources"]["emitters.luau"].replace('"pause"', "false")
    report["signals_overlay"] = native(overlay)
    changed = report["signals_overlay"]
    assert changed["revision"] == 2 and changed["diagnostics"], changed
    assert result_queries(changed)["reason"]["type"] == "boolean"
    # Error at listener's original reason expression on its original revision.
    authored = signals["sources"]["listeners.tua"]
    reason = query(authored, "reason", "local text: string = reason", len("local text: string = "))
    assert any(
        diagnostic["module"] == "listeners.tua"
        and diagnostic["span"]["start"] == [reason["line"], reason["column"]]
        for diagnostic in changed["diagnostics"]
    ), changed["diagnostics"]
    signal_assertions(native(signals))

    for fixture, markers in [
        ("signal-negative.luau", ["overload", "boolean", "string"]),
        ("signal-conflict.luau", ["Conflicting static signal payload schema"]),
    ]:
        changed = copy.deepcopy(signals)
        changed["entry"] = fixture
        changed["queries"] = []
        changed["sources"][fixture] = text("native", fixture)
        changed["edges"].append(edge(fixture, "./bridge", "bridge.luau"))
        response = native(changed)
        assert response["status"] == "checked", response
        diagnostics = json.dumps(response["diagnostics"])
        assert all(marker in diagnostics for marker in markers), diagnostics
        if fixture == "signal-conflict.luau":
            assert any(diag["origin"] == "domain" for diag in response["diagnostics"])
        report[fixture] = response

    # Non-domain nullable-return inference remains upstream behavior, not a
    # hidden broad patch (the guarded ECS reader wrapper is the only extension).
    plain = text("ecs", "return-guard.luau")
    report["ordinary_wrapper"] = native(request("ecs-context", {"plain.tua": plain}, "plain.tua"))
    assert report["ordinary_wrapper"]["diagnostics"]
    assert not report["ordinary_wrapper"]["domainProjection"]

    if binary:
        report["core_ecs"] = core_probe(binary, out / "core-ecs", ecs, "wrapper_fields", "string")
        report["core_signals"] = core_probe(binary, out / "core-signals", signals, "reason", "string")

    evidence = out / "native-domain-report.json"
    evidence.write_text(json.dumps(report, indent=2) + "\n")
    print("Native contextual ECS and Signals checks and upstream body completions passed for the selected fixtures")
    print(f"{hashlib.sha256(evidence.read_bytes()).hexdigest()}  {evidence}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    run(Native(args.library), args.out.resolve(), args.binary.resolve() if args.binary else None)
