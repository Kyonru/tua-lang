#!/usr/bin/env python3
"""Build the exact M1 analyzer fixture from pre-acquired, digest-checked archives."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import tarfile


HERE = Path(__file__).resolve().parent
PINS = json.loads((HERE / "pins.json").read_text())


def run(*args):
    subprocess.run(args, check=True)


def source(root, pin, name):
    archive = root / pin["archive"]
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if digest != pin["sha256"]:
        raise ValueError(f"Unexpected archive digest for {archive}: {digest}")
    extracted = root / f"{name}-{pin['revision']}"
    if not extracted.exists():
        with tarfile.open(archive) as tar:
            tar.extractall(root, filter="data")
    # Existing extractions may be reused, but not silently patched. The
    # archive itself is the authority for every regular source file.
    with tarfile.open(archive) as tar:
        for member in tar:
            if member.isfile():
                path = root / member.name
                with tar.extractfile(member) as expected:
                    if not path.is_file() or path.read_bytes() != expected.read():
                        raise ValueError(f"Pinned source differs from archive: {path}")
    if not (extracted / "CMakeLists.txt").is_file():
        raise ValueError(f"Missing pinned source: {extracted}")
    return extracted


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path, help="Directory with the pinned archives")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--adapter-out", type=Path, help="Separate output directory for a new adapter comparison")
    args = parser.parse_args()
    deps = args.deps.resolve()
    if platform.system() not in {"Darwin", "Linux"}:
        raise SystemExit("M1 host build script qualifies macOS/Linux toolchains only; Windows remains open")
    luau = source(deps, PINS["luau"], "luau")
    lsp = source(deps, PINS["luau_lsp"], "luau-lsp")
    link = lsp / "luau"
    if link.is_dir() and not link.is_symlink():
        # GitHub's tar archive contains an empty gitlink directory.
        link.rmdir()
    if not link.is_symlink():
        link.symlink_to(luau, target_is_directory=True)
    if link.resolve() != luau:
        raise ValueError("Pinned luau-lsp submodule link points to a different revision")

    build = deps / "build"
    options = [
        "-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_POLICY_VERSION_MINIMUM=3.10",
        "-DCMAKE_POSITION_INDEPENDENT_CODE=ON",
        "-DLUAU_BUILD_TESTS=OFF", "-DLUAU_BUILD_CLI=ON",
        "-DLSP_WERROR=OFF", "-DLSP_BUILD_WITH_SENTRY=OFF",
    ]
    if platform.system() == "Darwin":
        options.append(f"-DCMAKE_OSX_ARCHITECTURES={platform.machine()}")
    run("cmake", "-S", str(lsp), "-B", str(build), "-G", "Ninja", *options)
    run("cmake", "--build", str(build), "--target", "Luau.LanguageServer.CLI",
        "Luau.Analyze.CLI", "Luau.Repl.CLI", "Luau.Compile.CLI", "-j", str(args.jobs))

    adapter = args.adapter_out.resolve() if args.adapter_out else deps / "adapter-build"
    adapter.mkdir(parents=True, exist_ok=True)
    includes = [f"-I{luau / name / 'include'}" for name in ("Ast", "Common", "Analysis", "Compiler", "Config", "VM")]
    libraries = [str(build / "luau" / f"libLuau.{name}.a")
                 for name in ("Analysis", "Ast", "Config", "Compiler", "VM", "Common")]
    flags = ["c++", "-std=c++17", "-O2", "-fPIC", *includes,
             "-isystem", str(lsp / "extern/json/include")]
    obj = adapter / "adapter.o"
    run(*flags, "-c", str(HERE / "adapter.cpp"), "-o", str(obj))
    run("ar", "rcs", str(build / "luau/libtua_luau_spike.a"), str(obj))
    if platform.system() == "Darwin":
        shared_flag, shared_name = "-dynamiclib", "libtua_luau_spike.dylib"
    else:
        shared_flag, shared_name = "-shared", "libtua_luau_spike.so"
    run("c++", shared_flag, str(obj), *libraries, "-o", str(adapter / shared_name))
    run(*flags, "-DTUA_LUAU_SPIKE_WORKER", str(HERE / "adapter.cpp"), *libraries,
        "-o", str(adapter / "tua-luau-worker"))
    print(f"Native library directory for the optional core feature: {build / 'luau'}")
    for path in (build / "luau-lsp", build / "luau/luau-analyze", build / "luau/luau", adapter / shared_name, adapter / "tua-luau-worker"):
        print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}")


if __name__ == "__main__":
    main()
