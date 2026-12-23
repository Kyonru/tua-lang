#!/usr/bin/env python3
"""Configured explicit CLI generation versus read-only adopted LSP/API analysis."""
import argparse
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import wave

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from verify_core import Client  # noqa: E402
sys.path.insert(0, str(HERE.parent / "api"))
from verify_adopted import Session, position  # noqa: E402


def command(binary, cwd, *args, success=True):
    proc = subprocess.run([str(binary), *args], cwd=cwd, capture_output=True, text=True, timeout=90)
    assert (proc.returncode == 0) == success, (args, proc.stdout, proc.stderr)
    return {"status": proc.returncode, "stdout": proc.stdout, "stderr": proc.stderr}


def nonexecuting_queries(binary, project, evidence, source):
    api = Session(binary, project, "api", evidence)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        result = api.result("tua.api/hover", {"path": "src/main.tua", "position": position(source, "value", 2, last=True)})
        assert result["type"] == "number", result
        diagnostics = api.result("tua.api/diagnostics", {})
        assert diagnostics["coverage"] == "upstream-typed" and not diagnostics["diagnostics"], diagnostics
        api.close()
    except BaseException:
        api.abort()
        raise
    client = Client(binary, project, os.environ.copy())
    try:
        client.request("initialize", {"processId": os.getpid(), "rootUri": project.as_uri(),
            "workspaceFolders": [{"uri": project.as_uri(), "name": "pipeline-read-only"}], "capabilities": {}})
        client.notify("initialized", {})
        main = project / "src/main.tua"
        client.notify("textDocument/didOpen", {"textDocument": {
            "uri": main.as_uri(), "languageId": "tua", "version": 1, "text": source}})
        hover = client.request("textDocument/hover", {"textDocument": {"uri": main.as_uri()},
                               "position": position(source, "value", 2, last=True)})
        assert "number" in hover["contents"]["value"], hover
        (evidence / "lsp.json").write_text(json.dumps(hover, indent=2) + "\n")
    finally:
        client.close()


def lifecycle(binary, project, evidence):
    (project / "src").mkdir(parents=True)
    evidence.mkdir(parents=True)
    source = "local value = 7\nreturn value\n"
    (project / "src/main.tua").write_text(source)
    (project / "input.txt").write_text("1\n")
    (project / "tua.toml").write_text('''language = "luau"
source = "src"
out = "build"
target = "luajit"

[[asset_pipelines]]
name = "inert"
command = ["python3", "import.py"]
inputs = ["input.txt", "import.py"]
output = "src/generated"
version = "1"
''')
    (project / "import.py").write_text('''import json
import os
from pathlib import Path

root = Path(os.environ["TUA_ASSET_PIPELINE_PROJECT_ROOT"])
output = Path(os.environ["TUA_ASSET_PIPELINE_OUTPUT_DIR"])
manifest = Path(os.environ["TUA_ASSET_PIPELINE_MANIFEST"])
runs = root / "runs.txt"
runs.write_text((runs.read_text() if runs.exists() else "") + "run\\n")
value = int((root / "input.txt").read_text())
(output / "value.tua").write_text(f"return {{ value = {value} }}\\n")
manifest.write_text(json.dumps({"version": 1, "outputs": ["value.tua"]}))
''')
    report = {}
    nonexecuting_queries(binary, project, evidence, source)
    assert not (project / "runs.txt").exists() and not (project / "src/generated").exists()
    report["lint"] = command(binary, project, "lint")
    assert not (project / "runs.txt").exists()
    main = project / "src/main.tua"
    main.write_text('local generated = require("generated.value")\nlocal value: number = generated.value\nreturn value\n')
    report["check"] = command(binary, project, "check")
    assert (project / "runs.txt").read_text() == "run\n"
    assert (project / "src/generated/value.tua").read_text() == "return { value = 1 }\n"
    report["cached_check"] = command(binary, project, "check")
    assert (project / "runs.txt").read_text() == "run\n"
    (project / "input.txt").write_text("2\n")
    no_run = evidence / "after-input-edit"
    no_run.mkdir()
    nonexecuting_queries(binary, project, no_run, main.read_text())
    assert (project / "runs.txt").read_text() == "run\n"
    assert (project / "src/generated/value.tua").read_text() == "return { value = 1 }\n"
    report["recomputed_check"] = command(binary, project, "check")
    assert (project / "runs.txt").read_text() == "run\nrun\n"
    assert (project / "src/generated/value.tua").read_text() == "return { value = 2 }\n"
    return report


def audio_cache(binary, project, evidence, puc51, luajit):
    (project / "game/src").mkdir(parents=True)
    (project / "assets").mkdir()
    evidence.mkdir(parents=True)
    audio = project / "assets/tone.wav"
    with wave.open(str(audio), "wb") as output:
        output.setnchannels(1)
        output.setsampwidth(2)
        output.setframerate(8000)
        output.writeframes(b"".join(struct.pack("<h", int(4000 * math.sin(2 * math.pi * 220 * i / 8000)))
                                    for i in range(8000)))
    config = '''source = "game/src"
out = "build"
target = "love11-luajit"

[[asset_pipelines]]
name = "audio"
builtin = "audio-analysis"
inputs = ["assets/tone.wav"]
output = "game/src/generated/audio"
version = "1"
'''
    # Legacy's old first-component module naming was only qualified for
    # single-component source roots; test the cache switch on a normal root,
    # then test adopted relative requires on the nested source root.
    (project / "src").mkdir()
    normal_config = config.replace("game/src", "src")
    config_path = project / "tua.toml"
    config_path.write_text(normal_config)
    main = project / "src/main.tua"
    main.write_text('local catalog = require("generated.audio.catalog")\nreturn catalog\n')
    report = {"legacy": command(binary, project, "check")}
    generated = project / "src/generated/audio"
    legacy_facade = (generated / "catalog.tua").read_text()
    legacy_data = (generated / "catalog_data.lua").read_text()
    assert "AudioTempoCandidate[]" in legacy_facade and "number[]" in legacy_facade
    assert legacy_data.startswith("--!tua generated\nreturn {")
    cache = project / ".tua/cache/asset-pipelines/audio"
    entries = lambda: {path.name for path in cache.iterdir() if path.is_dir() and not path.name.startswith(".")}
    legacy_entries = entries()

    adopted_source = '''local catalog = require("generated.audio.catalog")
local path: string = "assets/tone.wav"
local entry = catalog[path]
if entry then
  local count: number = entry.channels
  print(count)
end
return catalog
'''
    main.write_text(adopted_source)
    config_path.write_text('language = "luau"\n' + normal_config)
    report["adopted"] = command(binary, project, "check")
    assert len(entries() - legacy_entries) == 1
    facade = (generated / "catalog.tua").read_text()
    data = (generated / "catalog_data.lua").read_text()
    assert "AudioTempoCandidate[]" not in facade and "{ AudioTempoCandidate }" in facade
    assert "{ [string]: AudioAnalysis? }" in facade and 'require("./catalog_data")' in facade
    assert "---@type table<string, TuaGeneratedAudioAnalysis | nil>" in data
    assert data[data.index("return {"):] == legacy_data[legacy_data.index("return {"):]
    report["fmt"] = command(binary, project, "fmt", "--check")
    first_adopted_entries = entries()
    config_path.write_text('language = "luau"\n' + normal_config + '\n[format]\nindent_width = 4\nquote_style = "single"\n')
    report["new_format"] = command(binary, project, "check")
    assert len(entries() - first_adopted_entries) == 1
    formatted = (generated / "catalog.tua").read_text()
    assert formatted != facade and "    bpm: number" in formatted and "require('./catalog_data')" in formatted
    command(binary, project, "fmt")
    assert (generated / "catalog.tua").read_text() == formatted
    command(binary, project, "fmt", "--check")
    report["build"] = command(binary, project, "build")
    assert (generated / "catalog.tua").read_text() == formatted
    assert not (project / "build/generated/audio/audio-index.json").exists()
    if puc51:
        script = "local catalog = require('generated.audio.catalog'); assert(catalog['assets/tone.wav'].channels == 1 and catalog.missing == nil)"
        result = subprocess.run([str(puc51), "-e", script], cwd=project / "build", capture_output=True, text=True, timeout=30)
        assert result.returncode == 0, result
    if luajit:
        runner = project / "build/proof.lua"
        runner.write_text("local catalog = require('generated.audio.catalog')\nassert(catalog['assets/tone.wav'].channels == 1 and catalog.missing == nil)\n")
        result = subprocess.run([str(luajit), str(runner)], cwd=project / "build", capture_output=True, text=True, timeout=30)
        assert result.returncode == 0, result
    # A fresh checkout with exact generated sources but no ownership/cache
    # record must be accepted without weakening overwrite protection.
    fresh = evidence / "fresh"
    shutil.copytree(project / "assets", fresh / "assets")
    shutil.copytree(project / "src", fresh / "src")
    shutil.copy2(config_path, fresh / "tua.toml")
    report["fresh"] = command(binary, fresh, "check")
    # Nested source roots use the same source-relative facade contract.
    nested = evidence / "nested"
    shutil.copytree(project / "assets", nested / "assets")
    (nested / "game/src").mkdir(parents=True)
    (nested / "game/src/main.tua").write_text(adopted_source)
    (nested / "tua.toml").write_text('language = "luau"\n' + config)
    report["nested"] = command(binary, nested, "check")
    assert 'require("./catalog_data")' in (nested / "game/src/generated/audio/catalog.tua").read_text()
    return report


def level_cache(binary, project, puc51, luajit):
    # The runnable authored level exercises PNG palette and cover paint,
    # PGM elevation, LDtk points/headings/path samples and loader geometry.
    example = HERE.parent.parent.parent / "examples/love/authored-level"
    project.mkdir(parents=True)
    shutil.copytree(example / "maps", project / "maps")
    (project / "src").mkdir()
    shutil.copy2(example / "src/main.tua", project / "src/main.tua")
    config = (example / "tua.toml").read_text()
    if 'language = "luau"' not in config:
        config = 'language = "luau"\n' + config
    (project / "tua.toml").write_text(config)
    results = {"check": command(binary, project, "check")}
    generated = project / "src/generated/harbor"
    first = {path.name: path.read_bytes() for path in generated.iterdir() if path.is_file()}
    assert b"Placement[]" not in first["level.tua"] and b"{ Placement }" in first["level.tua"]
    results["format"] = command(binary, project, "fmt")
    results["format_check"] = command(binary, project, "fmt", "--check")
    results["build"] = command(binary, project, "build")
    results["cached_check"] = command(binary, project, "check")
    results["cached_build"] = command(binary, project, "build")
    results["cached_format_check"] = command(binary, project, "fmt", "--check")
    second = {path.name: path.read_bytes() for path in generated.iterdir() if path.is_file()}
    assert first == second, "formatter/cache publication changed generated level bytes"
    for name, runtime in [("puc51", puc51), ("luajit", luajit)]:
        if runtime:
            proc = subprocess.run([str(runtime), str(project / "build/main.lua")],
                                  cwd=project / "build", capture_output=True, text=True, timeout=30)
            assert proc.returncode == 0 and "Harbor level checks passed" in proc.stdout, proc
            results[name] = {"stdout": proc.stdout, "stderr": proc.stderr}
    return results


def shader_cache(binary, project, love):
    src = project / "src"
    src.mkdir(parents=True)
    main = src / "main.luau"
    main.write_text('''local fx = shader("generated/effect/wave.glsl")

function love.load()
  fx:send("strength", 1)
  print("GENERATED_SHADER_PASS")
  love.event.quit()
end
''')
    (src / "conf.lua").write_text('''function love.conf(t)
  t.window.width = 64
  t.window.height = 64
  t.modules.audio = false
end
''')
    (project / "tua.toml").write_text('''language = "luau"
source = "src"
out = "build"
main = "main.luau"
target = "love11-luajit"

[shaders]
validate = "off"

[[asset_pipelines]]
name = "effect"
command = ["python3", "import.py"]
inputs = ["effect.glsl", "import.py"]
output = "src/generated/effect"
''')
    (project / "import.py").write_text('''import json
import os
from pathlib import Path

root = Path(os.environ["TUA_ASSET_PIPELINE_PROJECT_ROOT"])
output = Path(os.environ["TUA_ASSET_PIPELINE_OUTPUT_DIR"])
manifest = Path(os.environ["TUA_ASSET_PIPELINE_MANIFEST"])
(output / "wave.glsl").write_bytes((root / "effect.glsl").read_bytes())
manifest.write_text(json.dumps({"version": 1, "outputs": ["wave.glsl"]}))
''')
    effect = project / "effect.glsl"
    number_shader = '''extern number strength;
vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen) {
    return Texel(texture, uv) * color * strength;
}
'''
    bool_shader = number_shader.replace("number strength", "bool strength").replace("* strength", "* (strength ? 1.0 : 0.0)")
    effect.write_text(number_shader)
    result = {"format": command(binary, project, "fmt"), "check": command(binary, project, "check")}
    result["format_check"] = command(binary, project, "fmt", "--check")
    result["build"] = command(binary, project, "build")
    output = src / "generated/effect/wave.glsl"
    assert (project / "build/generated/effect/wave.glsl").read_text() == output.read_text() == number_shader

    def query(kind, source, evidence):
        evidence.mkdir()
        api = Session(binary, project, "api", evidence)
        try:
            api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
            params = {"path": "src/main.luau", "position": position(source, '"strength"', 4)}
            hover = api.result("tua.api/hover", params)
            assert f"extern {kind} strength" in hover["documentation"], hover
            assert hover["definitions"][0]["path"].endswith("/generated/effect/wave.glsl"), hover
            api.close()
            return hover
        except BaseException:
            api.abort()
            raise

    effect.write_text(bool_shader)
    result["before_regeneration"] = query("number", main.read_text(), project / "before")
    assert output.read_text() == number_shader
    result["wrong_argument"] = command(binary, project, "check", success=False)
    assert "TL2015" in result["wrong_argument"]["stderr"] + result["wrong_argument"]["stdout"]
    assert output.read_text() == bool_shader
    source = main.read_text().replace('"strength", 1', '"strength", true')
    main.write_text(source)
    result["after_regeneration"] = query("bool", source, project / "after")
    result["corrected"] = command(binary, project, "check")
    result["formatted"] = command(binary, project, "fmt", "--check")
    if love:
        result["package"] = command(binary, project, "package", "--target", "love", "--name", "shader-pipeline")
        archive, = (project / "dist").glob("*.love")
        result["stock_love"] = command(love, project, str(archive))
        assert "GENERATED_SHADER_PASS" in result["stock_love"]["stdout"]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--puc51", type=Path)
    parser.add_argument("--luajit", type=Path)
    parser.add_argument("--love", type=Path)
    args = parser.parse_args()
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    binary = args.tua.resolve()
    report = {
        "lifecycle": lifecycle(binary, root / "lifecycle", root / "analysis-evidence"),
        "audio": audio_cache(binary, root / "audio", root / "audio-evidence",
                             args.puc51.resolve() if args.puc51 else None,
                             args.luajit.resolve() if args.luajit else None),
        "level": level_cache(binary, root / "level",
                             args.puc51.resolve() if args.puc51 else None,
                             args.luajit.resolve() if args.luajit else None),
        "shader": shader_cache(binary, root / "shader", args.love.resolve() if args.love else None),
    }
    (root / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Adopted explicit CLI pipeline, read-only transports, generated audio, level and shader parity PASS")


if __name__ == "__main__":
    main()
