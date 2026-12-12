#!/usr/bin/env python3
"""Exercise adopted packaging, traceback, watch/dev and test tooling on stock hosts."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import zipfile


MAIN = """--!strict
local Values = require("./values")
local Plain = require("./plain")

function love.load()
  local data = love.filesystem.read("asset.txt")
  assert(data == "asset-ok")
  local point = vec2(3, 4)
  assert(point.x + Values.double(2) + Plain.value == 9)
  print("adopted-package-ok")
  love.event.quit()
end
"""
CONF = """--!strict
function love.conf(t)
  t.window = false
  t.modules.audio = false
end
"""
VALUES = """--!strict
local function double(value: number): number
  return value * 2
end
return { double = double }
"""
SPEC = """--!strict
local Values = require("values")

describe("typed suite", function()
  context("nested", function()
    it("doubles", function()
      assert.equals(6, Values.double(3))
    end)
    pending("later")
  end)
end)
"""


def run(argv, cwd, success=True, **kwargs):
    result = subprocess.run([str(x) for x in argv], cwd=cwd, text=True,
                            capture_output=True, timeout=60, **kwargs)
    assert (result.returncode == 0) == success, (argv, result.returncode, result.stdout, result.stderr)
    return dict(status=result.returncode, stdout=result.stdout, stderr=result.stderr)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def setup(root, inplace):
    root.mkdir()
    src = root / "src"
    src.mkdir()
    (root / "tests").mkdir()
    (root / "tua.toml").write_text(
        'language = "luau"\nsource = "src"\n'
        f'out = "{"src" if inplace else "build"}"\n'
        'target = "love11-luajit"\nemit_maps = true\n\n[test]\nsource = "tests"\n')
    (root / ".luaurc").write_text('{"languageMode":"strict"}\n')
    (src / "main.luau").write_text(MAIN)
    (src / "conf.tua").write_text(CONF)
    (src / "values.tua").write_text(VALUES)
    (src / "plain.lua").write_text("return { value = 2 }\n")
    (src / "types.d.luau").write_text("export type Record = { score: number }\nreturn {}\n")
    (src / "asset.txt").write_text("asset-ok")
    (root / "tests/values_spec.luau").write_text(SPEC)
    (root / "tests/plain_spec.tua").write_text(
        'it("plain value", function()\n  assert.equals(2, require("plain").value)\nend)\n')
    return src, src if inplace else root / "build"


def wait_for(predicate, process, output, timeout=25):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        if process.poll() is not None:
            break
        time.sleep(0.05)
    raise AssertionError(f"watch/dev did not settle: {output.read_text()}")


def verify_watch(tua, root, src, out, dev):
    env = dict(os.environ, TUA_INTERNAL_WATCH_FORCE_POLL="1",
               TUA_INTERNAL_WATCH_POLL_MS="40", TUA_INTERNAL_WATCH_DEBOUNCE_MS="40",
               TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS="5")
    orphan = src / "orphan.luau"
    orphan.write_text("return 1\n")
    log = root / ".tua" / ("dev.log" if dev else "watch.log")
    log.parent.mkdir(exist_ok=True)
    with log.open("w") as output:
        process = subprocess.Popen(
            [str(tua), "dev", "--no-launch"] if dev else [str(tua), "watch"],
            cwd=root, env=env, stdout=output, stderr=subprocess.STDOUT, text=True)
        try:
            marker = "dev: ready" if dev else "initial build:"
            wait_for(lambda: marker in log.read_text(), process, log)
            main_output = out / "main.lua"
            original = main_output.read_bytes()
            assert (out / "orphan.lua").is_file()
            if dev:
                assert (out / ".tuahotreload").exists()
                assert b'tuahotreload' in original
            # An invalid revision must leave all previous good Lua intact.
            (src / "main.luau").write_text("--!nocheck\nreturn 1 // 0\n")
            wait_for(lambda: "emitted with errors" in log.read_text(), process, log)
            assert main_output.read_bytes() == original
            # Valid edit, then deletion of an independent authored module.
            (src / "main.luau").write_text(MAIN.replace("adopted-package-ok", "adopted-watch-ok"))
            wait_for(lambda: b"adopted-watch-ok" in main_output.read_bytes(), process, log)
            (src / "values.tua").write_text(VALUES.replace("value * 2", "value + value"))
            orphan.unlink()
            wait_for(lambda: b"value + value" in (out / "values.lua").read_bytes()
                     and not (out / "orphan.lua").exists(), process, log)
            # Ancestor .luaurc edits update the retained upstream context.
            checkmode = src / "checkmode.luau"
            checkmode.write_text('local _value: number = "bad"\nreturn 0\n')
            (root / ".luaurc").write_text('{"languageMode":"nocheck"}\n')
            wait_for(lambda: (out / "checkmode.lua").exists(), process, log)
            previous = (out / "checkmode.lua").read_bytes()
            (root / ".luaurc").write_text('{"languageMode":"strict"}\n')
            process.wait(timeout=25)
            assert process.returncode == 0, log.read_text()
            assert b"value + value" in (out / "values.lua").read_bytes()
            assert (out / "checkmode.lua").read_bytes() == previous
            assert "checkmode.luau" in log.read_text() and "TL1100" in log.read_text()
            checkmode.unlink()
            if dev:
                assert "sent reload" in log.read_text()
                assert b'tuahotreload' in main_output.read_bytes()
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=5)
    return log.read_text()


def verify(tua, love, root, inplace, coverage):
    src, out = setup(root, inplace)
    report = {}
    report["format"] = run([tua, "fmt"], root)
    report["formatCheck"] = run([tua, "fmt", "--check"], root)
    report["check"] = run([tua, "check"], root)
    report["list"] = run([tua, "test", "--list"], root)
    discovery = json.loads(report["list"]["stdout"])
    assert "typed suite nested doubles" in json.dumps(discovery)
    assert "typed suite nested later" in json.dumps(discovery)
    assert "plain value" in json.dumps(discovery)
    assert not out.joinpath("main.lua").exists()
    report["build"] = run([tua, "build", "--no-cache"], root)
    assert not (out / "__tua_tests__").exists()
    report["test"] = run([tua, "test", "--report", "test-results.json"], root)
    tests = json.loads((root / "test-results.json").read_text())
    assert tests["completed"] and tests["success"], tests
    report["testReport"] = tests
    leak = src / "not_test.tua"
    leak.write_text('describe("not a spec", function() end)\n')
    report["testScope"] = run([tua, "check"], root, False)
    assert "not_test.tua" in report["testScope"]["stderr"]
    leak.unlink()
    if coverage:
        report["coverage"] = run([tua, "test", "--coverage", "coverage.json"], root)
        data = json.loads((root / "coverage.json").read_text())
        assert data["completed"] and any("values.tua" in f["path"] and f["covered"] > 0 for f in data["files"]), data
        report["coverageReport"] = data
    report["package"] = run([tua, "package", "--name", "adopted"], root)
    archive = root / "dist/adopted.love"
    with zipfile.ZipFile(archive) as game:
        members = sorted(name for name in game.namelist() if not name.endswith("/"))
        assert members == ["asset.txt", "brinevector.lua", "conf.lua", "main.lua", "plain.lua", "values.lua"], members
        assert game.read("asset.txt") == b"asset-ok"
        assert game.read("plain.lua") == (src / "plain.lua").read_bytes()
    report["archive"] = {"members": members, "sha256": digest(archive)}
    report["love"] = run([love, archive], root)
    assert "adopted-package-ok" in report["love"]["stdout"]
    report["packageRepeat"] = run([tua, "package", "--name", "adopted"], root)
    assert digest(archive) == report["archive"]["sha256"]
    # The normal command maps a generated runtime frame to authored .luau.
    text = (out / "main.lua").read_text()
    line = next(i for i, value in enumerate(text.splitlines(), 1) if "adopted-package-ok" in value)
    report["traceback"] = run([tua, "traceback", "--maps", str(out)], root,
                              input=f"main.lua:{line}: example\n")
    assert "main.luau:" in report["traceback"]["stdout"]
    report["watch"] = verify_watch(tua, root, src, out, False)
    (src / "main.luau").write_text(MAIN)
    report["dev"] = verify_watch(tua, root, src, out, True)
    # Packaging after dev strips instrumentation and retains authored assets.
    report["postDevPackage"] = run([tua, "package", "--name", "adopted"], root)
    with zipfile.ZipFile(archive) as game:
        assert "tuahotreload.lua" not in game.namelist()
        assert b"tuahotreload" not in game.read("main.lua")
        assert game.read("asset.txt") == b"asset-ok"
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--love", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--coverage", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    report = {}
    with tempfile.TemporaryDirectory(prefix="adopted-tooling-", dir=args.out) as tmp:
        for inplace in [False, True]:
            label = "inPlace" if inplace else "separate"
            report[label] = verify(args.tua.resolve(), args.love.resolve(),
                                   Path(tmp).resolve() / label, inplace, args.coverage)
    path = args.out / "project-tooling.json"
    path.write_text(json.dumps(report, indent=2) + "\n")
    print(f"PASS {path} SHA256={digest(path)}")


if __name__ == "__main__":
    main()
