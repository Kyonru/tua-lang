#!/usr/bin/env python3
"""Build and run a separate, pinned legacy-to-Luau review planner.

The planner never changes its input project. It emits a report and a unified
patch for only source-qualified mechanical changes; manual cases remain
explicit. It is independent of the adopted compiler and remains usable after
legacy retirement through the preserved Git revision.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
BASELINE = "5938117f43834a2d7b745471a11bf7281868ee33"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def build(args):
    work = args.work.resolve()
    repo = args.repo.resolve()
    if work.exists() and any(work.iterdir()):
        raise ValueError("converter work directory must be empty")
    work.mkdir(parents=True, exist_ok=True)
    source = work / "legacy-source"
    source.mkdir()
    # Read the recorded revision without checking it out or altering history.
    archive = subprocess.Popen(["git", "-C", repo, "archive", BASELINE], stdout=subprocess.PIPE)
    try:
        subprocess.run(["tar", "-xf", "-", "-C", source], stdin=archive.stdout, check=True)
    finally:
        archive.stdout.close()
    if archive.wait():
        raise ValueError(f"cannot materialize pinned legacy revision {BASELINE}")
    env = dict(os.environ, CARGO_TARGET_DIR=str(work / "target"), CARGO_INCREMENTAL="0")
    with (work / "cargo.jsonl").open("w") as stdout, (work / "cargo.log").open("w") as stderr:
        subprocess.run(
            ["cargo", "build", "--release", "--locked", "--offline", "-p", "tua-core",
             "--message-format=json"], cwd=source, env=env, stdout=stdout, stderr=stderr, check=True)
    artifacts = {}
    for line in (work / "cargo.jsonl").read_text().splitlines():
        item = json.loads(line)
        if item.get("reason") != "compiler-artifact":
            continue
        name = item["target"]["name"]
        if name not in {"tua_core", "serde_json", "full_moon"}:
            continue
        if name == "full_moon" and not item["package_id"].startswith("registry+"):
            continue  # distinguish the formatter fork
        for file in item["filenames"]:
            if file.endswith(".rlib"):
                path = Path(file).resolve()
                if name in artifacts and path != artifacts[name]:
                    raise ValueError(f"ambiguous pinned artifact {name}")
                artifacts[name] = path
    if set(artifacts) != {"tua_core", "serde_json", "full_moon"}:
        raise ValueError("required pinned artifact not built")
    commands = {}
    outputs = {}
    for name in ("legacy_inventory", "legacy_convert"):
        output = work / name
        command = ["rustc", "--edition=2021", "-O", "-D", "warnings",
                   "-L", f"dependency={artifacts['full_moon'].parent}"]
        for crate, path in sorted(artifacts.items()):
            command += ["--extern", f"{crate}={path}"]
        command += [str(HERE / f"{name}.rs"), "-o", str(output)]
        subprocess.run(command, cwd=source, check=True)
        commands[name] = command
        outputs[name] = sha(output.read_bytes())
    manifest = {
        "version": 1, "baseline": BASELINE, "outputs": outputs, "commands": commands,
        "artifacts": {name: {"path": str(path), "sha256": sha(path.read_bytes())}
                      for name, path in artifacts.items()},
    }
    (work / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"Built separate pinned migration planner in {work}")


def confined_inputs(root, manifest, extension):
    paths = []
    for line in manifest.read_text().splitlines():
        if not line:
            continue
        path = Path(line)
        if path.is_absolute() or ".." in path.parts or not path.parts:
            raise ValueError(f"unconfined source path {line!r}")
        if path.suffix != "." + extension:
            continue
        current = root
        for part in path.parts:
            current /= part
            if current.is_symlink():
                raise ValueError(f"symlink input {path}")
        if not current.is_file():
            raise ValueError(f"missing source input {path}")
        paths.append(path.as_posix())
    return sorted(set(paths))


def facts(executable, root, paths):
    result = subprocess.run([str(executable)], cwd=root, input="\n".join(paths) + "\n",
                            text=True, capture_output=True, check=True)
    rows = [json.loads(line) for line in result.stdout.splitlines() if line]
    if [row["path"] for row in rows] != paths:
        raise ValueError("planner response did not match exact ordered source paths")
    return rows


def plan(args):
    work = args.work.resolve()
    root = args.root.resolve()
    manifest = json.loads((work / "manifest.json").read_text())
    if manifest["baseline"] != BASELINE or manifest["version"] != 1:
        raise ValueError("unexpected legacy planner pin")
    for name in ("legacy_inventory", "legacy_convert"):
        if sha((work / name).read_bytes()) != manifest["outputs"][name]:
            raise ValueError(f"pinned planner artifact changed: {name}")
    paths = confined_inputs(root, args.paths, args.extension)
    if not paths:
        raise ValueError("no selected typed source paths")
    original = {path: (root / path).read_bytes() for path in paths}
    rows = facts(work / "legacy_convert", root, paths)
    # The original pinned inventory has precise construct/site and module
    # syntax facts; custom extensions still receive the converter's parser
    # report but are not mislabeled as native .tua by that older tool.
    inventory = (facts(work / "legacy_inventory", root, paths)
                 if args.extension == "tua" else [{} for _ in paths])
    reports, patch = [], []
    for record, inventory_row in zip(rows, inventory):
        path = record["path"]
        source = original[path]
        if (root / path).read_bytes() != source:
            raise ValueError(f"source changed during read-only planning: {path}")
        edits = record.pop("edits", [])
        candidate = record.pop("candidate", None)
        if record["diagnostics"]:
            if edits:
                raise ValueError("planner proposed edits after a parse failure")
            candidate = None
        if candidate is not None:
            cursor = 0
            chunks = []
            for edit in edits:
                start, end = edit["start"], edit["end"]
                if not cursor <= start <= end <= len(source):
                    raise ValueError(f"invalid/overlapping authored edit in {path}")
                if source[start:end] != edit["before"].encode("utf-8"):
                    raise ValueError(f"edit does not match authored bytes in {path}")
                chunks += [source[cursor:start], edit["after"].encode("utf-8")]
                cursor = end
            chunks.append(source[cursor:])
            if b"".join(chunks) != candidate.encode("utf-8"):
                raise ValueError(f"candidate does not match source-backed edit plan: {path}")
            if edits:
                for line in difflib.unified_diff(
                    source.decode("utf-8").splitlines(keepends=True),
                    candidate.splitlines(keepends=True), fromfile=f"a/{path}", tofile=f"b/{path}"):
                    patch.append(line if line.endswith("\n") else line + "\n\\ No newline at end of file\n")
        # Inventory remains source-derived and read-only. Surface constructs
        # the bounded mechanical planner intentionally never guesses.
        for kind in ("class", "class_inheritance", "class_protocol_implementation",
                     "protocol_header", "generic_bound", "readonly_application",
                     "tuple_type", "normalized_is_calls", "sprite_declaration"):
            amount = inventory_row.get("counts", {}).get(kind, 0)
            if amount:
                sites = [site for site in inventory_row.get("sites", []) if site["kind"] == kind]
                record["manual"].append({"kind": kind, "count": amount, "sites": sites,
                                         "reason": "manual semantic/runtime parity review"})
        reports.append({
            **record, "sha256": sha(source), "edits": edits, "legacyInventory": inventory_row,
        })
    report = {"version": 1, "baseline": BASELINE, "files": reports,
              "changedFiles": sum(bool(row["edits"]) for row in reports),
              "manualFiles": sum(bool(row["manual"]) for row in reports),
              "unparsedFiles": sum(bool(row["diagnostics"]) for row in reports)}
    for output in (args.report, args.patch):
        if output.is_symlink() or output.resolve() in {root / path for path in paths}:
            raise ValueError("report/patch cannot overwrite an authored input")
        if output.exists():
            raise ValueError(f"output already exists: {output}")
    if args.report.resolve() == args.patch.resolve():
        raise ValueError("choose different report and patch outputs")
    args.report.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    args.patch.write_text("".join(patch))
    print(f"Read-only migration plan: {report['changedFiles']} edited, "
          f"{report['manualFiles']} manual, {report['unparsedFiles']} unparsed files")
    print(f"Report {args.report}; review patch {args.patch}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build")
    create.add_argument("--repo", type=Path, default=HERE.parents[1])
    create.add_argument("--work", type=Path, required=True)
    create.set_defaults(run=build)
    review = commands.add_parser("plan")
    review.add_argument("--work", type=Path, required=True)
    review.add_argument("--root", type=Path, required=True)
    review.add_argument("--paths", type=Path, required=True, help="newline-separated relative files")
    review.add_argument("--extension", default="tua")
    review.add_argument("--report", type=Path, required=True)
    review.add_argument("--patch", type=Path, required=True)
    review.set_defaults(run=plan)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
