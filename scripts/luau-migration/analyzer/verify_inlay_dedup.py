#!/usr/bin/env python3
"""Actual large document hints, stable first-occurrence order vs pre-dedup control."""
import argparse
import hashlib
import json
from pathlib import Path
from statistics import median
from time import monotonic_ns

from verify_delta import Session, delta
from verify_editor_intelligence import initial


def fixture(root, count):
    src = root / f"project-{count}" / "src"
    sources = {path.relative_to(src).as_posix(): path.read_text()
               for path in sorted(src.rglob("*.tua"))}
    assert len(sources) == count
    # This is the deterministic generator-owned fixture edge graph. The
    # actual production LSP profile separately exercises shared resolution.
    edges = [{"from": "main.tua", "literal": path.removesuffix(".tua").replace("/", "."), "to": path}
             for path in sources if path != "main.tua"]
    source = sources["main.tua"]
    lines = source.split("\n")
    queries = [{"id": f"range-{row}", "line": 0, "column": 0, "complete": False,
                "operation": "inlay-hints", "range": {"start": [row, 0],
                "end": [len(lines)-1, len(lines[-1].encode())]}} for row in range(12)]
    return sources, edges, queries


def run(library, sources, edges, queries):
    request = initial(sources, "main.tua", [queries[0]], edges=edges)
    request["includeUsageFacts"] = False
    samples, facts = [], []
    with Session(library) as native:
        first = native(request)
        assert first["status"] == "checked" and first["usageFactsIncluded"] is False, first
        for query in queries:
            warm = delta(1, 1)
            warm.update(entry="main.tua", queries=[query], allowIncomplete=True,
                        includeUsageFacts=False)
            start = monotonic_ns()
            result = native(warm)
            samples.append((monotonic_ns()-start)/1e6)
            assert result["status"] == "checked" and not result["metrics"]["checkedModules"], result
            details = result["queries"][0]["details"]
            hints = details["hints"]
            assert len(hints) > 0
            keys = [(tuple(hint["position"]), hint["label"], hint["kind"]) for hint in hints]
            assert len(keys) == len(set(keys)), "duplicate authored inlay identity"
            # Preserve original order, all exact labels/positions, and kinds.
            facts.append(details)
    return samples, facts


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library",type=Path,required=True)
    parser.add_argument("--control",type=Path,required=True)
    parser.add_argument("--fixtures",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True)
    args=parser.parse_args()
    report={"scope":"Native varied range discovery; not quiet protocol or UI timing", "fixtures":{}}
    for count in (100,1000):
        sources,edges,queries=fixture(args.fixtures,count)
        before,old=run(args.control,sources,edges,queries)
        after,new=run(args.library,sources,edges,queries)
        assert old==new, f"{count}: hints changed after exact dedup"
        report["fixtures"][str(count)]={"controlSamplesMs":before,"candidateSamplesMs":after,
            "controlMedianMs":median(before),"candidateMedianMs":median(after),
            "hintCounts":[len(row["hints"]) for row in new],"exactHintsSha256":digest(new)}
        print(f"PASS {count} modules: exact {len(new[0]['hints'])} hints, stable order")
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(report,indent=2)+"\n")


if __name__=="__main__":
    main()
