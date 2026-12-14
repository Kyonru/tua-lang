"""Materialize contextual callbacks for exact Luau record contracts."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-contextual-record-callbacks.patch"
SOURCE = "Analysis/src/ConstraintGenerator.cpp"
PATCH_SHA = "7a787a126a28eac038eeebf183cb1db5aaa46071b8076b74deff5589eefc31c2"
READONLY_SHA = "f6bcaeb31a8677b0e6ced885b10a64c2885bba9576de1ef05b686125ec462d19"
CONTEXTUAL_SHA = "665ed133a57048825e1d14f0dd35605148638e0cc0317510dd6cb309b14628d3"


def prepare_contextual_record_callbacks(readonly: Path, output: Path) -> None:
    if readonly.resolve() == output.resolve():
        raise ValueError("Keep the pinned readonly input separate from contextual records")
    patch = PATCH.read_bytes()
    original = (readonly / SOURCE).read_bytes()
    if digest(patch) != PATCH_SHA or digest(original) != READONLY_SHA:
        raise ValueError("Pinned contextual record callback inputs differ")
    prepared = apply_exact_patch(patch, {(f"a/{SOURCE}", f"b/{SOURCE}"): original.decode("utf-8")})
    if set(prepared) != {SOURCE} or digest(prepared[SOURCE]) != CONTEXTUAL_SHA:
        raise ValueError("Prepared contextual record callback source differs")
    target = output / SOURCE
    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.is_file() or target.read_bytes() != prepared[SOURCE]:
        target.write_bytes(prepared[SOURCE])
