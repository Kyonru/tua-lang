#!/usr/bin/env python3
"""Native recovery and stock library provenance: no fixture code is executed."""
import argparse
import hashlib
import json
from pathlib import Path

from verify_delta import Session, delta
from verify_native_m2 import read_owned


def initial(source, **settings):
    request = delta(1, None)
    request.update(
        sourceChanges={"main.tua": {"version": 1, "text": source}},
        definitions="", strictness="strict", moduleStrictness={},
        nativeDomains=[], domainProjection="", queries=[],
        **settings,
    )
    return request


def verify_target(library):
    root = Path(__file__).resolve().parents[3]
    capabilities = json.loads((root / "config/luau-target-capabilities.json").read_text())["targets"]["luajit"]
    environment = {
        "globals": list(capabilities["globals"]),
        "members": {name: list(members) for name, members in capabilities["members"].items()},
        "unavailableGlobals": ["buffer", "vector", "bit32", "typeof", "utf8", "love", "game", "workspace", "task"],
        "augmentations": {}, "freshTableAlias": None,
    }
    cases = {
        "alias": ("local t=table\nlocal u=t\nreturn u.clone({})", False),
        "branch": ("local t=table\nif flag then t={} end\nreturn t.clone({})", False),
        "computed": ("local t=math\nreturn t[key]", False),
        "shadow": ("local table={clone=function(t)return t end}\nreturn table.clone({})", True),
        "reassigned": ("local t=table\nt={clone=function(v)return v end}\nreturn t.clone({})", True),
        "native_member": ("local t=table\nreturn t.move({1},1,1,2)", True),
    }
    results = {}
    for name, (source, good) in cases.items():
        with Session(library) as session:
            request = initial("--!nocheck\n" + source, hostEnvironment=environment)
            request["strictness"] = "nocheck"
            response = session(request)
            assert response["status"] == ("checked" if good else "preflight-rejected"), response
            if not good:
                assert any(error["origin"] == "target" for error in response["diagnostics"]), response
            results[name] = response
    return results


def verify_recovery(library):
    dep = "stats.luau"
    main = "main.tua"
    source = '--!strict\nlocal dep = require("stats")\nlocal value = dep.\n'
    request = initial(source, allowIncomplete=True)
    request["domainProjection"] = "signals-index"
    request["sourceChanges"][dep] = {"version": 2, "text": "return { value = { score = 7 } }\n"}
    request["edgeChanges"] = [{"from": main, "literal": "stats", "to": dep}]
    request["queries"] = [{"id": "partial", "line": 2, "column": len(source.splitlines()[2]), "complete": True}]
    with Session(library) as session:
        recovered = session(request)
        assert recovered["status"] == "checked", recovered
        assert recovered["queries"][0]["completions"]["value"] == "{ score: number }", recovered
        assert any(error["origin"] == "syntax" for error in recovered["diagnostics"])
        strict = delta(1, 1)
        strict.update(allowIncomplete=False, queries=[])
        rejected = session(strict)
        assert rejected["status"] == "preflight-rejected", rejected

        # This inert declaration must not be evaluated, even though a later
        # expression is incomplete. Preflight checks recovered ASTs too.
        malformed = delta(2, 1)
        malformed.update(allowIncomplete=True, queries=[], sourceChanges={
            main: {"version": 3, "text": "type function NeverRun() return types.number end\nlocal incomplete = .\n"},
        })
        blocked = session(malformed)
        assert blocked["status"] == "preflight-rejected", blocked
        assert any(error["origin"] == "target" and "type functions" in error["message"]
                   for error in blocked["diagnostics"]), blocked
        return {"recovered": recovered, "strict": rejected, "blocked": blocked}


def verify_stock_dot_recovery(library):
    root = Path(__file__).resolve().parents[3]
    capabilities = json.loads((root / "config/luau-target-capabilities.json").read_text())["targets"]["luajit"]
    environment = {
        "globals": list(capabilities["globals"]),
        "members": {name: list(members) for name, members in capabilities["members"].items()},
        "unavailableGlobals": [], "augmentations": {}, "freshTableAlias": None,
    }
    source = "local values = table.\nreturn 1\n"
    request = initial(source, allowIncomplete=True, hostEnvironment=environment)
    request["queries"] = [{"id": "partial", "line": 0, "column": len("local values = table."),
                           "complete": True}]
    with Session(library) as session:
        recovered = session(request)
        assert recovered["status"] == "checked", recovered
        assert {"concat", "insert", "remove", "sort"} <= set(recovered["queries"][0]["completions"])
        assert any(item["origin"] == "syntax" for item in recovered["diagnostics"]), recovered
        strict = delta(1, 1)
        strict.update(allowIncomplete=False, queries=[])
        rejected = session(strict)
        assert rejected["status"] == "preflight-rejected", rejected
        # A real member remains forbidden even when another expression is incomplete.
        invalid = delta(2, 1)
        invalid.update(allowIncomplete=True, queries=[], sourceChanges={
            "main.tua": {"version": 2, "text": "local x = table.clone({})\n" + source},
        })
        target = session(invalid)
        assert target["status"] == "preflight-rejected", target
        assert any("table.clone" in item["message"] for item in target["diagnostics"]), target
        return {"recovered": recovered, "strict": rejected, "target": target}


def verify_fatal_parse(library):
    # Existing repository resource-limit fixture. Fatal syntax errors have no
    # recovery tree, but must not lose their original diagnostic or corrupt
    # the retained session when the author repairs the source.
    root = Path(__file__).resolve().parents[3]
    source = (root / "fuzz/seeds/source_pipeline/nesting.tua").read_text()
    with Session(library) as session:
        scan = read_owned(session.lib, "tua_luau_scan_requires", source)
        assert scan["status"] == "syntax-rejected" and scan["diagnostics"], scan
        assert not scan["requires"] and not scan["recoveredRequires"] and not scan["symbols"], scan
        request = initial(source, allowIncomplete=True)
        rejected = session(request)
        assert rejected["status"] == "preflight-rejected", rejected
        assert any(item.get("code") == "FatalParse" for item in rejected["diagnostics"]), rejected
        repaired = delta(2, 1)
        repaired.update(allowIncomplete=True, sourceChanges={
            "main.tua": {"version": 2, "text": "local score = 1\nreturn score\n"},
        }, queries=[])
        # A rejection does not accept a different source revision into the
        # retained boundary unless the transaction itself committed it.
        accepted = rejected["acceptedRevision"]
        repaired["baseRevision"] = accepted
        result = session(repaired)
        assert result["status"] == "checked", result
        return {"scan": scan, "rejected": rejected, "repaired": result}


def verify_source_text(library):
    # Typed files are UTF-8 text, and escaped zero values are normal
    # literals. An actual raw zero must not truncate the analyzed input.
    with Session(library) as session:
        source = "local score = 1\n" + chr(0) + "\nreturn score\n"
        scan = read_owned(session.lib, "tua_luau_scan_requires", source)
        assert scan["status"] == "syntax-rejected", scan
        assert scan["diagnostics"][0]["span"]["start"] == [1, 0], scan
        rejected = session(initial(source, allowIncomplete=True))
        assert rejected["status"] == "preflight-rejected", rejected
        lowering = read_owned(session.lib, "tua_luau_lowering_plan", source)
        assert lowering["status"] == "syntax-rejected", lowering
        escaped = 'local zero = "\\0"\nreturn zero\n'
        valid = read_owned(session.lib, "tua_luau_scan_requires", escaped)
        assert valid["status"] == "checked", valid
        plan = read_owned(session.lib, "tua_luau_lowering_plan", escaped)
        assert plan["status"] == "checked", plan
        return {"scan": scan, "rejected": rejected, "lowering": lowering, "escaped": plan}


def verify_runtime_output_scope(library):
    foreign = "output/foreign.lua"
    unavailable = "return table.freeze({})\n"
    request = initial("return 1\n", runtimeOutputModules=[foreign])
    request["sourceChanges"][foreign] = {"version": 2, "text": unavailable}
    with Session(library) as session:
        disconnected = session(request)
        assert disconnected["status"] == "checked", disconnected
        assert any(item["module"] == foreign and item.get("code") == "RuntimeCapability"
                   for item in disconnected["diagnostics"]), disconnected
        cursor = delta(1, 1)
        cursor["queries"] = []
        warm = session(cursor)
        assert warm["status"] == "checked" and warm["metrics"]["validatedModules"] == 0, warm
        direct = session(dict(cursor, entry=foreign))
        assert direct["status"] == "preflight-rejected", direct
        assert any(item["module"] == foreign and item.get("code") == "RuntimeCapability"
                   for item in direct["diagnostics"]), direct
        restored = session(cursor)
        assert restored["status"] == "checked" and not restored["metrics"]["frontendRebuilt"], restored

        compiler = delta(2, 1)
        arguments = ", ".join(str(index) for index in range(260))
        compiler.update(queries=[], sourceChanges={foreign: {
            "version": 3, "text": f"return table.freeze({{{arguments}}}), {arguments}\n",
        }})
        illegal = session(compiler)
        assert illegal["status"] == "preflight-rejected", illegal
        assert any(item["module"] == foreign and item["origin"] == "compiler"
                   for item in illegal["diagnostics"]), illegal

        non_executing = delta(3, 2)
        non_executing.update(queries=[], sourceChanges={foreign: {
            "version": 4, "text": "type function NeverRun() return types.number end\n" + unavailable,
        }})
        blocked = session(non_executing)
        assert blocked["status"] == "preflight-rejected", blocked
        assert any(item["module"] == foreign and "type functions" in item["message"]
                   for item in blocked["diagnostics"]), blocked
        return {"disconnected": disconnected, "warm": warm, "direct": direct,
                "restored": restored, "illegal": illegal, "nonExecuting": blocked}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    report = {"target": verify_target(args.library), "recovery": verify_recovery(args.library),
              "stockDotRecovery": verify_stock_dot_recovery(args.library),
              "fatalParse": verify_fatal_parse(args.library),
              "sourceText": verify_source_text(args.library),
              "runtimeOutputScope": verify_runtime_output_scope(args.library)}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(f"PASS {args.output}: {hashlib.sha256(args.output.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    main()
