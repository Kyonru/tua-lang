"""Keep generic bindings out of cached Luau optional and union matches."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-union-result-cache.patch"
SOURCE = "Analysis/src/Subtyping.cpp"
PATCH_SHA = "6c9b1ae14f37750579c2b2082d40bc2281a10de2faab3fca463a84a21f9dce62"
READONLY_SHA = "eea941aee42f802d79c943938a31c12fcbb4bdc3c469ed74eb44845cc8661f1b"
PREPARED_SHA = "7926e812187ec954a93c97335b83fc743ac4b92bd3071744d10ff24c80e1cc7f"


def prepare_union_result_cache(readonly: Path, output: Path) -> None:
    if readonly.resolve() == output.resolve():
        raise ValueError("Keep the pinned readonly input separate from the union result cache")
    patch = PATCH.read_bytes()
    original = (readonly / SOURCE).read_bytes()
    if digest(patch) != PATCH_SHA or digest(original) != READONLY_SHA:
        raise ValueError("Pinned union result cache inputs differ")
    prepared = apply_exact_patch(patch, {(f"a/{SOURCE}", f"b/{SOURCE}"): original.decode("utf-8")})
    if set(prepared) != {SOURCE} or digest(prepared[SOURCE]) != PREPARED_SHA:
        raise ValueError("Prepared union result cache source differs")
    target = output / SOURCE
    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.is_file() or target.read_bytes() != prepared[SOURCE]:
        target.write_bytes(prepared[SOURCE])
