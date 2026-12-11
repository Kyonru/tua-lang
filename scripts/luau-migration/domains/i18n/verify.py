#!/usr/bin/env python3
"""Actual pinned upstream I18n call identities, types, literal uses, and dirty closure."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ANALYZER = HERE.parents[1] / "analyzer"
sys.path.insert(0, str(ANALYZER))
from build_native import PINS, source  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", type=Path, required=True)
    parser.add_argument("--native-libs", type=Path, required=True)
    parser.add_argument("--context", type=Path, required=True, help="Exact native patched include directory")
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--cxx", default="c++")
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    luau = source(args.deps.resolve(), PINS["luau"], "luau")
    lsp = source(args.deps.resolve(), PINS["luau_lsp"], "luau-lsp")
    executable = evidence / "verify"
    flags = [args.cxx, "-std=c++17", "-frtti", "-O1", "-DNDEBUG", f"-I{args.context / 'Analysis/include'}",
             "-isystem", str(lsp / "extern/json/include")]
    flags += [f"-I{luau / name / 'include'}" for name in ("Analysis", "Ast", "Config", "Common", "Compiler", "VM")]
    libs = [str(args.native_libs / f"libLuau.{name}.a") for name in ("Analysis", "Config", "Ast", "Compiler", "VM", "Common")]
    build = subprocess.run(flags + [str(HERE / "verify.cpp"), *libs, "-o", str(executable)], capture_output=True, text=True, timeout=90)
    (evidence / "compile.log").write_text(build.stdout + build.stderr)
    assert build.returncode == 0, build.stderr
    host = ROOT / "vendor/runtime/tuai18n.contract.d.luau"
    fixtures = HERE / "fixtures"

    def run(name, importer="translate", edited=False):
        paths = [fixtures / f"{name}.luau", fixtures / f"{importer}.luau", fixtures / "catalog.json"]
        if edited:
            paths.append(fixtures / "catalog-edited.json")
        run = subprocess.run([str(executable), str(host), *map(str, paths)], capture_output=True, text=True, timeout=30)
        assert run.returncode == 0, run.stderr
        (evidence / f"{name}.json").write_text(run.stdout)
        parsed = json.loads(run.stdout)
        assert parsed[1]["checkedModules"] == [], parsed
        return parsed

    cold, warm, edit = run("main", edited=True)
    assert not cold["errors"] and not cold["domainDiagnostics"], cold
    assert not warm["errors"] and not warm["domainDiagnostics"]
    assert "ordinary" not in cold["uses"], cold
    assert any(item["value"] == "menu.greeting" and item["translation"] for item in cold["uses"]["translate"])
    assert not any(item["value"] == "fake" for item in cold["uses"]["main"])
    assert edit["dirtyModules"] == ["main", "translate"] and set(edit["checkedModules"]) == {"main", "translate"}, edit
    assert len(edit["errors"]) == 2 and all("I18nLines" in error["message"] for error in edit["errors"])

    negative = run("negative")[0]
    assert len(negative["errors"]) == 6, negative
    assert [item["severity"] for item in negative["domainDiagnostics"]] == ["error", "error", "error", "warning", "error", "warning"]
    assert any("numeric count" in item["message"] for item in negative["domainDiagnostics"])

    wrapper = run("wrapper-main", importer="wrapper")[0]
    assert not wrapper["errors"]
    assert [item["message"] for item in wrapper["domainDiagnostics"]] == [
        "unknown i18n key `menu.nope`", "i18n locale `zz` has no configured catalog", "unknown i18n key `missing`"]
    assert not any(item["value"] == "not-catalog" for item in wrapper["uses"]["main"])
    result = {"upstream": PINS["luau"]["revision"], "contractSha256": hashlib.sha256(host.read_bytes()).hexdigest(),
              "upstreamAnalysisArchiveSha256": hashlib.sha256(Path(libs[0]).read_bytes()).hexdigest(),
              "controls": "actual literal return shape, dynamic boundary, ordinary arity and type, wrapper aliases and shadowing, retained warm/incremental dirty closure"}
    (evidence / "report.json").write_text(json.dumps(result, indent=2) + "\n")
    print("Native I18n literal and wrapper contracts PASS")


if __name__ == "__main__":
    main()
