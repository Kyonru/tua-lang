#!/usr/bin/env python3
"""Matched native-session measurements, not LSP/widget latency measurements."""

import argparse
import copy
import ctypes
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import resource
import statistics
import subprocess
import sys
import threading
import time
from contextlib import contextmanager


HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "domains"))
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify import query, request as ordinary_request
from verify_native import ecs_request, signals_request


def encode(request):
    return json.dumps(request, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def rss_mib():
    # ru_maxrss is bytes on macOS, KiB on Linux. This is the process high-water
    # mark including Python, not live retained type graph memory.
    raw = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return raw / (1024 * 1024 if platform.system() == "Darwin" else 1024)


def fixture(name):
    if name in ("ordinary", "ordinary100"):
        base = ordinary_request()
        base["queries"].append(query(
            base["sources"]["main.tua"], "imported_field",
            "initial.score", len("initial.s"),
        ))
        if name == "ordinary100":
            # Real dependencies: one entry, two existing imported modules,
            # 96 additional independent imports, and one unreachable module.
            source = base["sources"]["main.tua"]
            additions = []
            for i in range(96):
                module = f"extra{i:03}.luau"
                literal = "./" + module.removesuffix(".luau")
                base["sources"][module] = "--!strict\nreturn { n = 7 }\n"
                base["edges"].append({
                    "from": "main.tua", "literal": literal, "to": module,
                })
                additions.append(f'local extra{i:03} = require("{literal}")\n')
            # Append before final return, leaving authored query positions alone.
            base["sources"]["main.tua"] = source.replace(
                "\nreturn {\n", "\n" + "".join(additions) + "return {\n",
            )
        target, key = "stats.luau", "imported_field"
        before, after = "number", "string"
        changed = base["sources"][target].replace(
            "score: number", "score: string",
        ).replace("score = 7", 'score = "seven"')
    elif name == "ecs":
        base = ecs_request()
        target, key = "components.tua", "wrapper_fields"
        before, after = "string", "boolean"
        changed = base["sources"][target].replace(
            'label = "string"', 'label = "boolean"',
        )
    elif name == "signals":
        base = signals_request()
        target, key = "emitters.luau", "reason"
        before, after = "string", "boolean"
        changed = base["sources"][target].replace('"pause"', "false")
    else:
        raise ValueError(name)
    assert changed != base["sources"][target]
    base["sources"]["unrelated.luau"] = "--!strict\nreturn 7\n"
    base["metrics"] = True
    edited = copy.deepcopy(base)
    edited["sources"][target] = changed
    return base, edited, target, key, before, after


class Engine:
    def __init__(self, library, control):
        lib = ctypes.CDLL(str(library.resolve()))
        prefix = "tua_perf_" if control else "tua_luau_spike_"
        self.control = control
        self.projection_key = None
        self.projected_bytes = None
        self.session_new = self.bind(lib, prefix + "session_new", [], ctypes.c_void_p)
        self.session_free = self.bind(lib, prefix + "session_free", [ctypes.c_void_p])
        self.cancel_new = self.bind(lib, prefix + "cancellation_new", [], ctypes.c_void_p)
        self.cancel_free = self.bind(lib, prefix + "cancellation_free", [ctypes.c_void_p])
        self.cancel = self.bind(lib, prefix + "cancel", [ctypes.c_void_p])
        self.free = self.bind(lib, prefix + "free", [ctypes.c_void_p])
        self.analyze = self.bind(
            lib, prefix + "session_analyze",
            [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p],
            ctypes.c_void_p,
        )
        if control:
            self.project = self.bind(
                lib, "tua_perf_project", [ctypes.c_char_p, ctypes.c_size_t],
                ctypes.c_void_p,
            )

    @staticmethod
    def bind(lib, symbol, argtypes, restype=None):
        function = getattr(lib, symbol)
        function.argtypes = argtypes
        function.restype = restype
        return function

    def owned(self, ptr):
        assert ptr, "native allocation failed"
        try:
            raw = ctypes.string_at(ptr)
            return json.loads(raw), len(raw)
        finally:
            self.free(ptr)

    def prepare(self, request):
        raw = encode(request)
        projection_ms = 0.0
        if self.control and "domainProjection" in request:
            if raw == self.projection_key:
                return self.projected_bytes, projection_ms
            start = time.perf_counter_ns()
            projected, _ = self.owned(self.project(raw, len(raw)))
            assert "sources" in projected, projected
            self.projection_key = raw
            self.projected_bytes = encode(projected)
            raw = self.projected_bytes
            projection_ms = (time.perf_counter_ns() - start) / 1e6
        return raw, projection_ms

    @contextmanager
    def session(self):
        handle = self.session_new()
        assert handle, "session allocation failed"
        try:
            yield handle
        finally:
            self.session_free(handle)

    def call(self, handle, request, phase, samples, cancel=None):
        raw, projection = self.prepare(request)
        token = self.cancel_new()
        assert token, "cancellation allocation failed"
        timer = None
        fired = threading.Event()

        def cancel_now():
            self.cancel(token)
            fired.set()

        try:
            if cancel == "pre":
                cancel_now()
            elif cancel is not None:
                timer = threading.Timer(cancel, cancel_now)
            cpu_start = time.process_time_ns()
            wall_start = time.perf_counter_ns()
            if timer is not None:
                timer.start()
            response, size = self.owned(self.analyze(handle, raw, len(raw), token))
            wall_ms = (time.perf_counter_ns() - wall_start) / 1e6
            cpu_ms = (time.process_time_ns() - cpu_start) / 1e6
        finally:
            if timer is not None:
                timer.cancel()
                timer.join()
            self.cancel_free(token)
        samples.append({
            "phase": phase,
            "revision": request["revision"],
            "wallMs": wall_ms,
            "cpuMs": cpu_ms,
            "controlProjectionMsExcluded": projection,
            "responseBytes": size,
            "status": response["status"],
            "diagnosticCount": len(response.get("diagnostics", [])),
            "metrics": response.get("metrics"),
            "peakRssMiB": rss_mib(),
            "cancellationDelivered": fired.is_set(),
        })
        return response


def expected(result, key, typ, clean, source_count):
    assert result["status"] == "checked", result
    assert bool(result["diagnostics"]) != clean, result
    queries = {q["id"]: q for q in result["queries"]}
    assert queries[key]["type"] == typ, queries
    assert 0 < result["metrics"]["retainedModules"] <= source_count, result
    return queries[key]


def checked_empty(result):
    assert result["status"] == "checked", result
    metrics = result["metrics"]
    assert not metrics["checkedModules"], metrics
    assert not metrics["dirtyModules"], metrics
    assert not metrics["frontendRebuilt"], metrics
    assert not metrics["projectionRecomputed"], metrics
    assert metrics["validatedModules"] == 0, metrics


def clean_request(template, revision):
    request = copy.deepcopy(template)
    request["revision"] = revision
    return request


def run_fixture(args):
    engine = Engine(args.library, args.engine == "upstream")
    name = args.fixture
    base, edited, target, key, before, after = fixture(name)
    count = len(base["sources"])
    samples = []
    cold_reference = None
    for _ in range(args.cold_rounds):
        with engine.session() as handle:
            result = engine.call(handle, base, "cold", samples)
            current = expected(result, key, before, True, count)
            if cold_reference is None:
                cold_reference = current
            else:
                assert cold_reference == current, (cold_reference, current)
    revision = 1
    with engine.session() as handle:
        result = engine.call(handle, base, "session-start", samples)
        assert expected(result, key, before, True, count) == cold_reference
        for _ in range(args.warm_rounds):
            result = engine.call(handle, base, "warm", samples)
            checked_empty(result)
            assert expected(result, key, before, True, count) == cold_reference

        for _ in range(args.edit_rounds):
            # Unreachable source changes should not invalidate the entry graph.
            revision += 1
            unrelated = clean_request(base, revision)
            unrelated["sources"]["unrelated.luau"] = (
                f"--!strict\nreturn {revision}\n"
            )
            result = engine.call(handle, unrelated, "unrelated-edit", samples)
            assert expected(result, key, before, True, count) == cold_reference
            assert not result["metrics"]["checkedModules"], result
            assert not result["metrics"]["frontendRebuilt"], result

            revision += 1
            local = clean_request(unrelated, revision)
            local["sources"][base["entry"]] += f"\n-- edit {revision}\n"
            result = engine.call(handle, local, "local-edit", samples)
            assert expected(result, key, before, True, count) == cold_reference
            assert set(result["metrics"]["checkedModules"]) == {base["entry"]}, result
            assert not result["metrics"]["frontendRebuilt"], result

            revision += 1
            changed = clean_request(local, revision)
            changed["sources"][target] = edited["sources"][target]
            result = engine.call(handle, changed, "dependency-edit", samples)
            expected(result, key, after, False, count)
            assert base["entry"] in result["metrics"]["checkedModules"], result
            # A returned owned result is not a view into the changed type graph.
            negative_snapshot = encode(result)
            result_after = engine.call(handle, changed, "dependency-warm", samples)
            checked_empty(result_after)
            expected(result_after, key, after, False, count)
            assert encode(result) == negative_snapshot

            revision += 1
            restored = clean_request(base, revision)
            result = engine.call(handle, restored, "restore", samples)
            assert expected(result, key, before, True, count) == cold_reference
            stale = engine.call(handle, changed, "stale", samples)
            assert stale["status"] == "stale" and not stale["queries"], stale

        # Exercise reachable module identity churn (resolver edges replaced)
        # rather than merely changing a cached module's body. Its old identity
        # must not be retained in the rebuilt graph.
        if name.startswith("ordinary"):
            for index in range(args.edit_rounds):
                revision += 1
                renamed = clean_request(base, revision)
                replacement = f"renamed{index:03}.luau"
                renamed["sources"][replacement] = renamed["sources"].pop(target)
                for edge in renamed["edges"]:
                    if edge["to"] == target:
                        edge["to"] = replacement
                result = engine.call(handle, renamed, "rename", samples)
                expected(result, key, before, True, count)
                metrics = result["metrics"]
                assert replacement in metrics["checkedModules"], metrics
                assert target not in metrics["checkedModules"], metrics
                assert metrics["frontendRebuilt"], metrics
            if args.edit_rounds:
                revision += 1
                result = engine.call(
                    handle, clean_request(base, revision), "rename-restore", samples,
                )
                assert expected(result, key, before, True, count) == cold_reference

        # Keep revision, identity and cache recovery explicit even if the
        # parser rejects an incomplete edit before the solver runs.
        revision += 1
        incomplete = clean_request(base, revision)
        incomplete["sources"][base["entry"]] += "\nlocal incomplete = (\n"
        incomplete["queries"] = []
        # For projection fixtures, the upstream control projection may reject
        # malformed inputs before its Frontend is called; ordinary is sufficient
        # to exercise incremental incomplete source for both engines.
        if "domainProjection" not in base:
            result = engine.call(handle, incomplete, "incomplete", samples)
            assert result["status"] in ("checked", "preflight-rejected"), result
            assert result["diagnostics"], result

        revision += 1
        restored = clean_request(base, revision)
        result = engine.call(handle, restored, "incomplete-recovery", samples)
        assert expected(result, key, before, True, count) == cold_reference

        revision += 1
        result = engine.call(
            handle, clean_request(base, revision), "pre-cancel", samples, cancel="pre",
        )
        assert result["status"] == "cancelled", result
        assert not result["queries"], result
        revision += 1
        result = engine.call(
            handle, clean_request(base, revision), "cancel-recovery", samples,
        )
        assert expected(result, key, before, True, count) == cold_reference

        # Exercise cancellation during a new cold check. With short fixtures
        # the request may finish before the timer; distinguish that race.
        for _ in range(args.cancel_rounds):
            with engine.session() as fresh:
                result = engine.call(
                    fresh, clean_request(base, 1), "in-flight-cancel", samples,
                    cancel=args.cancel_delay_ms / 1000,
                )
                assert result["status"] in ("cancelled", "checked"), result
                if result["status"] == "cancelled":
                    assert not result["queries"], result
                else:
                    expected(result, key, before, True, count)
                result = engine.call(
                    fresh, clean_request(base, 2), "in-flight-recovery", samples,
                )
                assert expected(result, key, before, True, count) == cold_reference

        # No implicit whole-project UI claim. This model intentionally
        # serializes a fixed background burst on one persistent session.
        # Report foreground queue+service latency and all-request completion
        # time; this is an in-process harness, not an LSP transport.
        contention = []
        current = clean_request(base, revision)
        for _ in range(args.contention_rounds):
            start = time.perf_counter()
            completed = []
            foreground = None
            for i in range(args.burst_size):
                if foreground is None and time.perf_counter() - start >= args.foreground_delay_ms / 1000:
                    fg_start = time.perf_counter()
                    result = engine.call(handle, current, "foreground", samples)
                    fg_end = time.perf_counter()
                    checked_empty(result)
                    assert expected(result, key, before, True, count) == cold_reference
                    foreground = {
                        "backgroundCompletedBeforeForeground": i,
                        "arrivalToResultMs": (fg_end - start) * 1000 - args.foreground_delay_ms,
                        "serviceMs": (fg_end - fg_start) * 1000,
                    }
                result = engine.call(handle, current, "background", samples)
                checked_empty(result)
                completed.append((time.perf_counter() - start) * 1000)
            if foreground is None:
                remaining = max(0, args.foreground_delay_ms / 1000 - (time.perf_counter() - start))
                time.sleep(remaining)
                fg_start = time.perf_counter()
                result = engine.call(handle, current, "foreground", samples)
                fg_end = time.perf_counter()
                checked_empty(result)
                assert expected(result, key, before, True, count) == cold_reference
                foreground = {
                    "backgroundCompletedBeforeForeground": args.burst_size,
                    "arrivalToResultMs": (fg_end - start) * 1000 - args.foreground_delay_ms,
                    "serviceMs": (fg_end - fg_start) * 1000,
                }
            foreground["allRequestCompletionMs"] = completed + [
                foreground["arrivalToResultMs"] + args.foreground_delay_ms,
            ]
            contention.append(foreground)

        # Alternate valid and invalid authored snapshots across a long-lived
        # session; sample high-water RSS and retained module count each cycle.
        # Use the same workload/rate and durations on both engines.
        soak = []
        soak_start = time.perf_counter()
        initial_peak = rss_mib()
        index = 0
        while time.perf_counter() - soak_start < args.soak_seconds:
            start = time.perf_counter()
            revision += 1
            current = clean_request(edited if index % 2 == 0 else base, revision)
            typ, clean = (after, False) if index % 2 == 0 else (before, True)
            result = engine.call(handle, current, "soak-edit", samples)
            expected(result, key, typ, clean, count)
            result = engine.call(handle, current, "soak-warm", samples)
            checked_empty(result)
            expected(result, key, typ, clean, count)
            soak.append({
                "elapsedSeconds": time.perf_counter() - soak_start,
                "peakRssMiB": rss_mib(),
                "retainedModules": result["metrics"]["retainedModules"],
            })
            index += 1
            time.sleep(max(0.0, args.soak_interval - (time.perf_counter() - start)))
        soak_elapsed = time.perf_counter() - soak_start
        final_rss = rss_mib()
    return {
        "engine": args.engine,
        "fixture": name,
        "fixtureSha256": digest(encode(base)),
        "overlaySha256": digest(encode(edited)),
        "sourceCount": count,
        "librarySha256": digest(args.library.read_bytes()),
        "coldReferenceQuery": cold_reference,
        "samples": samples,
        "contention": contention,
        "soak": {
            "durationSeconds": soak_elapsed,
            "requestedSeconds": args.soak_seconds,
            "initialPeakRssMiB": initial_peak,
            "samples": soak,
        },
        "finalPeakRssMiB": final_rss,
    }


def percentile(values, fraction):
    return sorted(values)[math.ceil(len(values) * fraction) - 1]


def summary(result):
    phases = {}
    for name in sorted({sample["phase"] for sample in result["samples"]}):
        samples = [sample for sample in result["samples"] if sample["phase"] == name]
        phases[name] = {
            "count": len(samples),
            "statuses": sorted({sample["status"] for sample in samples}),
            "wallP50Ms": statistics.median(s["wallMs"] for s in samples),
            "wallP95Ms": percentile([s["wallMs"] for s in samples], 0.95),
            "cpuP95Ms": percentile([s["cpuMs"] for s in samples], 0.95),
            "controlProjectionP95MsExcluded": percentile(
                [s["controlProjectionMsExcluded"] for s in samples], 0.95,
            ),
            "maxCheckedModules": max(len(s["metrics"]["checkedModules"]) for s in samples),
            "maxValidatedModules": max(s["metrics"]["validatedModules"] for s in samples),
            "projectionRecomputes": sum(s["metrics"]["projectionRecomputed"] for s in samples),
            "frontendRebuilds": sum(s["metrics"]["frontendRebuilt"] for s in samples),
            "maxRetainedModules": max(s["metrics"]["retainedModules"] for s in samples),
            "cancellationsDelivered": sum(s["cancellationDelivered"] for s in samples),
        }
    if result["contention"]:
        phases["contention"] = {
            "foregroundP95Ms": percentile(
                [s["arrivalToResultMs"] for s in result["contention"]], 0.95,
            ),
            "allRequestP95Ms": percentile(
                [ms for s in result["contention"] for ms in s["allRequestCompletionMs"]], 0.95,
            ),
            "roundsWithoutOverlap": sum(
                s["backgroundCompletedBeforeForeground"] == len(s["allRequestCompletionMs"]) - 1
                for s in result["contention"]
            ),
        }
    return {
        "phases": phases,
        "peakRssMiB": result["finalPeakRssMiB"],
        "soakCycles": len(result["soak"]["samples"]),
        "soakSeconds": result["soak"]["durationSeconds"],
        "soakHighWaterGrowthMiB": (
            result["finalPeakRssMiB"] - result["soak"]["initialPeakRssMiB"]
        ) if result["soak"]["samples"] else None,
    }


def options(parser):
    parser.add_argument("--cold-rounds", type=int, default=5)
    parser.add_argument("--warm-rounds", type=int, default=20)
    parser.add_argument("--edit-rounds", type=int, default=20)
    parser.add_argument("--cancel-rounds", type=int, default=5)
    parser.add_argument("--cancel-delay-ms", type=float, default=0.5)
    parser.add_argument("--contention-rounds", type=int, default=20)
    parser.add_argument("--burst-size", type=int, default=32)
    parser.add_argument("--foreground-delay-ms", type=float, default=10)
    parser.add_argument("--soak-seconds", type=float, default=0)
    parser.add_argument("--soak-interval", type=float, default=5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path)
    parser.add_argument("--upstream", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--fixture", choices=("ordinary", "ordinary100", "ecs", "signals"))
    parser.add_argument("--engine", choices=("upstream", "candidate"))
    parser.add_argument("--library", type=Path)
    options(parser)
    args = parser.parse_args()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    if args.engine:
        assert args.fixture and args.library
        result = run_fixture(args)
        args.out.write_text(json.dumps(result, indent=2) + "\n")
        return
    assert args.candidate and args.upstream
    args.out.mkdir(parents=True, exist_ok=True)
    fixtures = [args.fixture] if args.fixture else ["ordinary", "ecs", "signals", "ordinary100"]
    options_values = {
        key: value for key, value in vars(args).items()
        if key not in ("candidate", "upstream", "out", "fixture", "engine", "library")
    }
    report = {
        "host": {
            "platform": platform.platform(),
            "python": platform.python_version(),
            "cpuCount": os.cpu_count(),
        },
        "settings": options_values,
        "fixtures": {},
        "measurement": "persistent native C ABI, not LSP transport or visible editor latency",
        "harnessSha256": digest(Path(__file__).read_bytes()),
        "controlSourceSha256": digest((HERE / "upstream.cpp").read_bytes()),
        "pins": json.loads((HERE.parent / "analyzer/pins.json").read_text()),
    }
    for index, name in enumerate(fixtures):
        pair = {}
        engines = [("upstream", args.upstream), ("candidate", args.candidate)]
        if index % 2:
            engines.reverse()
        for engine, library in engines:
            output = args.out / f"{name}-{engine}.json"
            command = [
                sys.executable, str(Path(__file__).resolve()),
                "--fixture", name, "--engine", engine, "--library", str(library.resolve()),
                "--out", str(output.resolve()),
            ]
            for key, value in options_values.items():
                command.extend(["--" + key.replace("_", "-"), str(value)])
            subprocess.run(command, check=True, timeout=args.soak_seconds + 180)
            result = json.loads(output.read_text())
            print(name, engine, json.dumps(summary(result)), flush=True)
            pair[engine] = result
        upstream, candidate = pair["upstream"], pair["candidate"]
        assert candidate["fixtureSha256"] == upstream["fixtureSha256"]
        assert candidate["overlaySha256"] == upstream["overlaySha256"]
        assert candidate["coldReferenceQuery"]["type"] == upstream["coldReferenceQuery"]["type"]
        # Source projection maps original locations only in the candidate.
        if name.startswith("ordinary"):
            assert candidate["coldReferenceQuery"] == upstream["coldReferenceQuery"]
        reduced = {engine: summary(result) for engine, result in pair.items()}
        overhead = {}
        for phase in ("cold", "warm", "local-edit", "dependency-edit", "restore"):
            if phase in reduced["upstream"]["phases"]:
                control = reduced["upstream"]["phases"][phase]["wallP95Ms"]
                measured = reduced["candidate"]["phases"][phase]["wallP95Ms"]
                overhead[phase] = {
                    "deltaMs": measured - control,
                    "ratio": measured / control,
                }
        if name == "ordinary100" and args.warm_rounds and args.contention_rounds:
            # Migration M0's 100-module ceilings are useful gross regression
            # smoke checks here, but not a replacement for its frozen workload.
            for result in reduced.values():
                assert result["peakRssMiB"] <= 1024, result
                assert result["phases"]["warm"]["wallP95Ms"] <= 250, result
                assert result["phases"]["contention"]["allRequestP95Ms"] <= 1500, result
        report["fixtures"][name] = {
            "sourceCount": candidate["sourceCount"],
            "fixtureSha256": candidate["fixtureSha256"],
            "engines": reduced,
            "candidateVsUpstreamWallP95": overhead,
        }
        (args.out / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
