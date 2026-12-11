"""Prepare the pinned required-operands extension for ordered domain calls.

The previous contextual and ordered stages remain independently reproducible.
The additional trusted-only hints permit independent schema builder children
and actual nonliteral operand TypeIds to settle before contextual callbacks.
"""

import argparse
from pathlib import Path

from prepare_context import digest
from prepare_ordered import (
    CONTEXT_HEADER,
    CONTEXT_HEADER_SHA256,
    HEADER,
    ORDERED_HEADER_SHA256,
    ORDERED_SOLVER_SHA256,
    SOLVER,
    apply_exact_patch,
)

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-required-operands.patch"
PATCH_SHA256 = "44cef3a5ba73c4aeee0736da295d1f863d164e5d60a78b414cc558a014468f92"
SOLVER_SHA256 = "a70f8226a203b315424ae0cf360add9126e7ef79e99dbf34f41e84ddf22693bb"
HEADER_SHA256 = "97074be4cbc04ded1ed3a5c4deea2d05e6d056b8d055d04f38ae535df42bcb91"


def prepare_required_operands(ordered: Path, output: Path) -> Path:
    if ordered.resolve() == output.resolve():
        raise ValueError("Keep the qualified ordered input separate from the required-operands output")
    inputs = {
        SOLVER: ORDERED_SOLVER_SHA256,
        HEADER: ORDERED_HEADER_SHA256,
        CONTEXT_HEADER: CONTEXT_HEADER_SHA256,
    }
    source = {path: ordered.joinpath(path).read_bytes() for path in inputs}
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256 or any(digest(source[path]) != sha for path, sha in inputs.items()):
        raise ValueError("Pinned trusted required-operands inputs differ")
    result = apply_exact_patch(patch, {
        ("a/" + path, "b/" + path): source[path].decode("utf-8")
        for path in (SOLVER, HEADER)
    })
    if (
        set(result) != {SOLVER, HEADER}
        or digest(result[SOLVER]) != SOLVER_SHA256
        or digest(result[HEADER]) != HEADER_SHA256
    ):
        raise ValueError("Prepared required-operands output differs")
    result[CONTEXT_HEADER] = source[CONTEXT_HEADER]
    for path, contents in result.items():
        target = output / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.is_file() or target.read_bytes() != contents:
            target.write_bytes(contents)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ordered", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_required_operands(args.ordered, args.output))
