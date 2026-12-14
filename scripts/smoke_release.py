#!/usr/bin/env python3
"""Exercise server bytes extracted from the native archive and VSIX."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile


def smoke(binary: Path, version: str, project: Path) -> None:
    binary.chmod(0o755)
    result = subprocess.run([str(binary), "--version"], check=True, capture_output=True, text=True, timeout=15)
    if result.stdout.strip() != f"tua {version}":
        raise ValueError("packaged server version mismatch")
    project.mkdir()
    subprocess.run([str(binary), "init"], cwd=project, check=True, timeout=15)
    config = project / "tua.toml"
    with config.open("rb") as handle:
        if tomllib.load(handle).get("language") != "luau":
            raise ValueError("packaged server did not initialize a Luau project")
    (project / "src/main.tua").write_text("local count: number = 1\nprint(count)\n", encoding="utf-8")
    for command in ["check", "build"]:
        subprocess.run([str(binary), command], cwd=project, check=True, timeout=30)
    if not (project / "build/main.lua").is_file():
        raise ValueError("packaged server did not produce Lua")
    (project / "src/main.tua").write_text('local count: number = "wrong"\n', encoding="utf-8")
    result = subprocess.run([str(binary), "check"], cwd=project, capture_output=True, timeout=30)
    if result.returncode == 0 or b"TL1100" not in result.stderr:
        raise ValueError("packaged server failed to report an upstream type error")

    config.write_text('source = "src"\nout = "build"\n', encoding="utf-8")
    result = subprocess.run([str(binary), "check"], cwd=project, capture_output=True, timeout=30)
    if result.returncode == 0 or b"requires explicit Luau adoption" not in result.stderr:
        raise ValueError("packaged server did not require adoption for unmarked typed source")

    config.write_text(
        'language = "luau"\nsource = "src"\nout = "build"\ntarget = "lua51"\n',
        encoding="utf-8",
    )
    (project / "src/player.luau").write_text(
        "export type Player = { score: number }\nlocal player = { score = 2 }\nreturn player\n",
        encoding="utf-8",
    )
    (project / "src/main.tua").write_text(
        'local player = require("./player")\nlocal score: number = player.score\n'
        'score += 3\nlocal result = if score > 0 then score else 0\nreturn result\n',
        encoding="utf-8",
    )
    for command in (["fmt"], ["fmt", "--check"], ["check"], ["build"]):
        subprocess.run([str(binary), *command], cwd=project, check=True, timeout=30)
    emitted = (project / "build/main.lua").read_text(encoding="utf-8")
    if 'require("player")' not in emitted or "score: number" in emitted or "+=" in emitted:
        raise ValueError("packaged native compiler did not emit canonical stock Lua")
    if not (project / "build/player.lua").is_file():
        raise ValueError("packaged native compiler did not support the .luau suffix")
    (project / "src/main.tua").write_text(
        'local player = require("./player")\nlocal score: string = player.score\n',
        encoding="utf-8",
    )
    result = subprocess.run([str(binary), "check"], cwd=project, capture_output=True, timeout=30)
    if result.returncode == 0 or b"TL1100" not in result.stderr:
        raise ValueError("packaged server failed cross-module type checking")


def verify_native_notices(read, prefix: str) -> dict[str, bytes]:
    base = prefix + "third-party/luau/"
    inventory = read(base + "components.json")
    value = json.loads(inventory)
    if value["runtimeDependency"] is not False or value["schemaVersion"] != 1:
        raise ValueError("invalid native inventory")
    files = {"components.json": inventory}
    for name, digest in value["notices"].items():
        if not name or Path(name).name != name or name in {".", ".."}:
            raise ValueError("unsafe native notice name")
        data = read(base + name)
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"native notice mismatch: {name}")
        files[name] = data
    required = {"LUAU-LICENSE.txt", "LUAU-LSP-LICENSE.md", "JSON-PACKAGE-LICENSE.txt",
                "NLOHMANN-NOTICES.txt", "APACHE-2.0.txt", "compiled-components.cdx.json", "cargo-lock"}
    if not required.issubset(files):
        raise ValueError("incomplete native license/dependency inventory")
    bom = json.loads(files["compiled-components.cdx.json"])
    if bom["bomFormat"] != "CycloneDX" or not bom["components"] or not bom["dependencies"]:
        raise ValueError("missing compiled SBOM")
    return files


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--vsix", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()
    executable = "tua.exe" if os.name == "nt" else "tua"
    member = f"tua-{args.version}-{args.target}/{executable}"
    if args.archive.suffix == ".zip":
        with zipfile.ZipFile(args.archive) as archive:
            if archive.testzip() is not None:
                raise ValueError("corrupt server archive")
            standalone = archive.read(member)
            standalone_notices = verify_native_notices(archive.read, f"tua-{args.version}-{args.target}/")
    else:
        with tarfile.open(args.archive) as archive:
            info = archive.getmember(member)
            if not info.isfile():
                raise ValueError("server archive member is not a regular file")
            standalone = archive.extractfile(info).read()
            def read_member(name):
                info = archive.getmember(name)
                if not info.isfile():
                    raise ValueError(f"invalid native notice member {name}")
                return archive.extractfile(info).read()
            standalone_notices = verify_native_notices(read_member, f"tua-{args.version}-{args.target}/")
    with zipfile.ZipFile(args.vsix) as archive:
        if archive.testzip() is not None:
            raise ValueError("corrupt VSIX")
        manifest = json.loads(archive.read("extension/package.json"))
        if manifest["version"] != args.version:
            raise ValueError("VSIX version mismatch")
        archive.getinfo("extension/" + manifest["main"].removeprefix("./"))
        bundled = archive.read("extension/bin/" + executable)
        bundled_notices = verify_native_notices(archive.read, "extension/")
    if standalone_notices != bundled_notices:
        raise ValueError("standalone and VSIX native notices differ")
    if standalone != bundled:
        raise ValueError("standalone and bundled server differ")
    # Extract only known member bytes, never arbitrary archive paths or links.
    with tempfile.TemporaryDirectory(prefix="tua-artifact-smoke-") as temp:
        root = Path(temp)
        for name, contents in [("standalone", standalone), ("vsix", bundled)]:
            folder = root / name
            folder.mkdir()
            binary = folder / executable
            binary.write_bytes(contents)
            smoke(binary, args.version, folder / "project")
    print("Packaged standalone and VSIX servers passed")


if __name__ == "__main__":
    main()
