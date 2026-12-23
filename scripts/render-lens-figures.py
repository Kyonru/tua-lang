#!/usr/bin/env python3
"""Render the Scene3D lens figures in docs/assets/experimental-3d/lens.

The figures come from the island example in examples/3d/scene3d-island. The
replay runner records its tests/figures.lua timeline frame by frame; this
script keeps four stills and turns the focus pull into a GIF with ffmpeg.
"""
import argparse
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / "examples/3d/scene3d-island"
OUTPUT = ROOT / "docs/assets/experimental-3d/lens"
MAC_LOVE = Path("/Applications/love.app/Contents/MacOS/love")
FRAMES = 286

# Frame numbers come from tests/figures.lua. Pixel-view frames scale with
# nearest sampling: a 180-line scene becomes 3x3 blocks at 960 pixels wide
# and 2x2 blocks at 640.
STILLS = {
    "lens-tilt-shift.png": (82, "neighbor"),
    "lens-pixel-view.png": (85, "neighbor"),
    "lens-full-resolution.png": (92, "lanczos"),
    "lens-depth-of-field.png": (96, "lanczos"),
}
GIFS = {
    # Focus pulls from the dock to the peak and then to the cabin.
    "lens-focus-pull.gif": range(100, 285, 3),
}
GIF_FPS = 20
GIF_WIDTH = 640
STILL_WIDTH = 960


def find(name, fallback=None):
    found = shutil.which(name)
    if found:
        return found
    if fallback and fallback.exists():
        return str(fallback)
    sys.exit(f"{name} was not found")


def still(ffmpeg, source, target, flags):
    subprocess.run(
        [ffmpeg, "-loglevel", "error", "-y", "-i", str(source),
         "-vf", f"scale={STILL_WIDTH}:-1:flags={flags}", str(target)],
        check=True,
    )


def gif(ffmpeg, frames, numbers, target, work):
    sequence = work / target.stem
    sequence.mkdir()
    for index, number in enumerate(numbers, start=1):
        shutil.copy(frames / f"{number:06d}.png", sequence / f"{index:04d}.png")
    palette = "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none"
    subprocess.run(
        [ffmpeg, "-loglevel", "error", "-y", "-framerate", str(GIF_FPS), "-i", str(sequence / "%04d.png"),
         "-vf", f"scale={GIF_WIDTH}:-1:flags=neighbor," + palette, "-loop", "0", str(target)],
        check=True,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", default=str(ROOT / "target/debug/tua"))
    parser.add_argument("--love", default="love")
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    love = find(args.love, MAC_LOVE if args.love == "love" else None)
    ffmpeg = find("ffmpeg")
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tua-lens-figures-") as directory:
        work = Path(directory)
        replay = work / "replay"
        subprocess.run(
            [sys.executable, str(ROOT / "scripts/love_replay.py"), "--project", str(PROJECT),
             "--tua", args.tua, "--love", love, "--scenario", str(PROJECT / "tests/figures.lua"),
             "--frames", str(FRAMES), "--fps", "60", "--capture", "--output", str(replay)],
            check=True,
        )
        frames = replay / "frames"
        for name, (number, flags) in STILLS.items():
            still(ffmpeg, frames / f"{number:06d}.png", args.output / name, flags)
            print(f"FIGURE\t{name}")
        for name, numbers in GIFS.items():
            gif(ffmpeg, frames, numbers, args.output / name, work)
            print(f"FIGURE\t{name}")


if __name__ == "__main__":
    main()
