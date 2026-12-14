#!/usr/bin/env python3
"""Qualify the stock Lua protected-call failure pack without weakening results."""
import argparse
import json
from pathlib import Path
import subprocess

from verify_delta import Session
from verify_editor_intelligence import initial, query

POSITIVE = """local function render() end
local ok, problem = pcall(render)
if not ok then error(problem) end
local function value(): number return 3 end
local good, score = pcall(value)
local n: number = score
local bad, badProblem = pcall(function() error("broken") end)
local copy = pcall
local aliasOk, aliasProblem = copy(render)
return ok, problem, n, bad, badProblem, aliasOk, aliasProblem
"""
NEGATIVE = """local function render() end
local ok, problem = pcall(render)
local number: number = problem
local function nested()
  local pcall = function(_: () -> ()): boolean return true end
  local wrong, absent = pcall(render)
end
"""
RUNTIME = """local token = {}
local function render() end
local ok, problem = pcall(render)
assert(ok and problem == nil)
local function reject()
  error(token)
end
ok, problem = pcall(reject)
assert(not ok and problem == token)
local function value()
  return 3, "ok"
end
local success, score, text = pcall(value)
assert(success and score == 3 and text == "ok")
print("protected call stock packs passed")
"""


def request(source, queries=()):
    result = initial({"main.luau": source}, "main.luau", list(queries))
    result["hostEnvironment"] = {
        "globals": ["pcall", "error", "print", "tostring", "type", "assert", "require"],
        "unavailableGlobals": [],
        "members": {},
        "augmentations": {},
        "freshTableAlias": None,
        "testEnvironment": None,
    }
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("library", "puc51", "luajit", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    with Session(args.library.resolve()) as session:
        positive = session(request(POSITIVE, [
            query(POSITIVE, "problem", "return ok, problem", 11),
            query(POSITIVE, "score", "local n: number = score", 19),
        ]))
    assert positive["status"] == "checked" and not positive["diagnostics"], positive
    types = {result["id"]: result["type"] for result in positive["queries"]}
    assert types == {"problem": "unknown", "score": "number"}, positive
    with Session(args.library.resolve()) as session:
        negative = session(request(NEGATIVE))
    errors = [item["message"] for item in negative["diagnostics"]]
    assert len(errors) == 2 and any("unknown" in error for error in errors)
    assert any("Function only returns 1 value" in error for error in errors)
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    runtime = out / "runtime.lua"
    runtime.write_text(RUNTIME)
    results = []
    for executable in (args.puc51, args.luajit):
        process = subprocess.run([str(executable.resolve()), str(runtime)], capture_output=True, text=True, check=True)
        assert process.stdout == "protected call stock packs passed\n", process
        results.append(process.stdout)
    (out / "report.json").write_text(json.dumps({"positive": positive, "negative": negative, "runtime": results}, indent=2) + "\n")
    print("PASS exact protected-call empty failure pack, ordinary typed results and shadow controls")


if __name__ == "__main__":
    main()
