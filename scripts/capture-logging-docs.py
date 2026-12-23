#!/usr/bin/env python3
"""Regenerate logging documentation screenshots from VSCodium and stock LÖVE."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "docs/assets/editor"
MANIFEST = OUTPUT / "logging-capture.json"
IMAGES = ("game-console-failure.png", "game-console-event.png",
          "game-console-saved-log.png", "game-log-overlay.png")


def inspect(directory):
    images = []
    for name in IMAGES:
        data = (directory / name).read_bytes()
        assert data[:8] == b"\x89PNG\r\n\x1a\n" and data[12:16] == b"IHDR", name
        width, height = struct.unpack(">II", data[16:24])
        assert width >= 600 and height >= 200, (name, width, height)
        images.append({"file": name, "width": width, "height": height,
                       "sha256": hashlib.sha256(data).hexdigest()})
    return images


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--tua", default=os.environ.get("TUA_REAL_SERVER_PATH", str(ROOT / "target/debug/tua")))
    parser.add_argument("--love", default=os.environ.get("TUA_LOVE_BIN", "love"))
    args = parser.parse_args()
    if args.check:
        assert json.loads(MANIFEST.read_text())["images"] == inspect(OUTPUT)
        print("Verified four native logging screenshots.")
        return

    compiler = str(Path(args.tua).resolve())
    love = shutil.which(args.love) or args.love
    mac_love = Path("/Applications/love.app/Contents/MacOS/love")
    if args.love == "love" and not shutil.which(love) and mac_love.exists():
        love = str(mac_love)
    if Path(love).is_file():
        love = str(Path(love).resolve())
    env = {**os.environ, "TUA_REAL_SERVER_PATH": compiler, "TUA_LOGGING_DOCS_LOVE": love}
    codium = Path("/Applications/VSCodium.app/Contents/MacOS/VSCodium")
    if "VSCODE_EXECUTABLE_PATH" not in env and codium.exists():
        env["VSCODE_EXECUTABLE_PATH"] = str(codium)
    subprocess.run(["npm", "--prefix", "editors/vscode", "run", "build"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix="tua-logging-docs-") as temporary:
        captures = Path(temporary)
        env["TUA_LOGGING_DOCS_SCREENSHOTS"] = str(captures)
        for suite in ("game-console", "game-console-files"):
            subprocess.run(["node", "editors/vscode/test/real-server/run.js"], cwd=ROOT,
                           env={**env, "TUA_REAL_SERVER_SUITE": suite}, check=True, timeout=180)
        subprocess.run(["python3", "examples/tooling/logging/tests/verify.py", "--tua", compiler,
                        "--love", love, "--screenshot", str(captures / "game-log-overlay.png")],
                       cwd=ROOT, check=True, timeout=180)
        images = inspect(captures)
        manifest = {
            "compilerVersion": subprocess.check_output([compiler, "--version"], text=True).strip(),
            "loveVersion": subprocess.check_output([love, "--version"], text=True).strip(),
            "images": images,
        }
        for name in IMAGES:
            shutil.copyfile(captures / name, OUTPUT / name)
        MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")
    print("Captured four native logging screenshots.")


if __name__ == "__main__":
    main()
