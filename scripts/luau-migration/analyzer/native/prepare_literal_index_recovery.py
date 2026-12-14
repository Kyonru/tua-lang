"""Retain the checked error for a missing literal index without propagating it."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-literal-index-recovery.patch"
PATCH_SHA256 = "10b647fcb4f011fdab12fe5d7b2ac3c11e8ca75a879175b75b7fac5f3a6c54b2"
CHECKER = "Analysis/src/TypeChecker2.cpp"
FILES = {
    CHECKER: (
        "695398d06e6e389366b02aedb1a5ed3489d3259d5c119fc3e9fc2f244dfdc7b8",
        "92603e6d29b8e346b944f0d8f13925d397090cbbf4127515575ebc858ceb727e",
    ),
    "Analysis/src/BuiltinTypeFunctions.cpp": (
        "2821921d07efd9b5c688109791de9d0862699032495c97c100a39b5581bb7710",
        "f60f207df0e30addb46e27d096201733d23a99b6993d313495f136421dddee34",
    ),
}


def prepare_literal_index_recovery(upstream: Path, assignments: Path, output: Path) -> None:
    if output.resolve() in {upstream.resolve(), assignments.resolve()}:
        raise ValueError("Keep the qualified literal index recovery inputs unchanged")
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned literal index recovery patch differs")
    originals = {}
    for name, (expected, _) in FILES.items():
        original = ((assignments if name == CHECKER else upstream) / name).read_bytes()
        if digest(original) != expected:
            raise ValueError(f"Pinned literal index recovery input differs: {name}")
        originals[(f"a/{name}", f"b/{name}")] = original.decode("utf-8")
    prepared = apply_exact_patch(patch, originals)
    if set(prepared) != set(FILES):
        raise ValueError("Unexpected literal index recovery files")
    for name, (_, expected) in FILES.items():
        content = prepared[name]
        if digest(content) != expected:
            raise ValueError(f"Prepared literal index recovery source differs: {name}")
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_bytes() != content:
            path.write_bytes(content)
