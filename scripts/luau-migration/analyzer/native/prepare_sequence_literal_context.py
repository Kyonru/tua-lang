"""Materialize the pinned type utility for contextual sequence literals."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-sequence-literal-context.patch"
SOURCE = "Analysis/src/TypeUtils.cpp"
ORIGINAL_SHA256 = "b105bc9a6d764cc7d5a0b5d74b5019139d2687894128115cd272b0ca72d60967"
PATCH_SHA256 = "431d78dd1b87ab1ab5ad066e63170e932a9d91b2c83d86e1fbe7806f76a0e5f3"
PREPARED_SHA256 = "b1dbd2c99bc033b0f5f67b069385b657b39b09351452b65320de072112d7aee4"


def prepare_sequence_literal_context(upstream: Path, output: Path) -> None:
    if upstream.resolve() == output.resolve():
        raise ValueError("Keep pinned upstream source separate from native materialization")
    original = (upstream / SOURCE).read_bytes()
    patch = PATCH.read_bytes()
    if digest(original) != ORIGINAL_SHA256 or digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned sequence literal context inputs differ")
    result = apply_exact_patch(patch, {("a/" + SOURCE, "b/" + SOURCE): original.decode("utf-8")})
    if set(result) != {SOURCE} or digest(result[SOURCE]) != PREPARED_SHA256:
        raise ValueError("Prepared sequence literal context source differs")
    path = output / SOURCE
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != result[SOURCE]:
        path.write_bytes(result[SOURCE])
