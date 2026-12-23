#!/usr/bin/env python3
"""Render the Scene3D island figures in docs/assets/experimental-3d.

The figures come from the island example in examples/3d/scene3d-island. The
replay runner records each timeline in its tests folder frame by frame. This
script keeps the lens stills, turns the focus pull into a GIF, records one
shore wash as a cropped GIF, and records the README tour, all with ffmpeg.
Pass --only with a timeline file name to render just that timeline.
"""
import argparse
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / "examples/3d/scene3d-island"
OUTPUT = ROOT / "docs/assets/experimental-3d"
MAC_LOVE = Path("/Applications/love.app/Contents/MacOS/love")
STILL_WIDTH = 960
# The focus pull keeps the pixel view's square blocks; the shore figure is
# smaller and uses fewer colors to keep the file small.
PIXEL_GIF = {"fps": 15, "width": 640, "colors": 128, "crop": None}
SHORE_GIF = {"fps": 15, "width": 480, "colors": 48, "crop": "crop=900:420:0:200"}
# The README tour pans across the whole island, so nearly every pixel changes
# each frame. It is recorded at 50 fps and keeps every second frame: GIF
# delays count hundredths of a second, so 25 fps plays at the recorded pace.
# A small width and fewer colors keep it near 3 MB, and area scaling keeps
# the full-resolution foam from shimmering.
TOUR_GIF = {"fps": 25, "width": 320, "colors": 64, "crop": None, "flags": "area"}

# Frame numbers come from each timeline. Pixel-view frames scale with
# nearest sampling: a 180-line scene becomes 3x3 blocks at 960 pixels wide
# and 2x2 blocks at 640.
TIMELINES = {
    "figures.lua": {
        "frames": 286,
        "folder": "lens",
        "stills": {
            "lens-tilt-shift.png": (82, "neighbor"),
            "lens-pixel-view.png": (85, "neighbor"),
            "lens-full-resolution.png": (92, "lanczos"),
            "lens-depth-of-field.png": (96, "lanczos"),
        },
        "gifs": {
            # Focus pulls from the dock to the peak and then to the cabin.
            "lens-focus-pull.gif": (range(102, 285, 4), PIXEL_GIF),
        },
    },
    "shore-figure.lua": {
        "frames": 600,
        "folder": "water",
        "stills": {},
        "gifs": {
            # Five seconds of swells reaching the beach by the dock, cropped
            # from the 1280 x 720 window.
            "water-shore.gif": (range(300, 600, 4), SHORE_GIF),
        },
    },
    "tour-figure.lua": {
        "frames": 450,
        "fps": 50,
        "folder": "island",
        "stills": {},
        "gifs": {
            # Eight seconds of the hiker walking to the beach while the
            # camera swings around the island, for the README.
            "island-tour.gif": (range(50, 450, 2), TOUR_GIF),
        },
    },
}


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


def gif(ffmpeg, frames, numbers, settings, target, work):
    sequence = work / target.stem
    sequence.mkdir()
    for index, number in enumerate(numbers, start=1):
        shutil.copy(frames / f"{number:06d}.png", sequence / f"{index:04d}.png")
    width, colors, crop = settings["width"], settings["colors"], settings["crop"]
    palette = (f"split[a][b];[a]palettegen=max_colors={colors}:stats_mode=full[p];"
               "[b][p]paletteuse=dither=none")
    scale = f"scale={width}:-1:flags={settings.get('flags', 'neighbor')},"
    if crop:
        scale = f"{crop},scale={width}:-1:flags=lanczos,"
    subprocess.run(
        [ffmpeg, "-loglevel", "error", "-y", "-framerate", str(settings["fps"]),
         "-i", str(sequence / "%04d.png"), "-vf", scale + palette, "-loop", "0", str(target)],
        check=True,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", default=str(ROOT / "target/debug/tua"))
    parser.add_argument("--love", default="love")
    parser.add_argument("--output", type=Path, default=OUTPUT)
    parser.add_argument("--only", choices=sorted(TIMELINES), action="append",
                        help="render only this timeline; repeat for more")
    args = parser.parse_args()
    love = find(args.love, MAC_LOVE if args.love == "love" else None)
    ffmpeg = find("ffmpeg")
    with tempfile.TemporaryDirectory(prefix="tua-island-figures-") as directory:
        work = Path(directory)
        for timeline, plan in TIMELINES.items():
            if args.only and timeline not in args.only:
                continue
            output = args.output / plan["folder"]
            output.mkdir(parents=True, exist_ok=True)
            replay = work / Path(timeline).stem
            subprocess.run(
                [sys.executable, str(ROOT / "scripts/love_replay.py"), "--project", str(PROJECT),
                 "--tua", args.tua, "--love", love, "--scenario", str(PROJECT / "tests" / timeline),
                 "--frames", str(plan["frames"]), "--fps", str(plan.get("fps", 60)), "--capture",
                 "--output", str(replay)],
                check=True,
            )
            frames = replay / "frames"
            for name, (number, flags) in plan["stills"].items():
                still(ffmpeg, frames / f"{number:06d}.png", output / name, flags)
                print(f"FIGURE\t{name}")
            for name, (numbers, settings) in plan["gifs"].items():
                gif(ffmpeg, frames, numbers, settings, output / name, work)
                print(f"FIGURE\t{name}")


if __name__ == "__main__":
    main()
