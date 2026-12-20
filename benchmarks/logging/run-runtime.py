#!/usr/bin/env python3
"""Benchmark the real LÖVE runtime against a private, disposable save directory."""
import argparse
from pathlib import Path
import subprocess
import shutil
import uuid

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--love", default="love")
    args = parser.parse_args()
    identity = "tua-logging-bench-" + uuid.uuid4().hex
    result = subprocess.run(
        [args.love, str(HERE / "runtime"), str(REPO / "vendor/runtime/tualog.lua"), identity],
        capture_output=True, text=True, timeout=45,
    )
    save = None
    try:
        for line in result.stdout.splitlines():
            if line.startswith("BENCH_SAVE\t"):
                candidate = Path(line.split("\t", 1)[1]).resolve()
                if candidate.name == identity:
                    save = candidate
            elif line.startswith("BENCH"):
                print(line)
        assert result.returncode == 0 and "BENCH_DONE" in result.stdout, result.stderr
    finally:
        if save and save.exists():
            shutil.rmtree(save)


if __name__ == "__main__":
    main()
