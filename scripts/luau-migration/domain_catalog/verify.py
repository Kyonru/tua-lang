#!/usr/bin/env python3
"""M1-EXT-06: source-backed catalog/LuaCATS/GLSL projection into pinned Luau."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = HERE / "fixtures"
sys.path.insert(0, str(HERE.parent / "analyzer"))
from verify import Native  # noqa: E402 - shared native contract harness

BASELINE = "5938117f43834a2d7b745471a11bf7281868ee33"
LUAU = "54a2ea00831df4c791e6cfc896a98da75d1ae126"
LSP = "cfa5c378c6370f0eca852910e6fbdf8e4d8921c6"
ENTRY = "scripts/luau-migration/domain_catalog/fixtures/main.tua"
LUA_RUNTIME = "examples/games/love-tua/lib/feel/init.lua"
LUA_DECLARATION = "examples/games/love-tua/lib/feel/types/feel.lua"
PROJECT = "examples/games/love-tua/tua.toml"
WAVE = "examples/features/src/assets/wave.glsl"
SCENE = "scripts/luau-migration/domain_catalog/fixtures/scene.glsl"
SHARED = "scripts/luau-migration/domain_catalog/fixtures/shared.glsl"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read_baseline(path):
    return subprocess.check_output(
        ["git", "show", f"{BASELINE}:{path}"], cwd=ROOT,
    ).decode()


def build(args):
    # The shader parser and generated catalog are reused directly, not copied
    # or hand-transcribed. Require their contents to match the M0 source.
    for relative in (
        "crates/tua-core/src/love_api_signatures.rs",
        "crates/tua-core/src/love_api_extra.rs",
        "crates/tua-core/src/asset/shader_uniforms.rs",
        "crates/tua-core/src/asset/shader_includes.rs",
    ):
        assert (ROOT / relative).read_text() == read_baseline(relative), relative

    artifact_record = json.loads(args.toolchain.read_text())
    assert artifact_record["baseline"] == BASELINE
    artifacts = artifact_record["artifacts"]
    for artifact in artifacts.values():
        assert digest(Path(artifact["file"])) == artifact["sha256"], artifact
    output = args.output
    catalog = output / "catalog"
    rust = [
        "rustc", "--edition=2021", "-O", "-D", "warnings",
        "-L", f"dependency={Path(artifacts['full_moon']['file']).parent}",
    ]
    for name, record in sorted(artifacts.items()):
        rust.extend(["--extern", f"{name}={record['file']}"])
    rust.extend([str(HERE / "catalog.rs"), "-o", str(catalog)])
    subprocess.run(rust, cwd=ROOT, check=True)

    sites = output / "sites"
    luau = args.deps / f"luau-{LUAU}"
    lsp = args.deps / f"luau-lsp-{LSP}"
    libs = args.deps / "build/luau"
    cpp = [
        "clang++", "-std=c++17", "-O2", "-Wall", "-Wextra", "-Werror",
        "-isystem", str(luau / "Ast/include"),
        "-isystem", str(luau / "Common/include"),
        "-isystem", str(lsp / "extern/json/include"),
        str(HERE / "sites.cpp"),
        str(libs / "libLuau.Ast.a"), str(libs / "libLuau.Common.a"),
        "-o", str(sites),
    ]
    subprocess.run(cpp, check=True)
    return catalog, sites, {"rust": rust, "cpp": cpp}


def execute(executable, value):
    return json.loads(subprocess.check_output([str(executable)], input=value.encode()))


def offset(source, position):
    assert source.isascii(), "spike source mapping uses ASCII byte positions"
    line, column = position
    return sum(len(row) for row in source.splitlines(keepends=True)[:line]) + column


def position(source, index):
    prefix = source[:index]
    return [prefix.count("\n"), len(prefix.rsplit("\n", 1)[-1])]


def text_at_one_based(source, span):
    start, end = span
    lines = source.splitlines(keepends=True)
    begin = sum(len(row) for row in lines[:start[0] - 1]) + start[1] - 1
    finish = sum(len(row) for row in lines[:end[0] - 1]) + end[1] - 1
    return source[begin:finish]


def sites_for(executable, source):
    return execute(executable, source)


def inputs(source, sites, lua_declaration=None, shared=None):
    inline = sites["inlineShaders"]
    assert len(inline) == 1
    literal = inline[0]
    start = offset(source, literal["literalSpan"]["start"])
    end = offset(source, literal["literalSpan"]["end"])
    raw = source[start:end]
    # Fixture uses an ordinary [[...]] long string. The upstream AST supplied
    # the exact token and decoded value. Preserve the authored body origin.
    assert raw.startswith("[[") and raw.endswith("]]")
    body_start = start + 2
    if source[body_start] == "\n":
        body_start += 1
    assert source[body_start:end - 2] == literal["value"]
    line, column = position(source, body_start)
    return {
        "luacats": {
            "declaration_path": LUA_DECLARATION,
            "declaration": lua_declaration or read_baseline(LUA_DECLARATION),
            "runtime_path": LUA_RUNTIME,
            "config": read_baseline(PROJECT),
        },
        "shaders": [
            {
                "class": "SpikeWaveShader",
                "entry": "assets/wave.glsl",
                "literal": "assets/wave.glsl",
                "native": False,
                "files": {"assets/wave.glsl": {"path": WAVE, "source": read_baseline(WAVE)}},
            },
            {
                "class": "SpikeSceneShader",
                "entry": "shaders/scene.glsl",
                "literal": "shaders/scene.glsl",
                "native": False,
                "files": {
                    "shaders/scene.glsl": {"path": SCENE, "source": (ROOT / SCENE).read_text()},
                    "shaders/shared.glsl": {
                        "path": SHARED,
                        "source": shared or (ROOT / SHARED).read_text(),
                    },
                },
            },
            {
                "class": "SpikeInlineShader",
                "entry": ENTRY,
                "literal": literal["value"],
                "native": True,
                "source": literal["value"],
                "inline_origin": {"path": ENTRY, "line": line + 1, "column": column + 1},
            },
        ],
    }


class Projection:
    """Exact source-backed insertion/reordering for one callback declaration."""

    def __init__(self, source, sites, callbacks):
        self.source = source
        edits = []
        self.generated = []
        for site in sites["callbacks"]:
            member = site["member"]
            if member not in callbacks:
                continue
            expected = callbacks[member]
            arguments = site["parameters"]
            assert len(arguments) <= len(expected) and not site["vararg"]
            if site["declaration"]:
                begin = offset(source, site["statementSpan"]["start"])
                start = offset(source, site["nameSpan"]["start"])
                end = offset(source, site["nameSpan"]["end"])
                assert source[begin:start] == "function ", "only canonical prefix qualified"
                assert source[start:end] == f"love.{member}"
                # The callback field remains truly optional. Re-express the
                # function-declaration sugar as an assignment only for analysis:
                # this checks explicit parameter-type mismatches in the solver.
                prefix = source[start:end] + " = " + source[begin:start - 1]
                mapping = list(range(start, end)) + [None] * 3 + list(range(begin, start - 1))
                edits.append((begin, end, prefix, mapping))
            for parameter, contract in zip(arguments, expected):
                if parameter["annotated"]:
                    continue
                end = offset(source, parameter["span"]["end"])
                ty = contract.split(": ", 1)[1]
                insertion = f": {ty}"
                edits.append((end, end, insertion, [None] * len(insertion)))
                self.generated.append({"at": parameter["span"]["end"], "text": insertion})
        text = source
        mapping = list(range(len(source)))
        last = len(source)
        for start, end, replacement, member_map in sorted(edits, reverse=True):
            assert end <= last and len(replacement) == len(member_map)
            last = start
            text = text[:start] + replacement + text[end:]
            mapping = mapping[:start] + member_map + mapping[end:]
        self.text = text
        self.mapping = mapping

    def query(self, identifier, needle, shift=0, complete=False):
        old = self.source.index(needle) + shift
        new = self.mapping.index(old)
        line, column = position(self.text, new)
        return {"id": identifier, "line": line, "column": column, "complete": complete}

    def original_span(self, span):
        start = offset(self.text, span["start"])
        end = offset(self.text, span["end"])
        authored = [value for value in self.mapping[start:end] if value is not None]
        if not authored:
            return None  # generated-only region, not an invented source location
        return {"start": position(self.source, min(authored)),
                "end": position(self.source, max(authored) + 1)}


def queries(projection):
    return [
        projection.query("image", "player:getDimensions", 1),
        projection.query("inherited", "player:getDimensions", len("player:g"), True),
        projection.query("width", "width, height, player", 1),
        projection.query("height", "width, height, player", len("width, h")),
        projection.query("fromData", "fromData, quad", 1),
        projection.query("quad", "quad, 0, 0", 1),
        projection.query("lua", "Feel.amount", len("Feel.a"), True),
        projection.query("ratio", "strength = ratio", len("strength = r")),
        projection.query("cue", 'Feel.define("empty", {})', len('Feel.define("empty", {'), True),
        projection.query("wave", 'wave:send("time"', 1),
        projection.query("waveUniform", '"time", ratio', 2, True),
        projection.query("scene", 'effects:send("gain"', 1),
        projection.query("inline", 'tintShader:sendColor', 1),
        projection.query("dt", "dt + 1", 1),
        projection.query("shadowLove", "text:upper", 1),
        projection.query("shadowShader", "shadow:upper", 1),
        projection.query("optional", "love.update\n", len("love.u")),
    ]


def request(projection, catalog, revision, entry=ENTRY, with_queries=True):
    module = catalog["luacats"]
    assert module["runtime_key"] == "lib.feel" and module["identity"] == LUA_RUNTIME
    return {
        "version": 1,
        "revision": revision,
        "entry": entry,
        "definitions": catalog["definitions"],
        "sources": {entry: projection.text, module["identity"]: module["source"]},
        "edges": [{"from": entry, "literal": module["runtime_key"], "to": module["identity"]}],
        "queries": queries(projection) if with_queries else [],
    }


def validate_origins(catalog, source, declaration, shared):
    authored = {
        ENTRY: source, LUA_DECLARATION: declaration, WAVE: read_baseline(WAVE),
        SHARED: shared, SCENE: (ROOT / SCENE).read_text(),
    }
    counts = {}
    for shader in catalog["shaders"]:
        for uniform in shader["uniforms"]:
            for origin in uniform["origins"]:
                assert text_at_one_based(authored[origin["path"]], origin["span"]) == uniform["name"], origin
        counts[shader["class"]] = len(shader["uniforms"])
    assert counts == {"SpikeWaveShader": 1, "SpikeSceneShader": 5, "SpikeInlineShader": 1}
    for origin in catalog["luacats"]["origins"]:
        assert text_at_one_based(
            declaration, origin["span"],
        ) == origin.get("field", origin.get("member")), origin
    for origin in catalog["catalog_origins"]:
        if "label" in origin:
            assert text_at_one_based((ROOT / origin["source"]).read_text(), origin["span"]) == origin["label"]


def assert_type(items, identifier, ty):
    assert items[identifier]["type"] == ty, (identifier, items[identifier])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--toolchain", required=True, type=Path, help="M0 inventory probe-toolchain.json")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--luajit", type=Path, help="Optional stock LuaJIT runner for the unchanged Feel runtime")
    args = parser.parse_args()
    for name in ("deps", "library", "toolchain", "output"):
        setattr(args, name, getattr(args, name).resolve())
    args.output.mkdir(parents=True, exist_ok=True)
    catalog_executable, sites_executable, commands = build(args)
    native = Native(args.library)
    source = (ROOT / ENTRY).read_text()
    runtime = None
    if args.luajit:
        executable = args.luajit.resolve()
        actual = ROOT / LUA_RUNTIME
        assert actual.read_text() == read_baseline(LUA_RUNTIME)
        result = subprocess.run(
            [str(executable), str(FIXTURES / "runtime.lua")],
            cwd=ROOT / "examples/games/love-tua", capture_output=True, text=True, check=True,
        )
        assert result.stdout.strip() == "unchanged LuaCATS-backed runtime passed"
        runtime = {
            "runner": str(executable), "runner_sha256": digest(executable),
            "module_sha256": digest(actual), "stdout": result.stdout, "stderr": result.stderr,
        }

    def generate(source, declaration=None, shader=None):
        sites = sites_for(sites_executable, source)
        assert len(sites["callbacks"]) == 1, sites  # local love is shadowed
        assert sites["callbacks"][0]["member"] == "update"
        data = inputs(source, sites, declaration, shader)
        result = execute(catalog_executable, json.dumps(data))
        projection = Projection(source, sites, result["callbacks"])
        validate_origins(result, source, data["luacats"]["declaration"],
                         data["shaders"][1]["files"]["shaders/shared.glsl"]["source"])
        return result, projection

    catalog, projection = generate(source)
    args.output.joinpath("host.d.luau").write_text(catalog["definitions"])
    args.output.joinpath("feel-interface.luau").write_text(catalog["luacats"]["source"])
    args.output.joinpath("projected-main.luau").write_text(projection.text)
    base = request(projection, catalog, 1)
    response = native(base)
    args.output.joinpath("first-response.json").write_text(json.dumps(response, indent=2) + "\n")
    assert response["status"] == "checked" and not response["diagnostics"], response
    facts = {item["id"]: item for item in response["queries"]}
    for identifier, ty in (
        ("image", "Image"), ("width", "number"), ("height", "number"),
        ("fromData", "Image"), ("quad", "Quad"), ("ratio", "number"),
        ("wave", "SpikeWaveShader"), ("scene", "SpikeSceneShader"),
        ("inline", "SpikeInlineShader"), ("dt", "number"),
        ("shadowLove", "string"), ("shadowShader", "string"),
    ):
        assert_type(facts, identifier, ty)
    assert "getDimensions" in facts["inherited"]["completions"], facts
    assert "amount" in facts["lua"]["completions"], facts
    assert "number" in facts["lua"]["completions"]["amount"], facts
    assert "duration" in facts["cue"]["completions"], facts
    assert "strength" in facts["cue"]["completions"], facts
    assert "time" in facts["waveUniform"]["completions"], facts
    assert response["imports"] == {"Feel": LUA_RUNTIME}, response
    assert "?" in facts["optional"]["type"], facts["optional"]
    dt = facts["dt"]["binding"]
    assert dt and dt["type"] == "number"
    original_dt = projection.original_span(dt["span"])
    dt_start = source.index("dt)", source.index("function love.update("))
    assert original_dt == {"start": position(source, dt_start),
                           "end": position(source, dt_start + 2)}, original_dt
    assert projection.generated[0]["text"] == ": number"

    # Domain name completion from actual analyzer receiver type (display ID in
    # this spike only; production needs opaque native declaration identity).
    scene = next(item for item in catalog["shaders"] if item["class"] == facts["scene"]["type"])
    assert {item["name"] for item in scene["uniforms"]} == {"gain", "active", "lights", "basis", "tint"}
    assert next(u for u in scene["uniforms"] if u["name"] == "lights")["array_len"] == 2
    assert {o["path"] for u in scene["uniforms"] for o in u["origins"]} == {SHARED}

    negative_edits = {
        "luacats_wrong_value": ('duration = 0.2', 'duration = "slow"'),
        "luacats_wrong_member": ('Feel.amount("pulse")', 'Feel.unknown("pulse")'),
        "love_wrong_enum": ('player:setFilter("nearest")', 'player:setFilter("bad")'),
        "love_wrong_receiver": ('love.graphics.draw(player, 10, 20)', 'love.graphics.draw(123, 10, 20)'),
        "love_wrong_overload": ('16, 16, 64, 64)', '16, 16, true, 64)'),
        "callback_wrong_body": ('local elapsed = dt + 1', 'local elapsed = dt.upper'),
        "callback_wrong_explicit": ('function love.update(dt)', 'function love.update(dt: string)'),
        "shader_wrong_type": ('wave:send("time", ratio)', 'wave:send("time", {})'),
        "shader_wrong_name": ('wave:send("time", ratio)', 'wave:send("absent", ratio)'),
        "shader_include_type": ('effects:send("gain", 1)', 'effects:send("gain", true)'),
        "shader_send_color": ('effects:sendColor("tint",', 'effects:sendColor("gain",'),
        "shader_inline_type": ('tintShader:sendColor("tint", { 1, 1, 1, 1 })', 'tintShader:sendColor("tint", true)'),
    }
    negatives = {}
    for name, (old, new) in negative_edits.items():
        assert source.count(old) == 1, name
        changed = source.replace(old, new)
        specialized, projected = generate(changed)
        result = native(request(projected, specialized, 2, with_queries=False))
        assert result["status"] == "checked" and result["diagnostics"], (name, result)
        originals = [
            projected.original_span(item["span"]) for item in result["diagnostics"]
            if item["module"] == ENTRY and item["origin"] == "type"
        ]
        assert originals and any(span is not None for span in originals), (name, result)
        negatives[name] = {"diagnostics": result["diagnostics"], "originalSpans": originals}
    callback_diagnostic = negatives["callback_wrong_body"]["originalSpans"][0]
    assert callback_diagnostic["start"][0] == source[:source.index("dt + 1")].count("\n")

    # Same authored source, changed shader include or LuaCATS interface.
    edited = read_baseline(LUA_DECLARATION).replace(
        "---@return number\nfunction feel.amount",
        "---@return boolean\nfunction feel.amount",
    )
    updated_catalog, updated_projection = generate(source, declaration=edited)
    lua_overlay = native(request(updated_projection, updated_catalog, 3))
    assert lua_overlay["revision"] == 3 and lua_overlay["diagnostics"], lua_overlay
    edited_include = (ROOT / SHARED).read_text().replace("float gain", "bool gain")
    updated_catalog, updated_projection = generate(source, shader=edited_include)
    shader_overlay = native(request(updated_projection, updated_catalog, 4))
    assert shader_overlay["revision"] == 4 and shader_overlay["diagnostics"], shader_overlay
    assert native(base) == response
    assert native(request(projection, catalog, 1, entry=ENTRY.removesuffix(".tua") + ".luau")) == response

    # Explicitly record limitations rather than greenwashing dynamic names or
    # dimension validation. A catch-all signature would mask literal errors.
    dynamic = source.replace('wave:send("time", ratio)', 'local function dynamic(name: string)\n  wave:send(name, ratio)\nend')
    dynamic_catalog, dynamic_projection = generate(dynamic)
    dynamic_result = native(request(dynamic_projection, dynamic_catalog, 5, with_queries=False))
    assert dynamic_result["diagnostics"], "revisit dynamic specialization boundary"
    bad_dimension = source.replace('effects:send("lights", { 1, 2, 3 }, { 4, 5, 6 })',
                                   'effects:send("lights", { 1 }, { 2 })')
    dimension_catalog, dimension_projection = generate(bad_dimension)
    dimension_result = native(request(dimension_projection, dimension_catalog, 6, with_queries=False))
    assert not dimension_result["diagnostics"], "revisit numeric dimension check"
    assert native(base, cancelled=True)["status"] == "cancelled"

    # Tiny fixture timing only, no claim against the M0 project/UI budgets.
    timings = []
    for _ in range(20):
        start = time.perf_counter()
        assert native(base) == response
        timings.append((time.perf_counter() - start) * 1000)
    report = {
        "baseline": BASELINE, "luau": LUAU, "luau_lsp": LSP,
        "artifact_digests": {
            "native": digest(args.library), "catalog": digest(catalog_executable),
            "sites": digest(sites_executable),
        },
        "commands": commands,
        "catalog": catalog, "response": response, "mapped_dt": original_dt,
        "negative_cases": negatives,
        "lua_overlay": lua_overlay, "shader_overlay": shader_overlay,
        "dynamic_limit": dynamic_result["diagnostics"],
        "dimension_limit": dimension_result["diagnostics"],
        "timings_ms": timings,
        "unchanged_plain_lua_runtime": runtime,
    }
    args.output.joinpath("report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"EXT-06 static slice passed ({len(negative_edits)} negative controls); dynamic/dimension caveats retained")


if __name__ == "__main__":
    main()
