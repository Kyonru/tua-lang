"""Materialize the bounded trusted contextual property-assignment extension.

The verified retained-context stage is never modified. The assignment gate
uses only resolved host property write identities and source-owned raw lambda
regions in the existing Luau solver.
"""

import argparse
from pathlib import Path

from prepare_context import digest
from prepare_ordered import CONTEXT_HEADER, CONTEXT_HEADER_SHA256, HEADER, SOLVER, apply_exact_patch
from prepare_required_operands import HEADER_SHA256
from prepare_retained_context import SOLVER_SHA256 as RETAINED_SOLVER_SHA256

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-contextual-assignment.patch"
PATCH_SHA256 = "d771ef179cdedbce5bdbfe07c3f60b0150061040816227559ac534ff800daa02"
SOLVER_SHA256 = "e00d5dfa071083a5670b98c537ca4bfdb322f1c92c41806f1044314d89415467"
ASSIGNMENT_HEADER = "Analysis/include/Luau/MagicFunctionContextualAssignment.h"
ASSIGNMENT_HEADER_SHA256 = "9ced42ffaa1534ede453b9f792ef2a4bd433f7a18dcdeb5694d5ff1abe4c1631"


def prepare_contextual_assignment(retained: Path, output: Path) -> Path:
    if retained.resolve() == output.resolve():
        raise ValueError("Keep the qualified retained-context input separate from the assignment output")
    inputs = {
        SOLVER: RETAINED_SOLVER_SHA256,
        HEADER: HEADER_SHA256,
        CONTEXT_HEADER: CONTEXT_HEADER_SHA256,
    }
    source = {path: retained.joinpath(path).read_bytes() for path in inputs}
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256 or any(digest(source[path]) != sha for path, sha in inputs.items()):
        raise ValueError("Pinned contextual assignment inputs differ")
    result = apply_exact_patch(patch, {
        ("a/" + SOLVER, "b/" + SOLVER): source[SOLVER].decode("utf-8"),
        ("/dev/null", "b/" + ASSIGNMENT_HEADER): "",
    })
    if (set(result) != {SOLVER, ASSIGNMENT_HEADER} or digest(result[SOLVER]) != SOLVER_SHA256
            or digest(result[ASSIGNMENT_HEADER]) != ASSIGNMENT_HEADER_SHA256):
        raise ValueError("Prepared contextual assignment output differs")
    result[HEADER] = source[HEADER]
    result[CONTEXT_HEADER] = source[CONTEXT_HEADER]
    for path, contents in result.items():
        target = output / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.is_file() or target.read_bytes() != contents:
            target.write_bytes(contents)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--retained", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_contextual_assignment(args.retained, args.output))
