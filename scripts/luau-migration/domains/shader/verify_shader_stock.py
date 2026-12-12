#!/usr/bin/env python3
"""Run the real stock LÖVE graphics host on bounded inert shader cases."""
import argparse
import hashlib
from pathlib import Path
import subprocess

CONF = """function love.conf(t)
    t.window.width = 64
    t.window.height = 64
    t.modules.audio = false
    t.console = true
end
"""

MAIN = """function love.load()
    local pixel = [[
        extern vec3 rgb;
        extern vec4 tint;
        vec4 effect(vec4 c, Image tex, vec2 uv, vec2 screen) {
            return c * tint * vec4(rgb, 1.0);
        }
    ]]
    local vertex = [[
        vec4 position(mat4 transform, vec4 vertex_position) {
            return transform * vertex_position;
        }
    ]]
    local function check(name, expected, run)
        local ok, result = pcall(run)
        print(name, tostring(ok))
        assert(ok == expected, tostring(result))
        if ok and type(result) == "userdata" then
            result:release()
        end
    end
    check("one", true, function()
        return love.graphics.newShader(pixel)
    end)
    check("nil-second", true, function()
        return love.graphics.newShader(pixel, nil)
    end)
    check("two", true, function()
        return love.graphics.newShader(pixel, vertex)
    end)
    local shader = love.graphics.newShader(pixel)
    check("vec3-three", true, function()
        shader:sendColor("rgb", { 1, 2, 3 })
    end)
    check("vec4-four", true, function()
        shader:sendColor("tint", { 1, 2, 3, 4 })
    end)
    check("vec4-three", false, function()
        shader:sendColor("tint", { 1, 2, 3 })
    end)
    shader:release()
    love.event.quit(0)
end

function love.errorhandler(message)
    print("shader-runtime-error", message)
    return function()
        return 1
    end
end
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--love", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    fixture = args.out / "project"
    fixture.mkdir()
    (fixture / "conf.lua").write_text(CONF)
    (fixture / "main.lua").write_text(MAIN)
    result = subprocess.run([args.love.resolve(), fixture.resolve()], capture_output=True, text=True, timeout=30)
    log = args.out / "runtime.log"
    log.write_text(result.stdout + result.stderr)
    assert result.returncode == 0, result
    observed = dict(line.split("\t") for line in result.stdout.splitlines() if "\t" in line)
    assert observed == {"one": "true", "nil-second": "true", "two": "true",
        "vec3-three": "true", "vec4-four": "true", "vec4-three": "false"}, observed
    print(result.stdout, end="")
    print("PASS stock graphics shader runtime", hashlib.sha256(log.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
