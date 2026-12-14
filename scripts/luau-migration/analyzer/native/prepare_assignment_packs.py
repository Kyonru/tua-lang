"""Check trailing destinations against the final assignment result pack."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-assignment-packs.patch"
CHECKER = "Analysis/src/TypeChecker2.cpp"
INPUT_SHA256 = "e514f7703f5f9821246f05e6aaede9ddba5a61379968e752d0865a57c3c3c4e7"
PATCH_SHA256 = "a7464eaf5d8142b6b504816e6dd42a4ed49cc64d2d431842e545e2c5c3b1c927"
PREPARED_SHA256 = "695398d06e6e389366b02aedb1a5ed3489d3259d5c119fc3e9fc2f244dfdc7b8"


def prepare_assignment_packs(iteration: Path, output: Path) -> None:
    if iteration.resolve() == output.resolve():
        raise ValueError("Keep the qualified generic-for source separate from the assignment checker")
    original = (iteration / CHECKER).read_bytes()
    patch = PATCH.read_bytes()
    if digest(original) != INPUT_SHA256 or digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned assignment checker inputs differ")
    result = apply_exact_patch(patch, {("a/" + CHECKER, "b/" + CHECKER): original.decode("utf-8")})
    if set(result) != {CHECKER} or digest(result[CHECKER]) != PREPARED_SHA256:
        raise ValueError("Prepared assignment checker source differs")
    path = output / CHECKER
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != result[CHECKER]:
        path.write_bytes(result[CHECKER])
