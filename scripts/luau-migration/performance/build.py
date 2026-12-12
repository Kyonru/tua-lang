#!/usr/bin/env python3
"""Link an upstream measurement control from the already acquired M1 pins."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess

HERE = Path(__file__).resolve().parent
PINS = json.loads((HERE.parent / "analyzer/pins.json").read_text())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    deps = args.deps.resolve()
    for key in ("luau", "luau_lsp"):
        pin = PINS[key]
        assert hashlib.sha256((deps / pin["archive"]).read_bytes()).hexdigest() == pin["sha256"], key
    luau = deps / ("luau-" + PINS["luau"]["revision"])
    lsp = deps / ("luau-lsp-" + PINS["luau_lsp"]["revision"])
    if platform.system() == "Darwin":
        flag, suffix = "-dynamiclib", ".dylib"
    elif platform.system() == "Linux":
        flag, suffix = "-shared", ".so"
    else:
        raise SystemExit("This M1 control qualifies macOS/Linux only")
    args.out.mkdir(parents=True, exist_ok=True)
    output = args.out / f"libtua_perf_upstream{suffix}"
    includes = [f"-I{luau / name / 'include'}" for name in ("Ast", "Common", "Analysis", "Compiler", "Config", "VM")]
    libs = [str(deps / "build/luau" / f"libLuau.{name}.a") for name in ("Analysis", "Ast", "Config", "Compiler", "VM", "Common")]
    cmd = ["c++", "-std=c++17", "-O2", "-fPIC", flag, *includes, "-isystem", str(lsp / "extern/json/include"),
           str(HERE / "upstream.cpp"), *libs, "-o", str(output)]
    subprocess.run(cmd, check=True)
    metadata = {
        "command": cmd,
        "pins": PINS,
        "compiler": subprocess.check_output(["c++", "--version"], text=True).splitlines()[0],
        "sourceSha256": hashlib.sha256((HERE / "upstream.cpp").read_bytes()).hexdigest(),
        "projectionSha256": hashlib.sha256((HERE.parent / "domains/projection.hpp").read_bytes()).hexdigest(),
        "libraries": {name: hashlib.sha256(Path(name).read_bytes()).hexdigest() for name in libs},
        "outputSha256": hashlib.sha256(output.read_bytes()).hexdigest(),
    }
    (args.out / "control-build.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(f"{metadata['outputSha256']}  {output}")


if __name__ == "__main__":
    main()
