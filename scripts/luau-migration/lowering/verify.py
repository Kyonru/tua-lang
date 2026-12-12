#!/usr/bin/env python3
"""Run the isolated M1 lowerer/formatter evidence, not a production compiler."""

import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = HERE / "fixtures"
BASELINE = "5938117f43834a2d7b745471a11bf7281868ee33"


def command(args, cwd, log, expected=0, stdin=None, timeout=300):
    result = subprocess.run(
        [str(arg) for arg in args],
        cwd=cwd,
        input=stdin,
        capture_output=True,
        timeout=timeout,
    )
    log.write_bytes(result.stdout)
    log.with_suffix(log.suffix + ".stderr").write_bytes(result.stderr)
    if result.returncode != expected:
        raise RuntimeError(f"{args}: exit {result.returncode}, expected {expected}; see {log}")
    return result.stdout


def require_contains(data, needle):
    if needle.encode() not in data:
        raise RuntimeError(f"expected output marker {needle!r}")


def run(args):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    command(
        ["cargo", "run", "--release", "--locked", "--offline", "--", out],
        HERE,
        out / "probe.log",
    )
    for name in ["conformance", "multiple_branches", "provenance"]:
        upstream = command(
            [args.luau, FIXTURES / f"{name}.luau"], HERE, out / f"{name}.luau.log"
        )
        if name == "conformance":
            require_contains(upstream, "conformance passed")

    for runtime_name, runtime in [("luajit", args.luajit), ("lua51", args.lua51)]:
        for source_name in ["conformance.lua", "conformance.readable.lua"]:
            result = command(
                [runtime, out / source_name],
                out,
                out / f"{source_name}.{runtime_name}.log",
            )
            require_contains(result, "conformance passed")
        command(
            [runtime, FIXTURES / "provenance.expected.lua"],
            out,
            out / f"provenance.{runtime_name}.log",
        )
        # These are deliberately unqualified transformations at the pinned
        # dependency revision; acceptance means reproducing the limitation.
        command(
            [runtime, out / "multiple_branches.lua"],
            out,
            out / f"multiple_branches.{runtime_name}.log",
            expected=1,
        )
        command(
            [runtime, out / "unsupported-generalized-iteration.lua"],
            out,
            out / f"generalized.{runtime_name}.log",
            expected=1,
        )

    # Verify the baseline-compatible authored fixtures using the frozen
    # project formatter, separately from the plain Lua runtime harness. The
    # standard Luau sources use the upstream candidate's equality and
    # idempotence checks in the Rust probe: legacy Tua cannot parse all of them.
    formatting = out / "baseline-format"
    shutil.copytree(FIXTURES / "type_imports" / "legacy", formatting)
    shutil.copyfile(FIXTURES / "windward_check.lua", formatting / "windward_check.lua")
    for kind, files in [
        ("typed", sorted(formatting.glob("*.tua"))),
        ("lua", [formatting / "windward_check.lua"]),
    ]:
        original = {file: file.read_bytes() for file in files}
        command([args.legacy, "fmt", *files], formatting, out / f"format-{kind}.log")
        assert all(file.read_bytes() == data for file, data in original.items())
        command(
            [args.legacy, "fmt", "--check", *files],
            formatting,
            out / f"format-{kind}-check.log",
        )

    formatter = (FIXTURES / "formatter.lua").read_bytes()
    legacy_layout = command(
        [args.legacy, "fmt", "--stdin-filepath", "fixture.lua"],
        out,
        out / "formatter.legacy.lua",
        stdin=formatter,
    )
    require_contains(legacy_layout, "-- key note")
    assert b"-- key note" not in (out / "formatter.upstream.lua").read_bytes()
    require_contains(
        command(
            [args.legacy, "fmt", "--stdin-filepath", "fixture.lua"],
            out,
            out / "formatter.hex.legacy.lua",
            stdin=b"local value=0x1.fp3\nreturn value\n",
        ),
        "0x1.fp3",
    )
    require_contains((out / "probe.log").read_bytes(), "LuaJIT hex fraction format error")

    for generator in ["retain_lines", "readable"]:
        lowered = (out / f"comments.{generator}.lua").read_text()
        if generator == "retain_lines":
            assert "-- Comment on erased syntax." in lowered
        else:
            assert "-- Comment on erased syntax." not in lowered

    legacy = out / "windward-legacy"
    legacy.mkdir()
    source = legacy / "src"
    source.mkdir()
    for module in ["flight", "upgrades"]:
        authored = subprocess.run(
            [
                "git",
                "show",
                f"{BASELINE}:examples/scene3d-windward-run/src/{module}.tua",
            ],
            cwd=ROOT,
            capture_output=True,
            check=True,
            timeout=30,
        ).stdout
        (source / f"{module}.tua").write_bytes(authored)
    (legacy / "tua.toml").write_text(
        'source = "src"\nout = "build"\ntarget = "love11-luajit"\nmain = "main.tua"\n'
    )
    (source / "main.tua").write_text('return require("upgrades")\n')
    command([args.legacy, "build", "--no-cache"], legacy, out / "windward-legacy-build.log")

    windward = out / "windward"
    windward.mkdir()
    for module in ["flight", "upgrades"]:
        shutil.copyfile(out / f"windward_{module}.lua", windward / f"{module}.lua")

    reference = command(
        [args.luajit, FIXTURES / "windward_check.lua"],
        legacy / "build",
        out / "windward-legacy.trace",
    )
    candidate = command(
        [args.luajit, FIXTURES / "windward_check.lua"],
        windward,
        out / "windward-candidate.trace",
    )
    assert reference == candidate
    require_contains(candidate, "Windward draft/flight slice passed")
    print(f"Identical Windward trace SHA-256 {hashlib.sha256(candidate).hexdigest()}")


    # Separate explicit side-effect and declaration-only controls. The legacy
    # compiler emits no contracts.lua. The Luau conversion uses ordinary local
    # aliases and emits neither a stub nor a load of the declaration.
    type_legacy = out / "type-legacy"
    type_legacy.mkdir()
    shutil.copytree(FIXTURES / "type_imports" / "legacy", type_legacy / "src")
    shutil.copyfile(legacy / "tua.toml", type_legacy / "tua.toml")
    command(
        [args.legacy, "build", "--no-cache"],
        type_legacy,
        out / "type-legacy-build.log",
    )
    assert not (type_legacy / "build" / "contracts.lua").exists()
    type_candidate = out / "type-candidate"
    type_candidate.mkdir()
    for module in ["main", "effects"]:
        shutil.copyfile(out / f"type_import_{module}.lua", type_candidate / f"{module}.lua")
    type_reference = command(
        [args.luajit, "main.lua"], type_legacy / "build", out / "type-legacy.trace"
    )
    type_result = command(
        [args.luajit, "main.lua"], type_candidate, out / "type-candidate.trace"
    )
    assert type_reference == type_result == b"draft\t2\neffect ran\ntype import absence passed\n"
    print("Declaration-only and side-effect type-import absence passed")

    if args.love:
        game = out / "game"
        game.mkdir()
        shutil.copyfile(out / "compound.lua", game / "compound.lua")
        shutil.copyfile(out / "love_main.lua", game / "main.lua")
        for module in ["flight", "upgrades"]:
            shutil.copyfile(windward / f"{module}.lua", game / f"{module}.lua")
        result = command([args.love, game], out, out / "love.log", timeout=30)
        require_contains(result, "LOVE lowered fixture passed")
    else:
        print("Native LÖVE gate not run: pass --love with a graphical host.")

    print(f"Probe finished. Evidence (including known negative cases): {out}")


def executable(arg):
    resolved = shutil.which(arg)
    if not resolved:
        raise argparse.ArgumentTypeError(f"executable unavailable: {arg}")
    return Path(resolved).resolve()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--luau", type=executable, required=True)
    parser.add_argument("--luajit", type=executable, required=True)
    parser.add_argument("--lua51", type=executable, required=True)
    parser.add_argument("--legacy", type=executable, required=True)
    parser.add_argument("--love", type=executable)
    try:
        run(parser.parse_args())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
