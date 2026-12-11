#!/usr/bin/env python3
"""Check erased borrowed views on actual adopted CLI and stock Lua hosts."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--lua51", type=Path, required=True)
    parser.add_argument("--luajit", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    output = args.evidence.resolve()
    output.mkdir(parents=True, exist_ok=True)
    tua = args.tua.resolve()
    report = []

    def run(command, cwd, log):
        result = subprocess.run([str(item) for item in command], cwd=cwd,
                                text=True, capture_output=True, timeout=60)
        log.write_text(result.stdout + result.stderr)
        assert result.returncode == 0, log.read_text()

    for target, runtime in (("lua51", args.lua51.resolve()),
                            ("luajit", args.luajit.resolve())):
        for fixture in ("generic-wrapper", "generic-wrapper-import", "owner-write", "library", "library-shadow"):
            project = output / target / fixture
            source = project / "src" / "main.luau"
            source.parent.mkdir(parents=True, exist_ok=True)
            (project / "tua.toml").write_text(
                'language = "luau"\nsource = "src"\nout = "build"\n'
                f'main = "main.luau"\ntarget = "{target}"\n')
            text = (HERE / "fixtures" / (fixture + ".luau")).read_text()
            if target == "lua51":
                # Actual PUC5.1 lacks table.move. Keep the other precise
                # reader controls and do not add an emulation.
                text = text.replace(
                    "local result = table.move(view, 1, 2, 1, destination)\n",
                    "local result = destination\n")
                text = text.replace(
                    "local copied = table.move(numbers, 1, 2, 1, { 0 })\n",
                    "local copied = { 1, 2 }\n")
            source.write_text(text)
            if fixture == "generic-wrapper-import":
                (source.parent / "generic-wrapper-factory.luau").write_bytes(
                    (HERE / "fixtures" / "generic-wrapper-factory.luau").read_bytes())
            run([tua, "fmt"], project, project / "fmt.log")
            run([tua, "fmt", "--check"], project, project / "fmt-check.log")
            run([tua, "check"], project, project / "check.log")
            run([tua, "build"], project, project / "build.log")
            emitted = project / "build" / "main.lua"
            lua = emitted.read_text()
            assert "Readonly" not in lua and "table.freeze" not in lua, lua
            run([runtime, emitted], project / "build", project / "runtime.log")
            report.append({"target": target, "fixture": fixture,
                           "sourceSha256": hashlib.sha256(source.read_bytes()).hexdigest(),
                           "emittedSha256": hashlib.sha256(emitted.read_bytes()).hexdigest()})
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Actual adopted CLI and stock PUC5.1/LuaJIT borrowed identity and readers PASS")


if __name__ == "__main__":
    main()
