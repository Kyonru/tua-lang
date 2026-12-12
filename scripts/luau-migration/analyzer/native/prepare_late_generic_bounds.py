"""Materialize the independently qualified pinned Unifier2 bound fix.

Read the unchanged verified upstream translation unit. A late nested typeof
or built-in type function remains the actual generic bound; no Tua type
solver or source projection is inserted.
"""
import argparse
from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-late-generic-bounds.patch"
PATCH_SHA256 = "98ecd291a3cf8da15de992ff4bec26cd86206c00dfcbfbd7dd0cdfaf6434fc90"
UNIFIER = "Analysis/src/Unifier2.cpp"
ORIGINAL_SHA256 = "2c4daf2695580ee26f79072b7255fbd266bc8a187418f5a6b2b70ffe0ff08698"
PREPARED_SHA256 = "04599452bc73f7ca10dcecd94c72109a91e02f7110c55bfe3fbc8de3a71667a4"


def prepare_late_generic_bounds(upstream: Path, output: Path) -> Path:
    if upstream.resolve() == output.resolve():
        raise ValueError("Keep pinned upstream source separate from native materialization")
    original = (upstream / UNIFIER).read_bytes()
    patch = PATCH.read_bytes()
    if digest(original) != ORIGINAL_SHA256 or digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned late generic-bound inputs differ")
    result = apply_exact_patch(patch, {
        ("a/" + UNIFIER, "b/" + UNIFIER): original.decode("utf-8"),
    })
    if set(result) != {UNIFIER} or digest(result[UNIFIER]) != PREPARED_SHA256:
        raise ValueError("Prepared late generic-bound source differs")
    path = output / UNIFIER
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != result[UNIFIER]:
        path.write_bytes(result[UNIFIER])
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_late_generic_bounds(args.upstream, args.output))
