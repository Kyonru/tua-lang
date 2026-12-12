#!/usr/bin/env python3
"""Actual shared Luau nested-call formatting stability on CLI paths/stdin."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


SOURCE = b'''local context = Dialogue.context({
  facts = Save.shape(Save.record({ nickname = Save.optional(Save.string()), player = Save.record({ coins = Save.number(0) })})),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
'''


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--fixture", type=Path, help="Optional full previously failing authored source")
    args = parser.parse_args()
    tua, out = args.tua.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    root = out / "project"
    src = root / "src"
    src.mkdir(parents=True)
    (root / "tua.toml").write_text('language = "luau"\nsource = "src"\nout = "build"\n')
    variants = {"nested.tua": SOURCE, "commented.luau": SOURCE.replace(b"nickname =", b"-- authored comment\n nickname ="),
        "crlf.tua": SOURCE.replace(b"\n", b"\r\n")}
    if args.fixture:
        variants["full.luau"] = args.fixture.read_bytes()
    for name, source in variants.items():
        (src / name).write_bytes(source)
    report = {"executable": sha(tua.read_bytes()), "checks": {}}
    def run(label, arguments, data=None):
        result = subprocess.run([str(tua), *arguments], cwd=root, input=data, capture_output=True, timeout=90)
        assert result.returncode == 0, result
        report["checks"][label] = {"stdout": sha(result.stdout), "stderr": result.stderr.decode()}
        return result.stdout
    run("first", ["fmt"])
    first = {path.name: path.read_bytes() for path in src.iterdir()}
    assert b"facts = Save.shape(Save.record({\n" in first["nested.tua"]
    assert first["commented.luau"].count(b"-- authored comment") == 1
    run("check", ["fmt", "--check"])
    run("second", ["fmt"])
    assert first == {path.name: path.read_bytes() for path in src.iterdir()}
    for name, source in variants.items():
        # Stdin receives an independent virtual filename; no temp script is
        # created by the formatter and no output is written on --check.
        virtual = f"src/virtual-{name}"
        formatted = run(f"stdin-{name}", ["fmt", "--stdin-filepath", virtual], source)
        assert formatted == first[name] and not (root / virtual).exists()
        assert not run(f"stdin-check-{name}", ["fmt", "--check", "--stdin-filepath", virtual], formatted)
    report["formatted"] = {name: sha(data) for name, data in first.items()}
    result = out / "report.json"
    result.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print("PASS actual nested call shared formatter idempotence:", sha(result.read_bytes()))


if __name__ == "__main__":
    main()
