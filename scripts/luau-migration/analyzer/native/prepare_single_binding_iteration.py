"""Materialize the pinned Luau checker with corrected generic-for arity."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-single-binding-iteration.patch"
CHECKER = "Analysis/src/TypeChecker2.cpp"
ORIGINAL_SHA256 = "819df578e4eed68cc013c997baa5ae57bacd0701f53b8671d85fa8b94e577ff5"
PATCH_SHA256 = "338bde2ed1a13f9d0f4515016793ab41f0ca3236f3592ed7ebe85ca5b632fff4"
PREPARED_SHA256 = "e514f7703f5f9821246f05e6aaede9ddba5a61379968e752d0865a57c3c3c4e7"


def prepare_single_binding_iteration(upstream: Path, output: Path) -> None:
    if upstream.resolve() == output.resolve():
        raise ValueError("Keep pinned upstream source separate from native materialization")
    original = (upstream / CHECKER).read_bytes()
    patch = PATCH.read_bytes()
    if digest(original) != ORIGINAL_SHA256 or digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned generic-for arity inputs differ")
    result = apply_exact_patch(patch, {("a/" + CHECKER, "b/" + CHECKER): original.decode("utf-8")})
    if set(result) != {CHECKER} or digest(result[CHECKER]) != PREPARED_SHA256:
        raise ValueError("Prepared generic-for checker source differs")
    path = output / CHECKER
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != result[CHECKER]:
        path.write_bytes(result[CHECKER])
