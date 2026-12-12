#!/usr/bin/env python3
"""Actual CLI/API parity for inherited diagnostic policy and hard target rules."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "api"))
from verify_adopted import Session  # noqa: E402


CONFIG = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\n'


def run(tua, root, *args, success=True):
    result = subprocess.run([tua, *args], cwd=root, text=True, capture_output=True, timeout=60)
    assert (result.returncode == 0) == success, (args, result.returncode, result.stdout, result.stderr)
    return dict(status=result.returncode, stdout=result.stdout, stderr=result.stderr)


def verify(tua, root, evidence):
    src = root / "src"
    src.mkdir()
    child = src / "child"
    child.mkdir()
    config = root / "tua.toml"
    config.write_text(CONFIG)
    main = src / "main.tua"
    dep = child / "dep.luau"
    root_config = root / ".luaurc"
    root_config.write_text(json.dumps({
        "languageMode": "strict", "globals": ["custom", "math"],
        "lint": {"LocalUnused": True}, "lintErrors": True, "typeErrors": False,
    }))
    (child / ".luaurc").write_text(json.dumps({
        "lint": {"LocalUnused": False}, "lintErrors": False, "typeErrors": True,
    }))
    main.write_text('local unused = 1\nlocal _wrong: number = "bad"\nreturn custom\n')
    dep.write_text('local unused = 1\nlocal _wrong: number = "bad"\nreturn custom\n')
    report = {"inherit": run(tua, root, "check", success=False)}
    stderr = report["inherit"]["stderr"]
    assert "main.tua:1" in stderr and "TL4005" in stderr
    assert "dep.luau:2" in stderr and "TL1100" in stderr
    assert "main.tua:2" not in stderr and "dep.luau:1" not in stderr

    # Allow-listing a known stock API cannot erase its actual precision.
    main.write_text('local _number: number = math.floor("bad")\nreturn custom\n')
    root_config.write_text(json.dumps({"globals": ["custom", "math"]}))
    dep.write_text("return 3\n")
    report["knownGlobal"] = run(tua, root, "check", success=False)
    assert "main.tua" in report["knownGlobal"]["stderr"] and "TL1100" in report["knownGlobal"]["stderr"]

    # An actual inline comment can suppress ordinary diagnostics. The same
    # apparent directive inside a string or block comment cannot suppress.
    main.write_text('local _number: number = "bad" -- tua-ignore-line TL1100\nreturn 1\n')
    report["ordinaryIgnore"] = run(tua, root, "check")
    main.write_text('local _number: number = [[bad -- tua-ignore-line TL1100]]\nreturn 1\n')
    report["fakeIgnore"] = run(tua, root, "check", success=False)
    main.write_text('--[=[\n-- tua-ignore-file TL1100\n]=]\nlocal _number: number = "bad"\nreturn 1\n')
    report["blockIgnore"] = run(tua, root, "check", success=False)
    main.write_text('local _number: number = "bad"\nreturn 1\n')
    config.write_text(CONFIG + '\n[diagnostics.severity]\nTL1100 = "allow"\n')
    report["ordinarySeverity"] = run(tua, root, "check")

    # A real Luau lint is available separately from type checking, with
    # upstream header directives and the same rule code in all consumers.
    config.write_text(CONFIG)
    root_config.write_text('{"lint":{"LocalUnused":true}}')
    main.write_text('local unused = 1\nreturn 1\n')
    report["warn"] = run(tua, root, "check")
    assert "TL4005" in report["warn"]["stdout"]
    report["denyWarn"] = run(tua, root, "check", "--deny-warnings", success=False)
    report["lint"] = run(tua, root, "lint", success=False)
    main.write_text('--!nolint LocalUnused\nlocal unused = 1\nreturn 1\n')
    report["nolint"] = run(tua, root, "lint")
    root_config.write_text('{}')
    main.write_text('local _number: number = "bad"\nreturn 1\n')
    report["lintVsCheck"] = run(tua, root, "lint")

    # Actual project-wide stock binding identity matters for lowering,
    # even when the write is in a separate entry and current mode nocheck.
    config.write_text(CONFIG + '\n[diagnostics.severity]\nTL2010 = "allow"\nTL0001 = "allow"\n')
    main.write_text('-- tua-ignore-file TL2010\n--!nocheck\nreturn 5 // 2\n')
    dep.write_text('--!nocheck\nlocal library = math\nlibrary.floor = function(value)\n  return value\nend\nreturn {}\n')
    report["crossModuleTarget"] = run(tua, root, "check", success=False)
    assert "TL2010" in report["crossModuleTarget"]["stderr"]
    report["hardBuild"] = run(tua, root, "build", "--emit-on-error", "--no-cache", success=False)
    assert not (root / "build/main.lua").exists()

    api = Session(tua, root, "api", evidence)
    try:
        api.result("tua.api/initialize", {"capabilities": {"sourceContext": False}})
        diagnostics = api.result("tua.api/diagnostics", {"path": "src/main.tua"})["diagnostics"]
        assert any(item.get("code") == "TL2010" for item in diagnostics), diagnostics
        api.result("tua.api/setOverlay", {"path": "src/child/dep.luau", "source": "return {}\n"})
        restored = api.result("tua.api/diagnostics", {"path": "src/main.tua"})["diagnostics"]
        assert not any(item.get("code") == "TL2010" for item in restored), restored
        api.result("tua.api/clearOverlay", {"path": "src/child/dep.luau"})
        diagnostics_again = api.result("tua.api/diagnostics", {"path": "src/main.tua"})["diagnostics"]
        assert diagnostics_again == diagnostics
        report["api"] = [diagnostics, restored, diagnostics_again]
        api.close()
    except BaseException:
        api.abort()
        raise

    # Shadowing/reassignment of an unrelated member does not invalidate
    # math.floor. A whole-table write or a direct floor edit does.
    dep.write_text('--!nocheck\nlocal math = { floor = function(value) return value end }\nreturn math\n')
    main.write_text('--!nocheck\nreturn 5 // 2\n')
    report["shadow"] = run(tua, root, "check")
    dep.write_text('--!nocheck\nmath.ceil = function(value)\n  return value\nend\nreturn {}\n')
    report["otherMember"] = run(tua, root, "check")
    main.write_text('-- tua-ignore-file TL0001\n--!nocheck\nlocal =\n')
    report["hardSyntax"] = run(tua, root, "build", "--emit-on-error", "--no-cache", success=False)
    assert "TL0001" in report["hardSyntax"]["stderr"]
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="adopted-policy-", dir=args.out) as tmp:
        report = verify(args.tua.resolve(), Path(tmp).resolve(), args.out)
    path = args.out / "policy.json"
    path.write_text(json.dumps(report, indent=2) + "\n")
    print(f"PASS {path} SHA256={hashlib.sha256(path.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    main()
