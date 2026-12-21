"""Run the saved wave shader in stock LÖVE, then exercise watch and ShaderScan."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import zipfile
from contextlib import contextmanager

TUA = Path(sys.argv[1]).resolve()
LOVE = os.environ.get("TUA_LOVE_BIN", "love")
WAVE = Path(sys.argv[2] if len(sys.argv) > 2 else "examples/features/src/assets/wave.glsl").read_bytes()
GAME = """local scanner = ShaderScan.new()
local probe = require("probe")
local compiled = 0

scanner.on_compiled = function(name: string, path: string, shader: Shader, previous: Shader | nil)
  compiled += 1
  if shader:hasUniform("time") then
    shader:send("time", 1.0)
  end
end

function love.load()
  scanner:load_shader("wave", "assets/wave.glsl")
end

function love.update(dt: number)
  scanner:update(dt)
end

function love.draw()
  probe(assert(scanner.s.wave), compiled)
end
"""

# Keep the graphics readback and test process handshake in a plain Lua asset.
PROBE = """io.stdout:setvbuf("no")
local live = os.getenv("TUA_TEST_LIVE_SCAN") == "1"
local last = 0
local first = {0, 0, 0, 0}
-- The saved source edit scales red by 0.25 and keeps the other channels.
return function(shader, count)
  if count == last then return end
  assert(count == last + 1)
  local g = love.graphics
  local target = g.newCanvas(8, 8)
  g.setCanvas(target)
  g.setShader(shader)
  g.rectangle("fill", 0, 0, 8, 8)
  g.setShader()
  g.setCanvas()
  local pixel = {target:newImageData():getPixel(4, 4)}
  if count == 1 then
    first = pixel
    assert(pixel[1] > 0.05, "expected a visible red channel")
  else
    assert(math.abs(pixel[1] - first[1] * 0.25) < 0.01, "expected red scaled by 0.25")
    for c = 2, 4 do
      assert(math.abs(pixel[c] - first[c]) < 0.01, "expected unchanged channel " .. c)
    end
  end
  print("WAVE_FRAME_" .. tostring(count))
  last = last + 1
  if not live or count == 2 then love.event.quit(0) end
end
"""


def run(root, *args):
    result = subprocess.run(args, cwd=root, capture_output=True, text=True, timeout=45)
    assert result.returncode == 0, (args, result.stdout, result.stderr)
    return result.stdout


@contextmanager
def process(root, log, args, **options):
    with log.open("w") as output:
        child = subprocess.Popen(args, cwd=root, stdout=output, stderr=subprocess.STDOUT,
                                 env=dict(os.environ, **options))
        try:
            yield child
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


def wait_for(child, log, text):
    deadline = time.monotonic() + 30
    while text not in log.read_text():
        assert child.poll() is None and time.monotonic() < deadline, log.read_text()
        time.sleep(0.05)


def verify(directory, source_root):
    root = directory / "game"
    src = root / source_root
    source = src / "assets/wave.glsl"
    built = root / "build/assets/wave.glsl"
    package = root / "dist/Wave.love"
    layout = root / "shader-graphs/assets/wave.glsl.tuashader"
    source.parent.mkdir(parents=True)
    source.write_bytes(WAVE)
    (src / "main.luau").write_text(GAME)
    (src / "probe.lua").write_text(PROBE)
    (root / "tua.toml").write_text(
        f'language = "luau"\nsource = "{source_root}"\nout = "build"\nmain = "main.luau"\n'
        '[shaders]\nvalidate = "love"\ntargets = ["desktop", "gles"]\n'
    )
    run(root, TUA, "fmt")
    run(root, TUA, "fmt", "--check")
    run(root, TUA, "check")
    run(root, TUA, "build")

    def archive():
        run(root, TUA, "package", "--name", "Wave")
        assert source.read_bytes() == built.read_bytes() == WAVE
        with zipfile.ZipFile(package) as game:
            assert game.read("assets/wave.glsl") == WAVE
            assert "tuashaderscan.lua" in game.namelist()
            assert not any(p.startswith("shader-graphs/") or p.endswith(".tuashader") for p in game.namelist())
        return package.read_bytes()

    original = archive()
    assert "WAVE_FRAME_1" in run(root, LOVE, package)
    watch_log = directory / "watch.log"
    game_log = directory / "game.log"
    with process(root, watch_log, [TUA, "watch"], TUA_INTERNAL_WATCH_FORCE_POLL="1",
                 TUA_INTERNAL_WATCH_POLL_MS="70", TUA_INTERNAL_WATCH_DEBOUNCE_MS="50",
                 TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS="1") as watcher:
        wait_for(watcher, watch_log, "initial build:")
        with process(root, game_log, [LOVE, "build"], TUA_TEST_LIVE_SCAN="1") as game:
            wait_for(game, game_log, "WAVE_FRAME_1")
            layout.parent.mkdir(parents=True)
            positions = (
                json.dumps({"version": 1, "positions": {"a" * 64: {"x": x, "y": 5}}, "collapsed": []})
                for x in (20, 80)
            )
            a, b = "a" * 64, "b" * 64
            organized = json.dumps({
                "version": 1,
                "positions": {a: {"x": 20, "y": -40}},
                "collapsed": [],
                "frames": [{"label": "Waves", "members": [a, b], "extraX": 50, "extraY": 20}],
                "routes": {f"{a}:{b}:{a}:x": {"bend": {"x": -20, "y": 50}, "label": "Phase"}},
            })
            # Visible previews and test sets are layout-only: a test value for
            # `time` must never reach the package or the running game.
            previewed = json.dumps({
                "version": 1,
                "positions": {},
                "collapsed": [],
                "previews": {a: True, b: False},
                "testSets": {"active": "Warm", "sets": [{"name": "Warm", "values": {"time": 42.5}}]},
            })
            for contents in (*positions, organized, previewed, "{invalid", None):
                if contents is None:
                    layout.unlink()
                else:
                    layout.write_text(contents)
                assert archive() == original
                time.sleep(0.6)
                assert watcher.poll() is None and "rebuild" not in watch_log.read_text(), watch_log.read_text()
                assert game.poll() is None and "WAVE_FRAME_2" not in game_log.read_text(), game_log.read_text()
            changed = WAVE.replace(b"* color;", b"* color * vec4(0.25, 1.0, 1.0, 1.0);")
            assert changed != WAVE, "expected the shader's final color multiplication"
            source.write_bytes(changed)
            assert watcher.wait(timeout=30) == 0, watch_log.read_text()
            assert built.read_bytes() == changed
            wait_for(game, game_log, "WAVE_FRAME_2")
            assert game.wait(timeout=10) == 0, game_log.read_text()
    print("SHADER_PACKAGE", source_root, "GLSL", hashlib.sha256(WAVE).hexdigest(),
          "package", hashlib.sha256(original).hexdigest(), "one reload, red scaled by 0.25")


for folder in ("src", "."):
    with tempfile.TemporaryDirectory(prefix="tua-wave-") as temp:
        verify(Path(temp), folder)
