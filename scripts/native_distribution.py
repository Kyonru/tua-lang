"""Exact notice inventory for a statically linked Luau preview artifact."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys
import tarfile
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parent.parent
ANALYZER = ROOT / "scripts/luau-migration/analyzer"
sys.path.insert(0, str(ANALYZER))
from prepare_deps import PINS, qualified_archives  # noqa: E402

PREFIX = "third-party/luau"


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read_member(archive: Path, member: str) -> bytes:
    with tarfile.open(archive) as source:
        info = source.getmember(member)
        if not info.isfile() or info.size > 16 * 1024 * 1024:
            raise ValueError(f"Invalid notice input: {member}")
        with source.extractfile(info) as content:
            return content.read()


def compiled_sbom(repo: Path, target: str, native: list[dict]) -> bytes:
    """Describe the locked, target-filtered compiled crate graph and native components."""
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", target, "--features", "tua-cli/luau-migration-spike"
    ], cwd=repo))
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    app = next(p for p in packages.values() if p["name"] == "tua-cli" and p["source"] is None)
    lock = tomllib.loads((repo / "Cargo.lock").read_text())
    checksums = {(p["name"], p["version"], p.get("source")): p.get("checksum")
                 for p in lock["package"]}

    def reference(package):
        return f"cargo:{package['name']}@{package['version']}"

    def component(package):
        result = {"type": "application" if package["id"] == app["id"] else "library",
                  "bom-ref": reference(package), "name": package["name"], "version": package["version"]}
        if package.get("license"):
            result["licenses"] = [{"expression": package["license"]}]
        if package.get("source", "") and package["source"].startswith("registry+"):
            result["purl"] = f"pkg:cargo/{package['name']}@{package['version']}"
            checksum = checksums.get((package["name"], package["version"], package["source"]))
            if checksum:
                result["hashes"] = [{"alg": "SHA-256", "content": checksum}]
        return result

    pending = [app["id"]]
    visited = set()
    dependencies = []
    while pending:
        package_id = pending.pop()
        if package_id in visited:
            continue
        visited.add(package_id)
        # Include build dependencies as part of the compiled supply chain;
        # workspace dev/test dependencies are deliberately excluded.
        children = sorted({dep["pkg"] for dep in nodes[package_id]["deps"]
                           if any(kind["kind"] != "dev" for kind in dep["dep_kinds"])})
        pending.extend(children)
        dependencies.append({"ref": reference(packages[package_id]),
                             "dependsOn": sorted(reference(packages[child]) for child in children)})
    components = [component(packages[p]) for p in visited if p != app["id"]]
    for item in native:
        entry = {"type": "library", "bom-ref": "native:" + item["name"],
                 "name": item["name"], "version": item["version"],
                 "licenses": [{"expression": item["license"]}]}
        checksum = item.get("archiveSha256") or item.get("headerSha256")
        if checksum:
            entry["hashes"] = [{"alg": "SHA-256", "content": checksum}]
        components.append(entry)
        dependencies.append({"ref": entry["bom-ref"], "dependsOn": []})
    core = next(item for item in dependencies if item["ref"].startswith("cargo:tua-core@"))
    core["dependsOn"] += sorted("native:" + item["name"] for item in native)
    result = {
        "bomFormat": "CycloneDX", "specVersion": "1.5", "version": 1,
        "metadata": {"component": component(app),
                     "properties": [{"name": "tua:target", "value": target},
                                    {"name": "tua:mode", "value": "explicit Luau preview"}]},
        "components": sorted(components, key=lambda item: item["bom-ref"]),
        "dependencies": sorted(dependencies, key=lambda item: item["ref"]),
    }
    return (json.dumps(result, indent=2, sort_keys=True) + "\n").encode()


def native_entries(repo: Path, deps: Path, target: str) -> list[tuple[str, bytes, int]]:
    archives = qualified_archives(deps)
    luau = "luau-" + PINS["luau"]["revision"]
    lsp = "luau-lsp-" + PINS["luau_lsp"]["revision"]
    json_header = read_member(archives["luau_lsp"], lsp + "/extern/json/include/nlohmann/json.hpp")
    # Preserve upstream notice text, including the embedded HEDLEY CC0 notice
    # and the attributed Apache-licensed integer_sequence implementation.
    notice = json_header[:json_header.index(b"*/") + 2]
    hedley_begin = json_header.index(b"copyright and related and neighboring rights")
    hedley_end = json_header.index(b"SPDX-License-Identifier: CC0-1.0", hedley_begin)
    hedley_start = json_header.rfind(b"/*", 0, hedley_begin)
    hedley_finish = json_header.index(b"*/", hedley_end) + 2
    extra = json_header[hedley_start:hedley_finish]
    abseil = json_header[json_header.index(b"// The following code is taken from https://github.com/abseil"):].split(b"//// START OF CODE FROM GOOGLE ABSEIL", 1)[0]
    # Include the remaining explicit component attributions in the pinned
    # amalgamated header, not just its top-level copyright.
    additional = []
    for attribution in (b"Copyright (c) 2009 Florian Loitsch", b"Copyright (c) 2008-2009 Bjoern Hoehrmann"):
        location = json_header.index(attribution)
        start = json_header.rfind(b"/*", 0, location)
        finish = json_header.index(b"*/", location) + 2
        additional.append(json_header[start:finish])
    files = {
        "LUAU-LICENSE.txt": read_member(archives["luau"], luau + "/LICENSE.txt"),
        "LUAU-LSP-LICENSE.md": read_member(archives["luau_lsp"], lsp + "/LICENSE.md"),
        "JSON-PACKAGE-LICENSE.txt": read_member(archives["luau_lsp"], lsp + "/extern/json/LICENSE"),
        "NLOHMANN-NOTICES.txt": b"\n\n".join([notice, extra, abseil, *additional]),
        "APACHE-2.0.txt": (repo / "vendor/native-notices/APACHE-2.0.txt").read_bytes(),
    }
    # The distribution inventory records the actual linked native packages,
    # not unlinked upstream test/CLI/LSP dependencies. Rust/formatter and
    # runtime-library inventories are separate existing product components.
    components = [
        {"name": "Luau", "version": PINS["luau"]["revision"], "license": "MIT",
         "archiveSha256": PINS["luau"]["sha256"],
         "objects": ["Analysis", "Ast", "Compiler", "Config", "Common", "VM"]},
        {"name": "luau-lsp", "version": PINS["luau_lsp"]["release"],
         "revision": PINS["luau_lsp"]["revision"], "license": "MIT",
         "archiveSha256": PINS["luau_lsp"]["sha256"], "usage": "pinned source revision and vendored header"},
        {"name": "nlohmann/json", "version": "3.10.5",
         "license": "MIT AND Apache-2.0 AND CC0-1.0", "headerSha256": sha(json_header)},
    ]
    files["compiled-components.cdx.json"] = compiled_sbom(repo, target, components)
    files["cargo-lock"] = (repo / "Cargo.lock").read_bytes()
    patches = sorted((repo / "scripts/luau-migration/contextual_hook").glob("upstream-*.patch"))
    files["components.json"] = (json.dumps({
        "schemaVersion": 1,
        "scope": "statically linked native analyzer and embedded JSON headers",
        "runtimeDependency": False,
        "components": components,
        "pinnedPatchFiles": {p.name: sha(p.read_bytes()) for p in patches},
        "notices": {name: sha(data) for name, data in sorted(files.items())},
    }, indent=2, sort_keys=True) + "\n").encode()
    return [(f"{PREFIX}/{name}", content, 0o644) for name, content in sorted(files.items())]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--destination", type=Path, required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()
    for name, data, _ in native_entries(ROOT, args.deps.resolve(), args.target):
        target = args.destination / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)


if __name__ == "__main__":
    main()
