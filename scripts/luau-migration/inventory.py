#!/usr/bin/env python3
"""Record the pinned legacy migration corpus without executing any game code."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import tarfile
import tempfile
import tomllib

BASELINE = "5938117f43834a2d7b745471a11bf7281868ee33"
HERE = Path(__file__).resolve().parent
SOURCE_EXTENSIONS = {".tua", ".lua", ".tdialogue"}
TEXT_EXTENSIONS = SOURCE_EXTENSIONS | {
    ".rs", ".js", ".ts", ".json", ".toml", ".lock", ".md", ".txt",
    ".luaurc", ".yml", ".yaml", ".py", ".sh", ".glsl", ".c", ".h",
}
SEMANTIC_REFERENCES = re.compile(
    r"\b(?:ParsedSource|RawParsedSource|TuaType|TypeEnvironment|TypeDatabase|"
    r"ProjectTypeDatabase|SemanticModel|HirModule|ScopeMap|SemanticIndex|"
    r"ModuleGraph|AnalysisHost|AnalysisSnapshot|LuaEmission|LoweringOperation|"
    r"BuiltinDomainRegistry)\b"
)
EXTENSION_REFERENCES = re.compile(
    r'\.tua\b|\.luau\b|\.lua\b|\.tdialogue\b|["\'](?:tua|luau|lua|tdialogue)["\']'
)
RUST_TEST = re.compile(
    r"(?m)^\s*#\[test\]\s*(?:#\[[^\]]+\]\s*)*fn\s+([\w]+)"
)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(repo, *args, **kwargs):
    return subprocess.run(args, cwd=repo, check=True, **kwargs)


def git_output(repo, *args):
    return run(repo, "git", *args, stdout=subprocess.PIPE).stdout


def git_paths(repo, *args):
    return [p.decode() for p in git_output(repo, *args).split(b"\x00") if p]


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def materialize(repo, snapshot, files):
    # Git's pinned tree is the input, not potentially changed or ignored files.
    # Only regular tracked text files are materialized; no symlinks followed.
    wanted = set(files)
    with tempfile.TemporaryFile() as archive:
        run(repo, "git", "archive", "--format=tar", BASELINE, "--", *files, stdout=archive)
        archive.seek(0)
        with tarfile.open(fileobj=archive) as contents:
            for member in contents:
                if member.name not in wanted or not member.isfile():
                    continue
                relative = PurePosixPath(member.name)
                if relative.is_absolute() or ".." in relative.parts:
                    raise ValueError(f"Unsafe tracked path: {relative}")
                target = snapshot.joinpath(*relative.parts)
                target.parent.mkdir(parents=True, exist_ok=True)
                with contents.extractfile(member) as item:
                    target.write_bytes(item.read())


def build_probe(repo, output, artifact_log, files):
    if artifact_log is None:
        changed = set(git_paths(repo, "diff", "--name-only", "-z", BASELINE, "--"))
        if changed.intersection(files):
            raise ValueError(
                "Tracked baseline files differ. Build in an unchanged baseline checkout "
                "or use the explicitly captured M0 cargo JSON artifact log."
            )
        artifact_log = output / "cargo-artifacts.jsonl"
        with artifact_log.open("w") as stdout, (output / "cargo-build.log").open("w") as stderr:
            run(
                repo, "cargo", "build", "--release", "--locked", "--offline",
                "-p", "tua-cli", "--message-format=json", stdout=stdout, stderr=stderr,
            )
    artifacts = {}
    for line in artifact_log.read_text().splitlines():
        record = json.loads(line)
        if record.get("reason") != "compiler-artifact":
            continue
        name = record["target"]["name"]
        if name not in {"full_moon", "serde_json", "tua_core"}:
            continue
        if name == "full_moon" and not record["package_id"].startswith("registry+"):
            # The formatter fork has the same crate target name.
            continue
        artifact = next(Path(path) for path in record["filenames"] if path.endswith(".rlib"))
        if name in artifacts and artifacts[name] != artifact:
            raise ValueError(f"Ambiguous dependency artifact for {name}")
        artifacts[name] = artifact
    if set(artifacts) != {"full_moon", "serde_json", "tua_core"}:
        raise ValueError("Required compiled baseline artifacts are missing")
    executable = output / "legacy_inventory"
    args = ["rustc", "--edition=2021", "-O", "-D", "warnings",
            "-L", f"dependency={artifacts['full_moon'].parent}"]
    for name, artifact in sorted(artifacts.items()):
        args.extend(["--extern", f"{name}={artifact}"])
    args.extend([str(HERE / "legacy_inventory.rs"), "-o", str(executable)])
    run(repo, *args)
    write_json(output / "probe-toolchain.json", {
        "baseline": BASELINE,
        "rustc": run(repo, "rustc", "-Vv", capture_output=True, text=True).stdout,
        "command": args,
        "artifact_log_sha256": digest(artifact_log),
        "artifacts": {name: {"file": str(path), "sha256": digest(path)}
                      for name, path in artifacts.items()},
        "probe_sha256": digest(executable),
    })
    return executable


def text_file(snapshot, file):
    return (snapshot / file).read_text(encoding="utf-8")


def line_matches(text, pattern):
    return [
        {"line": i, "symbols": sorted(set(match.group(0) for match in pattern.finditer(line)))}
        for i, line in enumerate(text.splitlines(), 1)
        if pattern.search(line)
    ]


def static_inventory(snapshot, files, parser_facts):
    source_facts = {record["path"]: record for record in parser_facts}
    manifests = sorted(file for file in files if PurePosixPath(file).name == "tua.toml")
    projects = {}
    unconfigured = []
    for file in manifests:
        config = tomllib.loads(text_file(snapshot, file))
        root = PurePosixPath(file).parent
        projects[str(root)] = {"manifest": file, "config": config, "files": []}
    for path in sorted(source_facts):
        owner = next(
            (ancestor for ancestor in PurePosixPath(path).parents if str(ancestor) in projects),
            None,
        )
        if owner is None:
            unconfigured.append(path)
        else:
            projects[str(owner)]["files"].append(path)
    for project in projects.values():
        counts = Counter()
        construct_counts = Counter()
        for file in project["files"]:
            fact = source_facts[file]
            counts[f"{fact['extension']}_files"] += 1
            counts["parse_rejections"] += bool(fact["parse_diagnostics"])
            if fact["extension"] == "tua":
                construct_counts.update(fact.get("counts", {}))
        project["counts"] = counts
        project["typed_model_counts"] = construct_counts

    diagnostic_path = "crates/tua-core/src/diagnostic/mod.rs"
    diagnostics = [
        {"id": f"TL{int(number):04d}", "name": name, "references": []}
        for name, number in re.findall(
            r"pub const (\w+): Self = Self\((\d+)\);", text_file(snapshot, diagnostic_path)
        )
    ]
    diagnostic_by_name = {item["name"]: item for item in diagnostics}
    extension_sites = {}
    semantic_consumers = {}
    public_functions = {}
    tests = {}
    fixture_paths = []
    scopes = ("crates/", "editors/vscode/", "scripts/", "config/", "fuzz/", "benchmarks/")
    # These are static source inventory candidates, not compiler call graphs;
    # the parser_facts and legacy ModuleGraph supply actual source-language facts.
    for path in files:
        if any(part in {"fixtures", "fixture", "seeds", "fuzz_targets", "test", "tests", "cards"} for part in PurePosixPath(path).parts):
            fixture_paths.append(path)
        if not (snapshot / path).is_file():
            continue
        suffix = PurePosixPath(path).suffix
        if not path.startswith(scopes) or suffix not in {".rs", ".js", ".ts", ".py", ".json", ".sh"}:
            continue
        text = text_file(snapshot, path)
        extension_refs = line_matches(text, EXTENSION_REFERENCES)
        if extension_refs:
            extension_sites[path] = extension_refs
        if suffix == ".rs":
            consumers = line_matches(text, SEMANTIC_REFERENCES)
            if consumers:
                semantic_consumers[path] = consumers
            declarations = re.findall(r"(?m)^\s*pub fn (\w+)", text)
            if declarations:
                public_functions[path] = declarations
            test_names = RUST_TEST.findall(text)
            if test_names:
                tests[path] = test_names
            for name in set(re.findall(r"\bDiagnosticCode::(\w+)\b", text)):
                if name in diagnostic_by_name:
                    diagnostic_by_name[name]["references"].append(path)
    for item in diagnostics:
        item["references"].sort()

    api_text = text_file(snapshot, "crates/tua-cli/src/api.rs")
    dispatch = api_text.split("fn dispatch_api(", 1)[1].split("fn project_summary(", 1)[0]
    mcp = api_text.split("fn mcp_tools(", 1)[1].split("fn path_schema(", 1)[0]
    registry = text_file(snapshot, "crates/tua-lsp/src/server/request_registry.rs")
    protocol = re.findall(r'"([^"]+)" => Self::(\w+),', registry)
    extension = json.loads(text_file(snapshot, "editors/vscode/package.json"))
    schema = json.loads(text_file(snapshot, "config/schema.json"))
    cli_source = text_file(snapshot, "crates/tua-cli/src/args/mod.rs")
    commands = cli_source.split("Commands:\n", 1)[1].split("Options:\n", 1)[0]
    return {
        "revision": BASELINE,
        "tracked_paths": files,
        "projects": projects,
        "sources_without_manifest": unconfigured,
        "declaration_sources": [file for file in files if file.endswith(".d.tua")],
        "diagnostics": sorted(diagnostics, key=lambda item: item["id"]),
        "config_schema_settings": schema["settings"],
        "extension_sites": extension_sites,
        "semantic_consumer_sites": semantic_consumers,
        "rust_public_function_declarations": public_functions,
        "rust_test_declarations": tests,
        "fixture_paths": fixture_paths,
        "cli_commands": re.findall(r"(?m)^  ([\w-]+)\s", commands),
        "api_dispatch": re.findall(r'"(\w+)"\s*=>', dispatch),
        "mcp_tools": re.findall(r'\("(tua_[a-z_]+)",', mcp),
        "lsp_methods": [{"method": method, "kind": kind} for method, kind in protocol],
        "extension_registration": {
            "activationEvents": extension.get("activationEvents", []),
            "contributes": extension["contributes"],
            "engines": extension["engines"],
        },
        "fuzz_targets": [file for file in files if file.startswith("fuzz/fuzz_targets/")],
        "build_test_recipe": text_file(snapshot, "Makefile"),
        "workflows": [file for file in files if file.startswith(".github/workflows/")],
        "model_contract_files": [
            file for file in files
            if file.startswith("benchmarks/llm-language/") or file in {"docs/llms.txt", "llms.txt"}
        ],
    }


def probe(repo, executable, mode, paths, output):
    args = [str(executable)]
    if mode:
        args.append(mode)
    with output.open("w") as stdout, output.with_suffix(".stderr").open("w") as stderr:
        run(repo, *args, input="\n".join(paths) + "\n", text=True, stdout=stdout, stderr=stderr)


def verify_probe(executable, output):
    # The class/protocol/import facts must come from accepted source, not
    # words inside comments, strings or an intentionally invalid fixture.
    with tempfile.TemporaryDirectory(prefix="probe-fixture-", dir=output) as directory:
        root = Path(directory)
        (root / "sample.tua").write_text(
            """-- protocol Ghost { }
import type { Shared } from "./shared"

protocol Incrementable {
  increment(amount: number): number
}

final class Counter implements Incrementable {
  value: number = 0

  increment(amount: number = 1): number {
    self.value += amount
    return self.value
  }
}

type Options = { labels?: string[] }
local message = "class Fake protocol Fake is Fake"
local function matches(value: number | string): boolean
  if value is number then
    return true
  end
  return false
end
return { counter = Counter.new(), message = message, matches = matches }
""",
            encoding="utf-8",
        )
        (root / "plain.lua").write_text(
            '---@class Entity\n---@field name string\nlocal entity = {}\nreturn entity\n',
            encoding="utf-8",
        )
        (root / "invalid.tua").write_text("local =\n", encoding="utf-8")
        report = output / "probe-fixture.jsonl"
        probe(root, executable, None, ["sample.tua", "plain.lua", "invalid.tua"], report)
        typed, plain, rejected = [
            json.loads(line) for line in report.read_text().splitlines()
        ]
        expected = {
            "class": 1, "class_protocol_implementation": 1, "protocol_header": 1,
            "compound_assignment": 1, "default_class_field": 1, "default_parameter": 1,
            "array_type": 1, "optional_field": 1, "normalized_is_calls": 1,
            "type_import": 1,
        }
        if typed["parse_diagnostics"] or any(
            typed["counts"].get(name) != count for name, count in expected.items()
        ):
            raise ValueError(f"Unexpected parsed fixture facts: {typed}")
        if plain["parse_diagnostics"] or plain["counts"].get("luadoc_field") != 1:
            raise ValueError(f"LuaCATS fixture was not parsed: {plain}")
        if not rejected["parse_diagnostics"]:
            raise ValueError("Intentionally invalid typed source was accepted")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=HERE.parents[1])
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument(
        "--cargo-artifacts", type=Path,
        help="Reuse an already captured, known M0 baseline cargo JSON artifact log.",
    )
    args = parser.parse_args()
    repo = args.repo.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    files = sorted(git_paths(repo, "ls-tree", "-r", "-z", "--name-only", BASELINE))
    if any("\n" in file for file in files):
        raise ValueError("The legacy probe's line manifest cannot encode newline filenames")
    executable = build_probe(repo, output, args.cargo_artifacts, files)
    verify_probe(executable, output)
    wanted = [file for file in files if PurePosixPath(file).suffix in TEXT_EXTENSIONS or file == "Makefile"]
    source_paths = [file for file in wanted if PurePosixPath(file).suffix in SOURCE_EXTENSIONS]
    manifest_paths = [file for file in wanted if PurePosixPath(file).name == "tua.toml"]
    (output / "parser-paths.txt").write_text("\n".join(source_paths) + "\n")
    (output / "project-paths.txt").write_text("\n".join(manifest_paths) + "\n")
    with tempfile.TemporaryDirectory(prefix="legacy-snapshot-", dir=output) as directory:
        snapshot = Path(directory)
        materialize(repo, snapshot, wanted)
        probe(snapshot, executable, None, source_paths, output / "parser-facts.jsonl")
        probe(snapshot, executable, "--graph", source_paths + manifest_paths, output / "module-edges.jsonl")
        probe(snapshot, executable, "--runtime-manifest", [], output / "runtime-manifest.json")
        parser_facts = [json.loads(line) for line in (output / "parser-facts.jsonl").read_text().splitlines()]
        if [record["path"] for record in parser_facts] != source_paths:
            raise ValueError("The parser probe did not account for every tracked input")
        inventory = static_inventory(snapshot, files, parser_facts)
        write_json(output / "static-inventory.json", inventory)
    evidence = ["probe-fixture.jsonl", "parser-paths.txt", "project-paths.txt", "parser-facts.jsonl",
                "module-edges.jsonl", "runtime-manifest.json", "static-inventory.json"]
    write_json(output / "evidence-sha256.json", {file: digest(output / file) for file in evidence})
    print(f"Recorded {len(source_paths)} source files and {len(manifest_paths)} project manifests in {output}")


if __name__ == "__main__":
    main()
