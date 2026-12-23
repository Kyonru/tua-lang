#!/usr/bin/env python3
"""Render the Scene3D terrain figures in docs/assets/experimental-3d/terrain.

The figures are drawn by scripts/terrain-figures with the shipped Scene3D
runtime in vendor/runtime, from the island example's height map and ground
paint, so they show what the code does. LÖVE opens a small window while it
draws.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "docs/assets/experimental-3d/terrain"
HEIGHT_MAP = ROOT / "examples/3d/scene3d-island/src/assets/island-height.png"
GROUND_PAINT = ROOT / "examples/3d/scene3d-island/src/assets/island-ground.png"
MAC_LOVE = Path("/Applications/love.app/Contents/MacOS/love")
FIGURES = ["terrace-hardness.png", "ground-colors.png"]


def find_love(name):
    found = shutil.which(name)
    if found:
        return found
    if name == "love" and MAC_LOVE.exists():
        return str(MAC_LOVE)
    sys.exit(f"LÖVE was not found: {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--love", default=os.environ.get("TUA_LOVE_BIN", "love"))
    args = parser.parse_args()
    love = find_love(args.love)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        command = [love, str(ROOT / "scripts/terrain-figures"), str(work), str(ROOT / "vendor/runtime"),
                   str(HEIGHT_MAP), str(GROUND_PAINT)]
        if sys.platform == "darwin":
            command += ["-ApplePersistenceIgnoreState", "YES"]
        result = subprocess.run(command, capture_output=True, text=True, timeout=300)
        missing = [name for name in FIGURES if not (work / name).exists()]
        if result.returncode != 0 or missing:
            sys.exit(f"Figure rendering failed:\n{result.stdout}\n{result.stderr}")
        for name in FIGURES:
            shutil.copyfile(work / name, OUTPUT / name)
            print(f"{name}: {(OUTPUT / name).stat().st_size // 1024} KiB")


if __name__ == "__main__":
    main()
