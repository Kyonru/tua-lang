"""Prepare the pinned raw contextual lambda reference-retention correction.

The previous exact contextual, ordered and required-operands stages remain
independently reproducible. The added tracking uses the existing call-check
gate and actual raw lambda TypeIds, never a second inference engine.
"""

import argparse
from pathlib import Path

from prepare_context import digest
from prepare_ordered import CONTEXT_HEADER, CONTEXT_HEADER_SHA256, HEADER, SOLVER, apply_exact_patch
from prepare_required_operands import HEADER_SHA256, SOLVER_SHA256 as REQUIRED_SOLVER_SHA256

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-retained-context.patch"
PATCH_SHA256 = "8caa338a5abc0fdbe75111beb797207ab0314d13fa661d814f2b99deb0095e9e"
SOLVER_SHA256 = "5313448f4d15f79df74922c8aec517e8b69fcebd2a14029c539328e6b41b4418"


def prepare_retained_context(required: Path, output: Path) -> Path:
    if required.resolve() == output.resolve():
        raise ValueError("Keep the qualified required-operands input separate from the retained-context output")
    inputs = {
        SOLVER: REQUIRED_SOLVER_SHA256,
        HEADER: HEADER_SHA256,
        CONTEXT_HEADER: CONTEXT_HEADER_SHA256,
    }
    source = {path: required.joinpath(path).read_bytes() for path in inputs}
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256 or any(digest(source[path]) != sha for path, sha in inputs.items()):
        raise ValueError("Pinned contextual reference-retention inputs differ")
    result = apply_exact_patch(patch, {
        ("a/" + SOLVER, "b/" + SOLVER): source[SOLVER].decode("utf-8"),
    })
    if set(result) != {SOLVER} or digest(result[SOLVER]) != SOLVER_SHA256:
        raise ValueError("Prepared contextual reference-retention output differs")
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
    parser.add_argument("--required", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_retained_context(args.required, args.output))
