#!/usr/bin/env python3
"""Render the hex and square grid figures in docs/assets/features/grids.

The figures are drawn by scripts/grid-figures with the shipped runtimes in
vendor/runtime, so they show what the code does. Animations become GIFs with
ffmpeg. With --example, the hex scout replay is recorded as a GIF too.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "docs/assets/features/grids"
MAC_LOVE = Path("/Applications/love.app/Contents/MacOS/love")

# The replay frames that become the hex scout GIF: the intro wave, a planned
# route and the walk that uncovers cells around the landing cell.
EXAMPLE_FRAMES = range(1, 300, 2)
EXAMPLE_WIDTH = 480


def find_love(name):
    found = shutil.which(name)
    if found:
        return found
    if name == "love" and MAC_LOVE.exists():
        return str(MAC_LOVE)
    sys.exit(f"LÖVE was not found: {name}")


def make_gif(frames, pattern, fps, target, width=None, start=1):
    scale = f"scale={width}:-1:flags=lanczos," if width else ""
    palette = "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none"
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(fps), "-start_number", str(start),
         "-i", str(frames / pattern), "-vf", scale + palette, "-loop", "0", str(target)],
        check=True,
    )


def render_figures(love, output, figure, work):
    command = [love, str(ROOT / "scripts/grid-figures"), str(work), str(ROOT / "vendor/runtime")]
    if figure:
        command.append(figure)
    if sys.platform == "darwin":
        command += ["-ApplePersistenceIgnoreState", "YES"]
    result = subprocess.run(command, capture_output=True, text=True, timeout=300)
    names = [line.split("\t")[1] for line in result.stdout.splitlines() if line.startswith("FIGURE\t")]
    if result.returncode != 0 or not names:
        sys.exit(f"Figure rendering failed:\n{result.stdout}\n{result.stderr}")
    for line in result.stdout.splitlines():
        if line.startswith("FRAMES\t"):
            _, name, _, fps = line.split("\t")
            make_gif(work / name, "%04d.png", int(fps), work / f"{name}.gif")
    for name in names:
        for suffix in (".png", ".gif"):
            source = work / f"{name}{suffix}"
            if source.exists():
                shutil.copyfile(source, output / source.name)
                print(f"{source.name}: {source.stat().st_size // 1024} KiB")


def record_example(love, tua, output, work):
    replay = work / "replay"
    subprocess.run(
        [sys.executable, str(ROOT / "scripts/love_replay.py"), "--project", str(ROOT / "examples/games/hex-scout"),
         "--tua", tua, "--love", love, "--scenario", str(ROOT / "examples/games/hex-scout/tests/replay.lua"),
         "--frames", "350", "--fps", "60", "--capture", "--output", str(replay)],
        check=True, timeout=600,
    )
    picked = work / "example"
    picked.mkdir()
    for index, frame in enumerate(EXAMPLE_FRAMES, 1):
        shutil.copyfile(replay / f"frames/{frame:06d}.png", picked / f"{index:04d}.png")
    target = output / "hex-scout.gif"
    make_gif(picked, "%04d.png", 30, target, EXAMPLE_WIDTH)
    print(f"{target.name}: {target.stat().st_size // 1024} KiB")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--love", default=os.environ.get("TUA_LOVE_BIN", "love"))
    parser.add_argument("--tua", default=str(ROOT / "target/debug/tua"))
    parser.add_argument("--figure", help="render one figure, by name")
    parser.add_argument("--example", action="store_true", help="also record the hex scout GIF")
    args = parser.parse_args()
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg is needed to make GIFs")
    love = find_love(args.love)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tua-grid-figures-") as temporary:
        work = Path(temporary)
        render_figures(love, OUTPUT, args.figure, work)
        if args.example:
            record_example(love, str(Path(args.tua).resolve()), OUTPUT, work)


if __name__ == "__main__":
    main()
