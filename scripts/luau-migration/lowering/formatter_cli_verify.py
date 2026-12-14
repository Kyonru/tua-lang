#!/usr/bin/env python3
"""Actual CLI formatter adoption, stock Lua, and stdin controls."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    executable = args.tua.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    project = out / "adopted"
    src = project / "src"
    src.mkdir(parents=True)
    (project / "tua.toml").write_text(
        'language = "luau"\nsource = "src"\nout = "build"\n'
        '[format]\nindent_width = 4\nquote_style = "single"\n'
        'line_ending = "crlf"\nfinal_newline = false\n'
    )
    typed = b'--!strict\nlocal function read<T>(values:{T}):T return values[1] end\nreturn read({"value"})\n'
    definition = b'export type Record = {values:{number}}\nreturn {}\n'
    plain = b'local value=0x1.fp3\nprint(value)\n'
    dialogue = "  @dialogue 1\n  [start]\n  // @id intro\n  : Keep  café  prose (end)\n".encode()
    files = {
        "main.tua": typed,
        "other.luau": typed,
        "contracts.d.luau": definition,
        "host.lua": plain,
        "scene.tdialogue": dialogue,
    }
    for name, data in files.items():
        (src / name).write_bytes(data)

    checks = {}

    def command(name, argv, cwd=project, data=None, success=True):
        result = subprocess.run(
            [executable, *argv], cwd=cwd, input=data, capture_output=True, timeout=90,
        )
        (out / f"{name}.stdout").write_bytes(result.stdout)
        (out / f"{name}.stderr").write_bytes(result.stderr)
        assert (result.returncode == 0) == success, (name, result.stderr, result.stdout)
        checks[name] = {
            "status": result.returncode,
            "stdoutSha256": sha(result.stdout),
            "stderrSha256": sha(result.stderr),
        }
        return result

    check = command("check-before", ["fmt", "--check"], success=False)
    listing = check.stdout + check.stderr
    for name in ("main.tua", "other.luau", "contracts.d.luau", "scene.tdialogue"):
        assert f"would reformat src/{name}".encode() in listing
    assert b"would reformat src/host.lua" not in listing
    assert all((src / name).read_bytes() == data for name, data in files.items())

    command("project-format", ["fmt"])
    expected = (
        "--!strict\r\nlocal function read<T>(values: { T }): T\r\n"
        "    return values[1]\r\nend\r\nreturn read({ 'value' })"
    ).encode()
    assert (src / "main.tua").read_bytes() == expected
    assert (src / "other.luau").read_bytes() == expected
    assert (src / "contracts.d.luau").read_bytes() == (
        b"export type Record = { values: { number } }\r\nreturn {}"
    )
    assert (src / "scene.tdialogue").read_bytes() == (
        "@dialogue 1\r\n[start]\r\n// @id intro\r\n: Keep  café  prose (end)".encode()
    )
    assert (src / "host.lua").read_bytes() == plain
    command("check-after", ["fmt", "--check"])
    snapshot = {path.name: path.read_bytes() for path in src.iterdir()}
    command("format-idempotent", ["fmt"])
    assert all((src / name).read_bytes() == data for name, data in snapshot.items())

    command("plain-explicit", ["fmt", "src/host.lua"])
    plain_expected = b"local value = 0x1.fp3\r\nprint(value)"
    assert (src / "host.lua").read_bytes() == plain_expected
    command("plain-check", ["fmt", "--check", "src/host.lua"])
    plain_stdin = command("plain-stdin", ["fmt", "--stdin-filepath", "src/host.lua"], data=plain)
    assert plain_stdin.stdout == plain_expected
    assert (src / "host.lua").read_bytes() == plain_expected
    command("typed-hex-rejected", ["fmt", "--stdin-filepath", "src/typed.tua"], data=plain, success=False)
    command("plain-typed-rejected", ["fmt", "--stdin-filepath", "src/host.lua"],
            data=b"local items: { number } = {}\n", success=False)

    for suffix in ("tua", "luau"):
        virtual = f"src/unsaved.{suffix}"
        result = command(f"stdin-{suffix}", ["fmt", "--stdin-filepath", virtual], data=typed)
        assert result.stdout == expected and not (project / virtual).exists()
        command(f"stdin-change-{suffix}", ["fmt", "--check", "--stdin-filepath", virtual],
                data=typed, success=False)
        good = command(f"stdin-check-{suffix}", ["fmt", "--check", "--stdin-filepath", virtual],
                       data=expected)
        assert not good.stdout
        bad = command(f"stdin-incomplete-{suffix}", ["fmt", "--stdin-filepath", virtual],
                      data=b"local value: {number} = {\n", success=False)
        assert not bad.stdout and not (project / virtual).exists()
    command("explicit-luau", ["fmt", "--check", "src/other.luau"])
    command("escape", ["fmt", "--stdin-filepath", "../escape.luau"], data=typed, success=False)

    # Real converted M1 slices exercise standard syntax with configured
    # non-default layout too; neither suffix nor file presence controls mode.
    fixtures = Path(__file__).resolve().parent / "fixtures"
    for name in ("compound.tua", "conformance.luau", "comments.luau",
                 "multiple_branches.luau", "provenance.luau", "love_main.luau",
                 "windward_flight.tua", "windward_upgrades.luau"):
        data = (fixtures / name).read_bytes()
        virtual = f"src/{name}"
        result = command(f"corpus-{name}", ["fmt", "--stdin-filepath", virtual], data=data)
        stable = command(f"corpus-check-{name}",
                         ["fmt", "--check", "--stdin-filepath", virtual],
                         data=result.stdout)
        assert not stable.stdout and not (project / virtual).exists()

    custom = out / "custom-extension"
    custom.mkdir()
    (custom / "tua.toml").write_text('language = "luau"\nextension = "script"\nsource = "."\n')
    for suffix in ("tua", "luau", "script"):
        (custom / f"asset.{suffix}").write_bytes(typed)
    command("custom-format", ["fmt"], cwd=custom)
    command("custom-check", ["fmt", "--check"], cwd=custom)
    assert len({(custom / f"asset.{suffix}").read_bytes()
                for suffix in ("tua", "luau", "script")}) == 1

    unadopted = out / "unadopted"
    unadopted.mkdir()
    (unadopted / "tua.toml").write_text('source = "."\n')
    original = b"class Actor { value:number }\n"
    source = unadopted / "actor.tua"
    source.write_bytes(original)
    for result in (
        command("unadopted-tua", ["fmt", "actor.tua"], cwd=unadopted, success=False),
        command("unadopted-luau", ["fmt", "--stdin-filepath", "actor.luau"],
                cwd=unadopted, data=typed, success=False),
    ):
        assert b"TL3001" in result.stderr and not result.stdout
    assert source.read_bytes() == original and not (unadopted / "actor.luau").exists()

    report = {
        "executableSha256": sha(executable.read_bytes()),
        "checks": checks,
        "formatted": {path.name: sha(path.read_bytes()) for path in sorted(src.iterdir())},
    }
    report_path = out / "report.json"
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(f"PASS {len(checks)} CLI formatter checks")
    print(f"Report SHA-256: {sha(report_path.read_bytes())}")


if __name__ == "__main__":
    main()
