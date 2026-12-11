#!/usr/bin/env python3
"""M2 integrated native controls; no project code execution."""

import argparse
import copy
import ctypes
import json
from pathlib import Path
import re
import sys

from verify import Native, query
from verify_delta import Session

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "contextual_hook"))
from check import fixture, check_positive, check_negative  # noqa: E402


def definitions():
    # Exact host declaration ABI exercised by production selection, together
    # with ordinary catalog-like declarations. The actual generated catalog
    # has its own M2 verification; don't duplicate the generator here.
    pieces = []
    for name in ("ecs_magic.hpp", "store_magic.hpp"):
        text = (HERE / name).read_text()
        pieces.append(re.search(r'definitions = R"\((.*?)\)"', text, re.S)[1])
    text = (HERE / "fixtures/host.d.luau").read_text()
    text = re.sub(r"export type Store<T> = \{.*?declare function store<T>\(initial: T\): Store<T>\n", "", text, flags=re.S)
    return text + "".join(pieces)


def initial(base, revision=1):
    return {
        "version": 2, "revision": revision, "baseRevision": None, "entry": base["entry"],
        "sourceChanges": {module: {"version": 1, "text": text} for module, text in base["sources"].items()},
        "removedSources": [], "edgeChanges": base["edges"], "queries": base["queries"],
        "definitions": base["definitions"], "strictness": "strict", "moduleStrictness": {},
        "nativeDomains": base.get("nativeDomains", []),
        "domainProjection": base.get("domainProjection", ""),
    }


def read_owned(lib, name, text):
    fun = getattr(lib, name)
    fun.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    fun.restype = ctypes.c_void_p
    raw = text.encode()
    result = fun(raw, len(raw))
    assert result
    try:
        return json.loads(ctypes.string_at(result))
    finally:
        lib.tua_luau_spike_free(result)


def check_scanners(native):
    source = '''--!strict
local Types = require("@Types/actor")
type Actor = Types.Actor
local Data = require("./data")
local Text = 'require("not-real")'
local function shadow()
  local require = function(name: string) return name end
  return require("not-external")
end
local dynamic = "later"
require(dynamic)
type T = typeof(require("nested"))
return Data
'''
    scan = read_owned(native.lib, "tua_luau_scan_requires", source)
    assert scan["status"] == "checked", scan
    assert [entry["literal"] for entry in scan["requires"]] == ["@Types/actor", "./data", "nested"], scan
    assert [entry.get("typeOnly", False) for entry in scan["requires"]] == [False, False, True], scan
    for entry in scan["requires"]:
        start, end = entry["span"]["start"], entry["span"]["end"]
        assert start[0] == end[0]
        assert json.loads(source.splitlines()[start[0]][start[1]:end[1]]) == entry["literal"]
    invalid = read_owned(native.lib, "tua_luau_scan_requires", 'local x = require("./data")\nlocal =')
    assert invalid["status"] == "syntax-rejected" and not invalid["requires"], invalid
    assert invalid["diagnostics"], invalid
    invalid_path = read_owned(native.lib, "tua_luau_scan_requires", r'local data = require("\255")')
    assert invalid_path["status"] == "checked" and not invalid_path["requires"], invalid_path
    assert invalid_path["diagnostics"][0]["origin"] == "target", invalid_path

    config = read_owned(native.lib, "tua_luau_parse_config",
                        '{"languageMode":"strict","aliases":{"Types":"./types"}}')
    assert config["status"] == "checked" and config["mode"] == "strict", config
    assert config["aliases"] == {"types": "./types"} and config["aliasOriginalCase"] == {"types": "Types"}, config
    alias_only = read_owned(native.lib, "tua_luau_parse_config", '{"aliases":{"Assets":"./assets"}}')
    assert alias_only["status"] == "checked" and alias_only["mode"] is None, alias_only
    invalid = read_owned(native.lib, "tua_luau_parse_config", '{"languageMode":"wrong"}')
    assert invalid["status"] == "config-rejected" and invalid["errors"], invalid
    unsupported = read_owned(native.lib, "tua_luau_parse_config", '{"typeErrors":false}')
    assert unsupported["status"] == "checked" and unsupported["policy"]["typeErrors"] is False, unsupported
    return {"requires": scan, "config": config, "aliasOnly": alias_only, "unsupported": unsupported}


def check_v2(native_library, base):
    request = initial(base)
    with Session(native_library) as session:
        result = session(request)
        assert result["acceptedRevision"] == 1, result
        check_positive(result)
        assert not result["metrics"]["projectionRecomputed"], result["metrics"]
        assert "ECS" in [use["name"] for use in result["globalUses"]]
        assert "store" not in [use["name"] for use in result["globalUses"]], result["globalUses"]
        changed = {
            "version": 2, "revision": 2, "baseRevision": 1, "entry": base["entry"],
            "sourceChanges": {"state.luau": {"version": 2, "text": base["sources"]["state.luau"].replace('score = 0', 'score = "zero"')}},
            "removedSources": [], "edgeChanges": [], "queries": base["queries"],
        }
        edit = session(changed)
        assert edit["status"] == "checked" and edit["diagnostics"], edit
        assert {q["id"]: q["type"] for q in edit["queries"]}["storePrevious"] == "string"
        metrics = edit["metrics"]
        assert not metrics["projectionRecomputed"] and not metrics["frontendRebuilt"], metrics
        assert set(metrics["checkedModules"]) == {"state.luau", "facade.tua", "main.tua"}, metrics
        assert metrics["receivedSources"] == 1
        return {"valid": result, "edited": edit}


def check_imports_and_strictness(native_library):
    source = '''local Types = require("@types/actor")
type Actor = Types.Actor
type Module = typeof(Types)
local data = require("./data")
local function localRequire()
  local require = function(path: string) return path end
  return require("local")
end
local name: number = "wrong"
return data
'''
    base = {
        "entry": "main.tua", "definitions": "", "nativeDomains": [], "domainProjection": "",
        "sources": {"main.tua": source, "actor.lua": "export type Actor = { name: string }\nreturn {}\n",
                    "data.luau": "return { score = 7 }\n"},
        "edges": [{"from": "main.tua", "literal": "@types/actor", "to": "actor.lua"},
                  {"from": "main.tua", "literal": "./data", "to": "data.luau"}],
        "queries": [query(source, "localRequire", 'require("local")', len("req"))],
    }
    with Session(native_library) as session:
        request = initial(base)
        strict = session(request)
        assert strict["status"] == "checked" and strict["diagnostics"], strict
        imports = {entry["name"]: entry for entry in strict["importBindings"]}
        assert set(imports) == {"Types", "data"}, imports
        assert imports["Types"]["target"] == "actor.lua", imports
        uses = [use for use in strict["typeUses"] if use["namespace"] == "Types"]
        assert len(uses) == 1 and uses[0].get("binding") == imports["Types"]["binding"], uses
        typed_uses = [use for use in strict["valueUses"] if use["binding"] == imports["Types"]["binding"]]
        assert typed_uses and all(use.get("typeOnly") for use in typed_uses), typed_uses
        assert sum(use["name"] == "require" for use in strict["globalUses"]) == 2, strict["globalUses"]
        mode_edit = {
            "version": 2, "baseRevision": 1, "revision": 2, "entry": "main.tua",
            "sourceChanges": {}, "removedSources": [], "edgeChanges": [], "queries": [],
            "moduleStrictness": {"main.tua": "nocheck"},
        }
        nocheck = session(mode_edit)
        assert nocheck["status"] == "checked" and not nocheck["diagnostics"], nocheck
        assert nocheck["metrics"]["frontendRebuilt"], nocheck["metrics"]
        return {"strict": strict, "nocheck": nocheck}


def check_ecs_add(native, library):
    source = '''--!strict
local Position = ecs.component("Position", { x = "number", label = "string" })
local world = ecs.world()
local player = world:create()
local added = world:add(player, Position, { x = 1, label = "ready" })
return added.x
'''
    request = {
        "version": 1, "revision": 1, "entry": "main.tua", "definitions": definitions(),
        "sources": {"main.tua": source}, "edges": [], "nativeDomains": ["ecs"],
        "queries": [query(source, "returnPayload", "added.x", len("added."), True)],
    }
    result = native(request)
    assert result["status"] == "checked" and not result["diagnostics"], result
    assert result["queries"][0]["type"] == "number", result
    assert result["queries"][0]["completions"] == {"x": "number", "label": "string"}, result

    partial = copy.deepcopy(request)
    partial_source = source.replace('{ x = 1, label = "ready" }', '{ x = 1, }')
    partial["sources"]["main.tua"] = partial_source
    partial["queries"] = [query(partial_source, "expectedFields", "{ x = 1, }", len("{ x = 1, "), True)]
    missing = native(partial)
    assert missing["status"] == "checked" and missing["diagnostics"], missing
    assert any("label" in error["message"] for error in missing["diagnostics"]), missing
    assert missing["queries"][0]["completions"].get("label") == "string", missing
    assert "x" not in missing["queries"][0]["completions"], missing
    with Session(library) as session:
        first = session(initial(partial))
        # V2 additionally owns exact upstream completion metadata. Preserve
        # every historical V1 query field, then compare the complete V2
        # payload across the warm request below.
        assert [{key: query[key] for key in ("id", "type", "binding", "completions")}
                for query in first["queries"]] == missing["queries"], first
        assert first["metrics"]["restoredNativeExpectations"] == {"main.tua": 1}, first["metrics"]
        warm = session({
            "version": 2, "revision": 1, "baseRevision": 1, "entry": "main.tua",
            "sourceChanges": {}, "removedSources": [], "edgeChanges": [], "queries": partial["queries"],
        })
        assert warm["queries"] == first["queries"], warm
        assert warm["metrics"]["restoredNativeExpectations"] == {}, warm["metrics"]

    disabled = copy.deepcopy(request)
    disabled["definitions"] = ""
    disabled["nativeDomains"] = []
    disabled["queries"] = []
    rejected = native(disabled)
    assert rejected["status"] == "checked" and rejected["diagnostics"], rejected
    assert any("ecs" in error["message"] for error in rejected["diagnostics"]), rejected
    return {"valid": result, "partial": missing, "retained": first, "warm": warm, "disabled": rejected}



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    native = Native(args.library)
    base = fixture()
    fixture_result = native(base)
    check_positive(fixture_result)
    explicit = copy.deepcopy(base)
    explicit["definitions"] = definitions()
    explicit["nativeDomains"] = ["ecs", "store"]
    explicit["domainProjection"] = ""
    check_positive(native(explicit))
    # No duplicate host declarations even with compatibility fixture mode.
    compatibility = copy.deepcopy(explicit)
    compatibility.pop("nativeDomains")
    compatibility["domainProjection"] = "native-context"
    check_positive(native(compatibility))
    invalid = check_negative(native, explicit)
    report = {
        "fixture": fixture_result, "explicit": native(explicit),
        "compatibility": native(compatibility), "negative": invalid,
        "delta": check_v2(args.library, explicit),
        "importsAndMode": check_imports_and_strictness(args.library),
        "scanners": check_scanners(native), "ecsAdd": check_ecs_add(native, args.library),
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print("M2 integrated native context, explicit host definitions, v2 settings/scanners/bindings, and retained overlay passed")


if __name__ == "__main__":
    main()
