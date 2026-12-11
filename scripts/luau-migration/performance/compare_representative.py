#!/usr/bin/env python3
"""Compare matched M0 representative latency and memory budgets without hiding failures."""
import argparse
import hashlib
import json
from pathlib import Path

CLI_SETTINGS = ("coldRepeat", "warmRepeat", "contentionRepeat", "backgroundBurst",
                "contentionDelayMs", "requestTimeoutMs", "workspaceWarmTimeoutMs", "inlineStatistical")
EXPECTED_SETTINGS = {"coldRepeat": 5, "warmRepeat": 20, "contentionRepeat": 20,
                     "backgroundBurst": 32, "contentionDelayMs": 10,
                     "requestTimeoutMs": 60_000, "workspaceWarmTimeoutMs": 120_000,
                     "inlineStatistical": False}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def metric(old, new, field="p95Ms", limit=5):
    if not old or not new or old["runs"] != new["runs"] or old["runs"] <= 0:
        return {"status": "unqualified", "reason": "unmatched sample count"}
    previous, current = old[field], new[field]
    change = (current / previous - 1) * 100 if previous > 0 else None
    return {"baselineMs": previous, "candidateMs": current, "metric": field,
            "changePercent": change, "maxRegressionPercent": limit,
            "status": ("informational" if limit is None else
                       "within-budget" if change is not None and change <= limit else "over-budget")}


def absolute(value, maximum, unit):
    return {"value": value, "limit": maximum, "unit": unit,
            "status": "within-budget" if 0 < value <= maximum else "over-budget"}


def compare(baseline, candidates):
    assert baseline["passed"], "frozen baseline report failed"
    for config in [baseline, *candidates]:
        for key in CLI_SETTINGS:
            assert config["configuration"][key] == EXPECTED_SETTINGS[key], (key, config["configuration"])
    prior = {row["name"]: row for row in baseline["fixtures"]}
    rows = {}
    for report in candidates:
        assert report["fixtureManifest"]["language"] == "luau", "candidate did not adopt upstream language"
        for current in report["fixtures"]:
            name = current["name"]
            assert name in ("project-100", "project-1000") and name not in rows, name
            old = prior[name]
            row = {"candidateGatePassed": report["passed"], "sourceFileCount": current["sourceFileCount"],
                   "baselineSourceHash": old["contentHash"], "candidateSourceHash": current["contentHash"],
                   "baselineLines": old["sourceLineCount"], "candidateLines": current["sourceLineCount"]}
            rows[name] = row
            if "failure" in current:
                row.update(status="failed-workload", failure=current["failure"])
                continue
            assert current["sourceFileCount"] == old["sourceFileCount"]
            # The matched 1000-module workload retains all 999 literal
            # dependency edges/bindings; fourteen ordinary block-delimiter
            # lines qualify the stock VM's active-local limit. Generator tests
            # assert exact binding/edge equivalence, not a fake identical SHA.
            if name == "project-100":
                assert current["contentHash"] == old["contentHash"]
                assert current["sourceLineCount"] == old["sourceLineCount"]
                row["sourceQualification"] = "byte-identical"
            else:
                assert current["sourceLineCount"] == old["sourceLineCount"] + 14
                row["sourceQualification"] = "same 999 require bindings/edges scoped to <=150 active locals"
            limits = {}
            for label in ("completion", "hover", "definition", "inlayHint"):
                limits[f"warm-{label}"] = metric(old["latency"][label]["warm"], current["latency"][label]["warm"])
                limits[f"cold-{label}"] = metric(old["latency"][label]["cold"], current["latency"][label]["cold"], limit=None)
            limits["diagnostics"] = metric(old["diagnostics"]["firstPublishAfterChange"],
                                             current["diagnostics"]["firstPublishAfterChange"])
            limits["contention-completion"] = absolute(current["requestAge"]["completionAfterChange"]["p95Ms"], 1500, "ms")
            limits["warm-absolute"] = absolute(current["latency"]["completion"]["warm"]["p95Ms"], 250, "ms")
            limits["retained-rss"] = absolute(current["memory"]["peakMiB"], 1024 if name == "project-100" else 4096, "MiB")
            limits["retained-rss"]["baselineMiB"] = old["memory"]["peakMiB"]
            row["metrics"] = limits
            row["candidateValidationFailures"] = current["validationFailures"]
            row["staleResults"] = current["contention"]["staleResultCount"]
            row["status"] = "within-budget" if report["passed"] and all(
                fact["status"] in ("within-budget", "informational") for fact in limits.values()
            ) else "budget-review-required"
    assert set(rows) == {"project-100", "project-1000"}, "need both complete matched representative scales"
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, nargs="+", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = compare(json.loads(args.baseline.read_text()),
                   [json.loads(path.read_text()) for path in args.candidate])
    report = {"baselineSha256": sha(args.baseline), "candidateSha256": [sha(path) for path in args.candidate],
              "fixtures": rows}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    assert not args.output.exists(), "preserve prior evidence"
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    for name, row in rows.items():
        print(name, row["status"])
    raise SystemExit(0 if all(row["status"] == "within-budget" for row in rows.values()) else 2)


if __name__ == "__main__":
    main()
