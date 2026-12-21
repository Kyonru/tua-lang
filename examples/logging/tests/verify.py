#!/usr/bin/env python3
"""Verify the logging example using real emitted Lua and stock LÖVE."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import uuid

PROJECT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", default="tua")
    parser.add_argument("--love", default="love")
    parser.add_argument("--screenshot", type=Path, help="Capture a screenshot of the real overlay instead of the smoke burst.")
    args = parser.parse_args()
    tua = str(Path(args.tua).resolve()) if "/" in args.tua else args.tua
    love = str(Path(args.love).resolve()) if "/" in args.love else args.love
    identity = "tua-logging-test-" + uuid.uuid4().hex
    save_directory = None
    with tempfile.TemporaryDirectory(prefix="tua-logging-smoke-") as temp:
        project = Path(temp)
        shutil.copytree(PROJECT / "src", project / "src")
        shutil.copyfile(PROJECT / "tua.toml", project / "tua.toml")
        subprocess.run([tua, "fmt", "--check"], cwd=project, check=True, timeout=60)
        subprocess.run([tua, "check"], cwd=project, check=True, timeout=60)
        subprocess.run([tua, "build"], cwd=project, check=True, timeout=60)
        try:
            result = subprocess.run(
                [love, str(project / "build"), "capture" if args.screenshot else "smoke", identity],
                cwd=project, capture_output=True, text=True, timeout=30,
            )
            for line in result.stdout.splitlines():
                if line.startswith("LOG_SAVE_DIRECTORY\t"):
                    candidate = Path(line.split("\t", 1)[1]).resolve()
                    if candidate.name == identity:
                        save_directory = candidate
            assert result.returncode == 0, (result.stdout, result.stderr)
            assert save_directory is not None, "missing isolated save directory"
            if args.screenshot:
                screenshot = save_directory / "logging-overlay.png"
                assert screenshot.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"), screenshot
                args.screenshot.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(screenshot, args.screenshot)
                print(f"Captured {args.screenshot}")
                return
            assert "LOGGING_SMOKE_OK" in result.stdout, result.stdout
            assert "Ordinary Lua print" in result.stdout, result.stdout
            assert "attempt to index" in result.stdout, result.stdout
            segments = sorted((save_directory / "logs").glob("game*.jsonl"))
            assert 2 <= len(segments) <= 3, segments
            records = []
            for segment in segments:
                assert segment.stat().st_size <= 16384, segment
                records.extend(json.loads(line) for line in segment.read_text().splitlines())
            assert any(record.get("event") == "path.checked" for record in records)
            assert any(record.get("event") == "smoke.failure" and "attempt to index" in record["fields"]["message"] for record in records)
            assert all(record["v"] == 1 and record.get("time") for record in records)
            print(f"Verified {len(records)} retained records in {len(segments)} real LÖVE files.")
        finally:
            if save_directory and save_directory.exists():
                shutil.rmtree(save_directory)


if __name__ == "__main__":
    main()
