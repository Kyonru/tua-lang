#!/usr/bin/env python3
"""Check, emit and run all ten implicit asset helpers on stock LÖVE."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[4]
SOURCE = """function love.errorhandler(message)
  print("asset fixture error", message)
  return function()
    return 1
  end
end

function love.load()
  local player = image "assets/player.png"
  local jump = sound "assets/jump.wav"
  local theme = music "assets/theme.ogg"
  local ui = font("assets/ui.ttf", 18)
  local wave = shader "assets/wave.glsl"
  local data = imageData "assets/player.png"
  local target = canvas(320, 180)
  local frame = quad(0, 0, 16, 16, 64, 64)
  local batch = spriteBatch(player, 128)
  local emitter = particles(player, 64)

  player:setFilter("nearest")
  wave:send("time", 0)
  local w, h = player:getDimensions()
  local tw, th = target:getDimensions()
  assert(w > 0 and h > 0)
  assert(data:getWidth() == w)
  assert(ui:getHeight() > 0)
  assert(tw == 320 and th == 180)
  assert(jump:getType() == "static")
  assert(theme:getType() == "stream")
  assert(frame:typeOf("Quad"))
  assert(batch:typeOf("SpriteBatch"))
  assert(emitter:typeOf("ParticleSystem"))
  print("asset-helpers", w, h, tw, th, jump:getType(), theme:getType())
  love.event.quit(0)
end
"""
# Some Features asset paths are deliberate metadata placeholders; use the
# repository's actual audio/font samples for the graphical runtime test.
ASSETS = {
    "player.png": "examples/features/src/assets/player.png",
    "wave.glsl": "examples/features/src/assets/wave.glsl",
    "jump.wav": "examples/love/audio-system/src/sample.wav",
    "theme.ogg": "examples/love/love-full/game/assets/sounds/sfx_bump.ogg",
    "ui.ttf": "examples/dialogue/showcase/src/assets/fonts/manrope.ttf",
}
HELPERS = ("image", "sound", "music", "font", "shader", "imageData",
           "canvas", "quad", "spriteBatch", "particles")


def run(command, cwd):
    result = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=40)
    assert result.returncode == 0, result
    return {"args": [str(arg) for arg in command], "stdout": result.stdout, "stderr": result.stderr}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("tua", "love", "luajit", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    tua, love, luajit, out = (getattr(args, name).resolve() for name in ("tua", "love", "luajit", "out"))
    (out / "src/assets").mkdir(parents=True, exist_ok=False)
    assets = {}
    for name, relative in ASSETS.items():
        source = ROOT / relative
        shutil.copyfile(source, out / "src/assets" / name)
        assets[name] = {"source": relative, "sha256": sha(source)}
    (out / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n[shaders]\nvalidate = "off"\n')
    (out / "src/main.tua").write_text(SOURCE)
    # Local and authored global values replace the host helper without
    # receiving an injected wrapper.
    (out / "src/shadow.tua").write_text("""local function image(path: string): string
  return path .. "!"
end
assert(image("a") == "a!")
return image
""")
    commands = [run([tua, *command], out)
                for command in (["fmt"], ["fmt", "--check"], ["check"], ["build"])]
    output = out / "build"
    emitted = (output / "main.lua").read_text()
    for helper in HELPERS:
        assert emitted.count("local function " + helper + "(") == 1, helper
    assert not any(path.name.startswith("tua") for path in output.glob("*.lua"))
    shadow = (output / "shadow.lua").read_text()
    assert "love.graphics.newImage" not in shadow and shadow.count("local function image(") == 1
    commands.append(run([luajit, output / "shadow.lua"], output))
    for name, item in assets.items():
        assert sha(output / "assets" / name) == item["sha256"]
    runtime = run([love, output], out)
    commands.append(runtime)
    assert "asset-helpers" in runtime["stdout"] and "\t320\t180\tstatic\tstream" in runtime["stdout"], runtime
    report = {"commands": commands, "inputs": assets, "tua": sha(tua), "love": sha(love),
              "emitted": sha(output / "main.lua")}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS ten implicit host constructors with stock LOVE and exact runtime asset identity")


if __name__ == "__main__":
    main()
