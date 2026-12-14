#!/usr/bin/env python3
"""Exercise adopted watch and actual stock LÖVE reload, without source fallback."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\nmain = "main.tua"\n'
STATE = '''type CounterData = { count: number }
local function advance(self: CounterData)
  self.count += 1
  return self.count
end
local function version()
  return "v1"
end
return { count = 0, advance = advance, version = version }
'''
MAIN = '''local counter = require("./counter")
function love.update(dt)
  local count = counter:advance()
  if count == 3 then
    print("READY", count)
    io.stdout:flush()
  end
  if counter.version() == "v2" then
    assert(count > 3, "state reset across reload")
    print("RELOADED", count)
    io.stdout:flush()
    love.event.quit()
  end
end
function love.draw()
  love.graphics.print("native reload", 4, 4)
end
'''
INVALID = 'local counter = { count = "broken" }\nreturn counter\n'


def wait_until(predicate, process, label, logfile, seconds=15):
    expires = time.monotonic() + seconds
    while time.monotonic() < expires:
        result = predicate()
        if result:
            return result
        if process.poll() is not None:
            raise AssertionError(f"{label}: process exited {process.returncode}\n{logfile.read_text()}")
        time.sleep(0.04)
    raise AssertionError(f"timed out: {label}\n{logfile.read_text()}")


def launch(tua, root, command, log):
    env = dict(os.environ, TUA_INTERNAL_WATCH_POLL_MS="40",
               TUA_INTERNAL_WATCH_DEBOUNCE_MS="80", TUA_INTERNAL_WATCH_RECONCILE_MS="240")
    with log.open("wb") as output:
        return subprocess.Popen([str(tua), *command], cwd=root, env=env, stdout=output,
                                stderr=subprocess.STDOUT, start_new_session=True)


def stop(process):
    if process.poll() is None:
        # The process group is created solely for this local fixture.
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
    (root / "tua.toml").write_text(CONFIG + 'target = "love11-luajit"\n')
    (src / "main.tua").write_text(MAIN)
    (src / "counter.luau").write_text(STATE)
    (src / "conf.tua").write_text('function love.conf(t)\n  t.window.width = 160\n  t.window.height = 120\n  t.modules.audio = false\nend\n')
    return src / "counter.luau"


def watch(tua, root):
    source = fixture(root)
    log = root / "watch.log"
    process = launch(tua, root, ["watch"], log)
    try:
        output = root / "build/counter.lua"
        wait_until(output.is_file, process, "initial output", log)
        wait_until(lambda: "initial build:" in log.read_text(), process, "initial watch snapshot", log)
        original = output.read_bytes()
        source.write_text(INVALID)
        wait_until(lambda: "TL1100" in log.read_text(), process, "native invalid edit", log)
        assert output.read_bytes() == original, "failed build replaced last good output"
        source.write_text(STATE.replace('"v1"', '"v2"'))
        wait_until(lambda: '"v2"' in output.read_text(), process, "repaired output", log)
        final = output.read_bytes()
        return {"priorSha256": hashlib.sha256(original).hexdigest(),
                "repairedSha256": hashlib.sha256(final).hexdigest(),
                "invalidPreservedLastGood": True}
    finally:
        stop(process)


def dev(tua, love, root):
    source = fixture(root)
    log = root / "dev.log"
    process = launch(tua, root, ["dev", "--love", str(love)], log)
    try:
        wait_until(lambda: "READY\t3" in log.read_text(), process, "actual game load", log, 30)
        signal = root / "build/.tuahotreload"
        output = root / "build/counter.lua"
        first = signal.read_text()
        original = output.read_bytes()
        source.write_text(INVALID)
        wait_until(lambda: "keeping the running game on its last good build" in log.read_text(),
                   process, "invalid native edit", log)
        assert signal.read_text() == first
        assert output.read_bytes() == original
        source.write_text(STATE.replace('"v1"', '"v2"'))
        # The game exits itself only after observing the changed module and
        # confirming its existing mutable state was preserved.
        process.wait(timeout=30)
        text = log.read_text()
        match = re.search(r"RELOADED\s+(\d+)", text)
        assert process.returncode == 0 and match and int(match[1]) > 3, text
        assert signal.read_text() != first
        return {"initialSignal": first, "finalSignal": signal.read_text(),
                "preservedCounter": int(match[1]), "invalidPreservedLastGood": True}
    finally:
        stop(process)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--love", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    result = {"watch": watch(args.tua.resolve(), root / "watch")}
    if args.love:
        result["dev"] = dev(args.tua.resolve(), args.love.resolve(), root / "dev")
    (root / "report.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
