"""Materialize the exact extension to function-statement context.

Only the existing trusted optional callback marker is used; unmarked
function declarations retain upstream behavior. The qualified property
assignment stage remains separately reproducible.
"""
import argparse
from pathlib import Path

from prepare_context import digest
from prepare_ordered import CONTEXT_HEADER, CONTEXT_HEADER_SHA256, HEADER, SOLVER, apply_exact_patch
from prepare_required_operands import HEADER_SHA256
from prepare_contextual_assignment import (
    ASSIGNMENT_HEADER, ASSIGNMENT_HEADER_SHA256, SOLVER_SHA256 as ASSIGNMENT_SOLVER_SHA256,
)

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-contextual-function-declaration.patch"
PATCH_SHA256 = "9b66219182b8ffd4e0c0337eb0b1e24297b7b6204f5b82d5f4ee5ec10ac3a18f"
SOLVER_SHA256 = "5c2b74a17786741c173ea476fdce8a57c6d3a89d3263d45f4891484ec0a798ff"
ALIAS_ORIGIN_PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-generic-alias-definition-origin.patch"
ALIAS_ORIGIN_PATCH_SHA256 = "527f4e56bbe36eac06391b859e64ce7921e28fffe156a2d5883e4fcd332714e4"
ALIAS_ORIGIN_SOLVER_SHA256 = "bc1e1036e85bf824db2d87329fdbde9af24ebc61f314af91418df48801f0ad04"


def prepare_contextual_declaration(assignment: Path, output: Path, *, preserve_alias_origins: bool = False) -> Path:
    if assignment.resolve() == output.resolve():
        raise ValueError("Keep qualified assignment input separate from declaration output")
    inputs = {
        SOLVER: ASSIGNMENT_SOLVER_SHA256,
        HEADER: HEADER_SHA256,
        CONTEXT_HEADER: CONTEXT_HEADER_SHA256,
        ASSIGNMENT_HEADER: ASSIGNMENT_HEADER_SHA256,
    }
    source = {path: (assignment / path).read_bytes() for path in inputs}
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256 or any(digest(source[path]) != sha for path, sha in inputs.items()):
        raise ValueError("Pinned contextual declaration inputs differ")
    result = apply_exact_patch(patch, {
        ("a/" + SOLVER, "b/" + SOLVER): source[SOLVER].decode("utf-8"),
    })
    if set(result) != {SOLVER} or digest(result[SOLVER]) != SOLVER_SHA256:
        raise ValueError("Prepared contextual declaration output differs")
    if preserve_alias_origins:
        alias_patch = ALIAS_ORIGIN_PATCH.read_bytes()
        if digest(alias_patch) != ALIAS_ORIGIN_PATCH_SHA256:
            raise ValueError("Pinned generic alias origin patch differs")
        result = apply_exact_patch(alias_patch, {
            ("a/" + SOLVER, "b/" + SOLVER): result[SOLVER].decode("utf-8"),
        })
        if set(result) != {SOLVER} or digest(result[SOLVER]) != ALIAS_ORIGIN_SOLVER_SHA256:
            raise ValueError("Prepared generic alias origin source differs")
    for path in (HEADER, CONTEXT_HEADER, ASSIGNMENT_HEADER):
        result[path] = source[path]
    for path, contents in result.items():
        target = output / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.is_file() or target.read_bytes() != contents:
            target.write_bytes(contents)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assignment", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_contextual_declaration(args.assignment, args.output))
