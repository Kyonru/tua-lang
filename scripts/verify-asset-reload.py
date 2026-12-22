#!/usr/bin/env python3
"""Check `tua dev` hot reload of a typed resource in stock LÖVE.

An invalid edit to a loaded image must be reported while the game keeps drawing
the working image. The next valid edit must replace it and advance the
manager's revision, so code that re-reads the member gets the new image.
"""
import argparse
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import time
import zlib

CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n'
CONF = '''function love.conf(t)
  t.window.width = 160
  t.window.height = 120
  t.modules.audio = false
end
'''
# The game reads the member every frame, so it draws whatever the manager holds.
MAIN = '''io.stdout:setvbuf("no")
local assets = Assets.new("assets")
local seen = -1
local frames = 0

function love.update(_dt: number)
  frames += 1
  local revision = assets:revision()
  local width = assets.sprites.player:getWidth()
  if revision ~= seen then
    seen = revision
    print("ASSET", revision, width)
  end
  if frames == 3 then
    print("READY")
  end
  if frames % 10 == 0 then
    print("ALIVE", frames, width)
  end
  if revision >= 1 then
    love.event.quit()
  end
end

function love.draw()
  love.graphics.draw(assets.sprites.player, 0, 0)
end
'''


def png(width, height):
    """A solid white RGBA image, so the check needs no binary fixtures."""
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))
    rows = b"".join(b"\0" + b"\xff" * (4 * width) for _ in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows))
            + chunk(b"IEND", b""))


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


def run(tua, love, root):
    src = root / "src"
    image = src / "assets" / "sprites" / "player.png"
    image.parent.mkdir(parents=True)
    (root / "tua.toml").write_text(CONFIG)
    (src / "conf.lua").write_text(CONF)
    (src / "main.tua").write_text(MAIN)
    image.write_bytes(png(4, 4))
    log = root / "dev.log"
    env = dict(os.environ, TUA_INTERNAL_WATCH_POLL_MS="40",
               TUA_INTERNAL_WATCH_DEBOUNCE_MS="80", TUA_INTERNAL_WATCH_RECONCILE_MS="240")
    with log.open("wb") as output:
        process = subprocess.Popen([str(tua), "dev", "--love", str(love)], cwd=root, env=env,
                                   stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        wait_until(lambda: "READY" in log.read_text(), process, "game start", log)
        image.write_bytes(b"not an image")
        wait_until(lambda: "asset reload:" in log.read_text(), process, "invalid edit report", log)
        reported = len(log.read_text())
        # The game must keep drawing the working image after the failed edit.
        alive = wait_until(
            lambda: re.search(r"ALIVE\s+(\d+)\s+(\d+)", log.read_text()[reported:]),
            process, "drawing after the invalid edit", log)
        assert int(alive[2]) == 4, f"the failed edit changed the image: {alive[0]}"

        image.write_bytes(png(8, 8))
        # The game quits itself once the manager reports the replacement.
        process.wait(timeout=30)
        text = log.read_text()
        assert process.returncode == 0, text
        revisions = re.findall(r"ASSET\s+(\d+)\s+(\d+)", text)
        assert revisions == [("0", "4"), ("1", "8")], f"unexpected revisions {revisions}\n{text}"
        return {"invalidEditReported": True, "keptDrawingAfterInvalidEdit": True,
                "revisions": [[int(revision), int(width)] for revision, width in revisions]}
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
    print("ASSET_RELOAD_OK " + json.dumps(result))


if __name__ == "__main__":
    main()
