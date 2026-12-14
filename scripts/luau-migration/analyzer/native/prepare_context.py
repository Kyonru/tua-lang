"""Materialize only the two pinned early-context patch files.

No Git checkout or upstream source files are mutated. A strict, bounded
unified-diff reader avoids requiring a Unix patch executable on Windows.
Only the exact reviewed patch and source hash are accepted.
"""
import hashlib
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-context.patch"
PATCH_SHA256 = "734756358f2eea5f780df3c41628fe7235d040465d0b685739975dd244271c2c"
SOLVER = "Analysis/src/ConstraintSolver.cpp"
HEADER = "Analysis/include/Luau/MagicFunctionExpectedArguments.h"
SOLVER_SHA256 = "c6b70dc949e2172b27724f04c5d9c5df3d5d1e6c4f5c442e970260ef64167fbe"
PATCHED_SHA256 = "67bf09bf3c4bf408c17f66b1d30b5e64c57654a3a860e27d217951ae462e25da"


def digest(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def prepare(luau: Path, output: Path):
    # Normalize a platform's checked-out patch line endings, but verify the
    # original archive bytes and produced source files with no normalization.
    patch = PATCH.read_text(encoding="utf-8").encode("utf-8")
    if digest(patch) != PATCH_SHA256:
        raise ValueError("Reviewed contextual hook patch digest differs")
    original = (luau / SOLVER).read_bytes()
    if digest(original) != SOLVER_SHA256:
        raise ValueError("Pinned ConstraintSolver source digest differs")

    lines = patch.decode("utf-8").splitlines(keepends=True)
    allowed = {
        ("a/" + SOLVER, "b/" + SOLVER): original.decode("utf-8"),
        ("/dev/null", "b/" + HEADER): "",
    }
    files = {}
    index = 0
    while index < len(lines):
        if not lines[index].startswith("--- ") or not lines[index + 1].startswith("+++ "):
            raise ValueError("Unexpected patch file header")
        pair = (lines[index][4:].strip(), lines[index + 1][4:].strip())
        if pair not in allowed:
            raise ValueError("Unexpected upstream patch target")
        path = pair[1][2:]
        if path in files:
            raise ValueError("Duplicate patch target")
        source = allowed[pair].splitlines(keepends=True)
        index += 2
        cursor = 0
        output_lines = []
        while index < len(lines) and lines[index].startswith("@@ "):
            match = re.fullmatch(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@.*\n", lines[index])
            if not match:
                raise ValueError("Malformed contextual hook hunk")
            old_start, old_count, new_start, new_count = (
                int(match[1]), int(match[2] or 1), int(match[3]), int(match[4] or 1)
            )
            old_at = old_start if old_count == 0 else old_start - 1
            if old_at < cursor or old_at > len(source):
                raise ValueError("Unexpected old hunk offset")
            output_lines.extend(source[cursor:old_at])
            cursor = old_at
            if len(output_lines) != (new_start if new_count == 0 else new_start - 1):
                raise ValueError("Unexpected new hunk offset")
            index += 1
            consumed = emitted = 0
            while index < len(lines) and not lines[index].startswith(("@@ ", "--- ")):
                line = lines[index]
                if line[0] in " -":
                    if cursor >= len(source) or source[cursor] != line[1:]:
                        raise ValueError("Exact upstream patch context differs")
                    cursor += 1
                    consumed += 1
                if line[0] in " +":
                    output_lines.append(line[1:])
                    emitted += 1
                if line[0] not in " +-":
                    raise ValueError("Unexpected patch line")
                index += 1
            if (consumed, emitted) != (old_count, new_count):
                raise ValueError("Patch hunk length differs")
        output_lines.extend(source[cursor:])
        files[path] = "".join(output_lines).encode("utf-8")
    if set(files) != {SOLVER, HEADER} or digest(files[SOLVER]) != PATCHED_SHA256:
        raise ValueError("Prepared contextual solver digest differs")
    for path, value in files.items():
        target = output / path
        target.parent.mkdir(parents=True, exist_ok=True)
        # Preserve incremental build timestamps for identical generated files.
        if not target.is_file() or target.read_bytes() != value:
            target.write_bytes(value)
    return output
