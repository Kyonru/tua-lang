"""Materialize the pinned trusted ordered-argument extension after M1 context.

No upstream files or Git history are mutated. The original contextual patch
remains independently reproducible. Keep the intermediate context directory
separate from the ordered output to avoid rewriting identical build inputs.
"""

import argparse
from pathlib import Path
import re

from prepare_context import PATCHED_SHA256, digest

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-ordered.patch"
PATCH_SHA256 = "8f02639a2f8335a5003f1d42f896f2c96df82eea41afc0eb1802fe0db528ddb6"
SOLVER = "Analysis/src/ConstraintSolver.cpp"
HEADER = "Analysis/include/Luau/MagicFunctionOrderedArguments.h"
CONTEXT_HEADER = "Analysis/include/Luau/MagicFunctionExpectedArguments.h"
CONTEXT_HEADER_SHA256 = "4440d2c85183a63a17ec202d79df48ccb1571e0187495d3d324195fcd93eb9b6"
ORDERED_SOLVER_SHA256 = "f1d4ebbb98a21719b7ce5d312906b3db79ef5d68d1da77ebfed53fcd5e4fe834"
ORDERED_HEADER_SHA256 = "2b7f48bbd3fb4a1b55ce3e1d78d811a12a7ce24bde0e7ab90afb01685185868a"


def apply_exact_patch(patch: bytes, allowed: dict[tuple[str, str], str]) -> dict[str, bytes]:
    lines = patch.decode("utf-8").splitlines(keepends=True)
    outputs = {}
    index = 0
    while index < len(lines):
        if index + 1 >= len(lines) or not lines[index].startswith("--- ") or not lines[index + 1].startswith("+++ "):
            raise ValueError("Malformed ordered-argument patch target header")
        pair = (lines[index][4:].strip(), lines[index + 1][4:].strip())
        if pair not in allowed:
            raise ValueError("Unexpected ordered-argument patch target")
        path = pair[1][2:]
        if path in outputs:
            raise ValueError("Duplicate ordered-argument patch target")
        source = allowed[pair].splitlines(keepends=True)
        index += 2
        cursor = 0
        result = []
        while index < len(lines) and lines[index].startswith("@@ "):
            hunk = re.fullmatch(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@.*\n", lines[index])
            if not hunk:
                raise ValueError("Malformed ordered-argument patch hunk")
            old_start, old_count, new_start, new_count = (
                int(hunk[1]), int(hunk[2] or 1), int(hunk[3]), int(hunk[4] or 1)
            )
            old_at = old_start if old_count == 0 else old_start - 1
            if old_at < cursor or old_at > len(source):
                raise ValueError("Invalid ordered-argument hunk offset")
            result.extend(source[cursor:old_at])
            cursor = old_at
            if len(result) != (new_start if new_count == 0 else new_start - 1):
                raise ValueError("Unexpected ordered-argument output offset")
            index += 1
            consumed = emitted = 0
            while index < len(lines) and not lines[index].startswith(("@@ ", "--- ")):
                line = lines[index]
                if line[0] in " -":
                    if cursor >= len(source) or source[cursor] != line[1:]:
                        raise ValueError("Exact ordered-argument patch context differs")
                    cursor += 1
                    consumed += 1
                if line[0] in " +":
                    result.append(line[1:])
                    emitted += 1
                if line[0] not in " +-":
                    raise ValueError("Invalid ordered-argument hunk line")
                index += 1
            if (consumed, emitted) != (old_count, new_count):
                raise ValueError("Incorrect ordered-argument patch hunk size")
        result.extend(source[cursor:])
        outputs[path] = "".join(result).encode("utf-8")
    return outputs


def prepare_ordered(context: Path, output: Path) -> Path:
    if context.resolve() == output.resolve():
        raise ValueError("Keep the qualified contextual input separate from the ordered output")
    patch = PATCH.read_text(encoding="utf-8").encode("utf-8")
    solver = context.joinpath(SOLVER).read_bytes()
    context_header = context.joinpath(CONTEXT_HEADER).read_bytes()
    if (
        digest(patch) != PATCH_SHA256
        or digest(solver) != PATCHED_SHA256
        or digest(context_header) != CONTEXT_HEADER_SHA256
    ):
        raise ValueError("Pinned trusted ordered-argument inputs differ")

    allowed = {
        ("a/" + SOLVER, "b/" + SOLVER): solver.decode("utf-8"),
        ("/dev/null", "b/" + HEADER): "",
    }
    outputs = apply_exact_patch(patch, allowed)
    if (
        set(outputs) != {SOLVER, HEADER}
        or digest(outputs[SOLVER]) != ORDERED_SOLVER_SHA256
        or digest(outputs[HEADER]) != ORDERED_HEADER_SHA256
    ):
        raise ValueError("Prepared ordered-argument output differs")
    outputs[CONTEXT_HEADER] = context_header
    for path, contents in outputs.items():
        target = output / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.is_file() or target.read_bytes() != contents:
            target.write_bytes(contents)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--context", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_ordered(args.context, args.output))
