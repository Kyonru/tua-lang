#!/usr/bin/env python3
"""Check `tua dev` hot reload of a running screen and a pending timer in stock LÖVE.

Editing a screen module must change the hooks of its open visit without running
`enter` again. Editing a module that a pending timer calls must change what the
timer runs, without adding or dropping the timer. Module tables keep their data.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import time

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n'
CONF = '''function love.conf(t)
  t.window.width = 160
  t.window.height = 120
  t.modules.audio = false
end
'''
MAIN = '''local scene = require("scene")
local stack = Screens.new()

function love.load()
  stack:switch(scene)
end

function love.update(dt: number)
  stack:update(dt)
end

function love.draw()
  love.graphics.print("framework reload", 4, 4)
end
'''
# The timer group lives in a module table, so a reload keeps it.
CLOCK = '''return {
  gameplay = Timer.new(),
}
'''
ACTIONS = '''local actions = {
  ticks = 0,
}

function actions.tick(): string
  actions.ticks += 1
  return "v1"
end

return actions
'''
SCENE = '''local actions = require("actions")
local clock = require("clock")

local scene = {
  entered = 0,
  frames = 0,
  reported = false,
}

function scene.version(): string
  return "v1"
end

function scene.enter(visit: ScreenVisit)
  scene.entered += 1
  local ticker = clock.gameplay:every(0.05, function()
    if actions.tick() == "v2" then
      print("TIMER_RELOADED", actions.ticks, clock.gameplay:count())
      io.stdout:flush()
      love.event.quit()
    end
  end)
  visit:defer(function()
    ticker:cancel()
  end)
end

function scene.update(dt: number)
  scene.frames += 1
  clock.gameplay:update(dt)
  if scene.frames == 3 then
    print("READY")
    io.stdout:flush()
  end
  if scene.version() == "v2" and not scene.reported then
    scene.reported = true
    print("SCREEN_RELOADED", scene.entered, scene.frames)
    io.stdout:flush()
  end
end

return scene
'''


def wait_until(predicate, process, label, log, seconds=30):
    expires = time.monotonic() + seconds
    while time.monotonic() < expires:
        result = predicate()
        if result:
            return result
        if process.poll() is not None:
            raise AssertionError(f"{label}: process exited {process.returncode}\n{log.read_text()}")
        time.sleep(0.04)
    raise AssertionError(f"timed out: {label}\n{log.read_text()}")


def stop(process):
    if process.poll() is None:
        # The process group is created solely for this fixture.
        if os.name != "nt":
            os.killpg(process.pid, 15)
        else:
            process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)


def fixture(root):
    src = root / "src"
    src.mkdir(parents=True)
    (root / "tua.toml").write_text(CONFIG)
    (src / "conf.tua").write_text(CONF)
    (src / "main.tua").write_text(MAIN)
    (src / "clock.tua").write_text(CLOCK)
    (src / "actions.tua").write_text(ACTIONS)
    (src / "scene.tua").write_text(SCENE)
    return src


def run(tua, love, root):
    src = fixture(root)
    log = root / "dev.log"
    env = dict(os.environ, TUA_INTERNAL_WATCH_POLL_MS="40",
               TUA_INTERNAL_WATCH_DEBOUNCE_MS="80", TUA_INTERNAL_WATCH_RECONCILE_MS="240")
    with log.open("wb") as output:
        process = subprocess.Popen([str(tua), "dev", "--love", str(love)], cwd=root, env=env,
                                   stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        wait_until(lambda: "READY" in log.read_text(), process, "game start", log)
        (src / "scene.tua").write_text(SCENE.replace('return "v1"', 'return "v2"'))
        screen = wait_until(lambda: re.search(r"SCREEN_RELOADED\s+(\d+)\s+(\d+)", log.read_text()),
                            process, "screen reload", log)
        entered, frames = int(screen[1]), int(screen[2])
        assert entered == 1, f"the reload entered the screen again: {entered}"
        assert frames > 3, f"the screen's frame count was reset: {frames}"

        (src / "actions.tua").write_text(ACTIONS.replace('return "v1"', 'return "v2"'))
        # The game quits itself once the pending timer runs the edited function.
        process.wait(timeout=30)
        text = log.read_text()
        timer = re.search(r"TIMER_RELOADED\s+(\d+)\s+(\d+)", text)
        assert process.returncode == 0 and timer, text
        ticks, scheduled = int(timer[1]), int(timer[2])
        assert ticks > 1, f"the module's tick count was reset: {ticks}"
        assert scheduled == 1, f"the reload changed the number of timers: {scheduled}"
        assert text.count("SCREEN_RELOADED") == 1, text
        return {"enteredOnce": True, "framesBeforeAndAfterReload": frames,
                "timerTicks": ticks, "scheduledTimers": scheduled}
    finally:
        stop(process)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--love", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    result = run(args.tua.resolve(), args.love.resolve(), root)
    (root / "report.json").write_text(json.dumps(result, indent=2) + "\n")
    print("FRAMEWORK_RELOAD_OK " + json.dumps(result))


if __name__ == "__main__":
    main()
