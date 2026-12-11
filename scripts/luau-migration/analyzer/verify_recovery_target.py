#!/usr/bin/env python3
"""Native recovery and stock library provenance: no fixture code is executed."""
import argparse
import hashlib
import json
from pathlib import Path

from verify_delta import Session, delta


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


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    report = {"target": verify_target(args.library), "recovery": verify_recovery(args.library)}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(f"PASS {args.output}: {hashlib.sha256(args.output.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    main()
