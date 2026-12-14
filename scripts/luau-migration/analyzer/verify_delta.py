#!/usr/bin/env python3
"""M2 native ABI transaction tests with inert, deterministic fixtures."""

import argparse
import copy
import ctypes
import json
from pathlib import Path
from threading import Timer


class Session:
    def __init__(self, path):
        self.lib = ctypes.CDLL(str(path.resolve()))
        self.new = self.bind("tua_luau_spike_session_new", [], ctypes.c_void_p)
        self.release = self.bind("tua_luau_spike_session_free", [ctypes.c_void_p])
        self.cancel_new = self.bind("tua_luau_spike_cancellation_new", [], ctypes.c_void_p)
        self.cancel = self.bind("tua_luau_spike_cancel", [ctypes.c_void_p])
        self.cancel_free = self.bind("tua_luau_spike_cancellation_free", [ctypes.c_void_p])
        self.free = self.bind("tua_luau_spike_free", [ctypes.c_void_p])
        self.apply = self.bind(
            "tua_luau_session_apply",
            [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p],
            ctypes.c_void_p,
        )
        self.handle = self.new()
        assert self.handle

    def bind(self, name, args, result=None):
        fn = getattr(self.lib, name)
        fn.argtypes = args
        fn.restype = result
        return fn

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.release(self.handle)

    def __call__(self, request, pre_cancel=False, *, cancel_after=None):
        data = json.dumps(request).encode()
        token = self.cancel_new()
        assert token
        timer = None
        try:
            if pre_cancel:
                self.cancel(token)
            elif cancel_after is not None:
                timer = Timer(cancel_after, self.cancel, (token,))
                timer.start()
            result = self.apply(self.handle, data, len(data), token)
            assert result
            try:
                response = json.loads(ctypes.string_at(result))
            finally:
                self.free(result)
        finally:
            if timer is not None:
                timer.cancel()
                timer.join()
            self.cancel_free(token)
        assert response["version"] == 2
        assert response["revision"] == request["revision"]
        return response


MAIN = "main.tua"
DEP = "stats.luau"
NUMBER = "return { score = 5 }\n"
STRING = 'return { score = "five" }\n'
AUTHOR = '--!strict\nlocal stats = require("./stats")\nlocal score: number = stats.score\nreturn score\n'


def delta(revision, base):
    return {
        "version": 2,
        "revision": revision,
        "baseRevision": base,
        "entry": MAIN,
        "sourceChanges": {},
        "removedSources": [],
        "edgeChanges": [],
        "queries": [{"id": "score", "line": 2, "column": 31, "complete": True}],
    }


def checked(result, revision, clean=True):
    assert result["status"] == "checked", result
    assert result["acceptedRevision"] == revision, result
    assert bool(result["diagnostics"]) != clean, result


def rejected(result, status, accepted):
    assert result["status"] == status, result
    assert result["acceptedRevision"] == accepted, result
    assert not result["queries"], result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    initial = delta(1, None)
    initial.update({
        "sourceChanges": {
            MAIN: {"version": 1, "text": AUTHOR},
            DEP: {"version": 2, "text": NUMBER},
        },
        "edgeChanges": [{"from": MAIN, "literal": "./stats", "to": DEP}],
        "definitions": "",
        "strictness": "strict",
        "moduleStrictness": {},
        "nativeDomains": [],
        "domainProjection": "",
    })
    report = {}
    with Session(args.library) as session:
        report["initial"] = first = session(initial)
        checked(first, 1)
        assert first["metrics"]["receivedSources"] == 2
        assert first["metrics"]["receivedEdges"] == 1
        assert first["imports"]["stats"] == DEP

        report["warm"] = warm = session(delta(1, 1))
        checked(warm, 1)
        assert warm["queries"] == first["queries"]
        assert warm["metrics"]["receivedSources"] == 0
        assert warm["metrics"]["receivedEdges"] == 0
        assert not warm["metrics"]["checkedModules"]

        edited = delta(2, 1)
        edited["sourceChanges"] = {DEP: {"version": 3, "text": STRING}}
        conflict = copy.deepcopy(edited)
        conflict["revision"] = 1
        report["conflictingRevision"] = session(conflict)
        rejected(report["conflictingRevision"], "conflict", 1)

        wrong_base = copy.deepcopy(edited)
        wrong_base["baseRevision"] = 0
        report["wrongBase"] = session(wrong_base)
        rejected(report["wrongBase"], "stale", 1)

        report["preCancel"] = session(edited, pre_cancel=True)
        rejected(report["preCancel"], "cancelled", 1)

        report["edited"] = changed = session(edited)
        checked(changed, 2, clean=False)
        assert changed["metrics"]["receivedSources"] == 1
        assert changed["metrics"]["receivedEdges"] == 0
        assert not changed["metrics"]["frontendRebuilt"]

        # Invalid transaction must not advance accepted identity or partially
        # delete the dependency while its resolution edge still exists.
        dangling = delta(3, 2)
        dangling["removedSources"] = [DEP]
        report["danglingEdge"] = session(dangling)
        rejected(report["danglingEdge"], "adapter-error", 2)

        # An authored syntax error IS accepted input, just not a valid check.
        malformed = delta(3, 2)
        malformed["sourceChanges"] = {DEP: {"version": 4, "text": "local n = (\n"}}
        report["syntax"] = session(malformed)
        rejected(report["syntax"], "preflight-rejected", 3)
        assert report["syntax"]["diagnostics"]

        restore = delta(4, 3)
        restore["sourceChanges"] = {DEP: {"version": 5, "text": NUMBER}}
        report["restored"] = session(restore)
        checked(report["restored"], 4)
        assert report["restored"]["queries"] == first["queries"]

        rename = delta(5, 4)
        renamed = "renamed.lua"
        rename["sourceChanges"] = {renamed: {"version": 6, "text": NUMBER}}
        rename["removedSources"] = [DEP]
        rename["edgeChanges"] = [{"from": MAIN, "literal": "./stats", "to": renamed}]
        report["renamed"] = session(rename)
        checked(report["renamed"], 5)
        assert report["renamed"]["imports"]["stats"] == renamed
        assert DEP not in report["renamed"]["metrics"]["checkedModules"]
        assert report["renamed"]["metrics"]["retainedModules"] == 2

        regressed = delta(6, 5)
        regressed["sourceChanges"] = {renamed: {"version": 1, "text": STRING}}
        report["regressedSourceVersion"] = session(regressed)
        rejected(report["regressedSourceVersion"], "adapter-error", 5)

        report["final"] = session(delta(6, 5))
        checked(report["final"], 6)
        assert report["final"]["imports"]["stats"] == renamed
        assert report["final"]["queries"] == first["queries"]
    # Overload secondary diagnostics can omit moduleName in upstream. Scope
    # them to the actual owning checked dependency, not the requested entry,
    # and preserve ownership when a warm check reuses cached errors.
    overload = delta(1, None)
    overload_source = (
        "--!strict\n"
        "local function contract(): ((number) -> number) & ((string) -> string)\n"
        '  error("analysis only")\n'
        "end\n"
        "local choose = contract()\n"
        "return choose(true)\n"
    )
    overload.update({
        "sourceChanges": {
            MAIN: {"version": 1, "text": 'return require("./overload")\n'},
            "overload.luau": {"version": 2, "text": overload_source},
        },
        "edgeChanges": [{"from": MAIN, "literal": "./overload", "to": "overload.luau"}],
        "definitions": "",
        "strictness": "strict",
        "moduleStrictness": {},
        "nativeDomains": [],
        "domainProjection": "",
        "queries": [],
    })
    with Session(args.library) as session:
        report["overloadDependency"] = response = session(overload)
        checked(response, 1, clean=False)
        secondary = [
            item for item in response["diagnostics"]
            if "Available overloads" in item["message"]
        ]
        assert secondary, response
        assert all(
            item["module"] == "overload.luau" and item["severity"] == "info"
            for item in secondary
        ), response
        assert response["metrics"]["attributedDiagnostics"] > 0
        warm = delta(1, 1)
        warm["queries"] = []
        report["overloadDependencyWarm"] = response = session(warm)
        checked(response, 1, clean=False)
        assert response["diagnostics"] == report["overloadDependency"]["diagnostics"]
        assert response["metrics"]["attributedDiagnostics"] == 0
        assert not response["metrics"]["checkedModules"]

    # The production boundary must not inherit the 128-module M1 fixture
    # limit. One thousand actual reachable sources exercise the retained
    # graph and demonstrate that subsequent queries carry no source bytes.
    large = delta(1, None)
    modules = {
        f"module{i:04}.luau": {
            "version": i + 2,
            "text": "return { score = 7 }\n",
        }
        for i in range(999)
    }
    source = "--!strict\n" + "".join(
        f'do\n  local value = require("./{name.removesuffix(".luau")}")\nend\n'
        for name in modules
    ) + "return 0\n"
    large.update({
        "sourceChanges": {
            MAIN: {"version": 1, "text": source},
            **modules,
        },
        "edgeChanges": [
            {"from": MAIN, "literal": "./" + name.removesuffix(".luau"), "to": name}
            for name in modules
        ],
        "definitions": "",
        "strictness": "strict",
        "moduleStrictness": {},
        "nativeDomains": [],
        "domainProjection": "",
        "queries": [],
    })
    with Session(args.library) as session:
        report["largeInitial"] = response = session(large)
        checked(response, 1)
        assert response["metrics"]["receivedSources"] == 1000
        assert response["metrics"]["retainedModules"] == 1000
        warm = delta(1, 1)
        warm["queries"] = []
        report["largeWarm"] = response = session(warm)
        checked(response, 1)
        assert response["metrics"]["receivedSources"] == 0
        assert response["metrics"]["receivedEdges"] == 0
        assert response["metrics"]["validatedModules"] == 0
        assert not response["metrics"]["checkedModules"]
        edit = delta(2, 1)
        edit["queries"] = []
        edit["sourceChanges"] = {
            "module0000.luau": {"version": 1001, "text": "return { score = 8 }\n"}
        }
        report["largeEdit"] = response = session(edit)
        checked(response, 2)
        assert response["metrics"]["receivedSources"] == 1
        assert set(response["metrics"]["checkedModules"]) == {MAIN, "module0000.luau"}
        assert response["metrics"]["retainedModules"] == 1000

    with Session(args.library) as session:
        checked(session(initial), 1)
        forged_selection = delta(1, 1)
        forged_selection["queries"][0]["authoredAnnotationType"] = {
            "start": [2, 6], "end": [2, 11],
        }
        report["forgedProjectionSelection"] = session(forged_selection)
        rejected(report["forgedProjectionSelection"], "adapter-error", 1)

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("M2 native delta transactions passed")


if __name__ == "__main__":
    main()
