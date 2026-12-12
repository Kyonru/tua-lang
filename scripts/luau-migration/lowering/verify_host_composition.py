#!/usr/bin/env python3
"""Run the exact composed fixture bytes (asserted by core) on Lua hosts."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
FIXTURE = HERE / "fixtures/native-host-composition-plan.json"
EXPECTED = "canonical require identities and evaluation order preserved\n"
HARNESS = """local calls = { a = 0, b = 0, key = 0 }
package.preload["pkg.a"] = function()
  calls.a = calls.a + 1
  return 7
end
package.preload["pkg.b"] = function()
  calls.b = calls.b + 1
  return 9
end
package.preload["pkg.key"] = function()
  calls.key = calls.key + 1
  return "key"
end
local choice, value = assert(loadfile(arg[1]))()
assert(choice == 7 and value == 6)
assert(calls.a == 1 and calls.b == 0 and calls.key == 1)
print("canonical require identities and evaluation order preserved")
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lua51", type=Path, required=True)
    parser.add_argument("--luajit", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    fixture = json.loads(FIXTURE.read_text())
    code = args.out / "composed.lua"
    harness = args.out / "verify.lua"
    code.write_text(fixture["expected"])
    harness.write_text(HARNESS)
    report = {
        "fixtureSha256": hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
        "emittedSha256": hashlib.sha256(code.read_bytes()).hexdigest(),
        "hosts": {},
    }
    for name, binary in [("lua51", args.lua51), ("luajit", args.luajit)]:
        result = subprocess.run(
            [str(binary.resolve()), str(harness), str(code)],
            capture_output=True, text=True, timeout=10, check=True,
        )
        assert result.stdout == EXPECTED, result.stdout
        assert not result.stderr, result.stderr
        (args.out / f"{name}.log").write_text(result.stdout)
        report["hosts"][name] = {
            "binary": str(binary.resolve()),
            "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "stdout": result.stdout,
        }
    (args.out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(EXPECTED, end="")


if __name__ == "__main__":
    main()
