"""Keep named fields from pinned Luau subtype reasoning on TypeMismatch."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-structural-diagnostic-fields.patch"
PATCH_SHA256 = "764f7b7cc999a992dba5bc207e326dbb3f87b29b195d97a817a788a4c4601ffa"
HEADER = "Analysis/include/Luau/Error.h"
CHECKER = "Analysis/src/TypeChecker2.cpp"
TYPE_FUNCTIONS = "Analysis/src/BuiltinTypeFunctions.cpp"
FILES = {
    HEADER: (
        "54a07e3789bf36e3ad5062e64729037f170b2dccaed434c53f52c5d148f5c7b8",
        "c2284c087d2ffe9b09d19fcf581972839583475f60441c25aba90855602732b4",
    ),
    CHECKER: (
        "92603e6d29b8e346b944f0d8f13925d397090cbbf4127515575ebc858ceb727e",
        "310629e31347eb44b197dbca1069b06afca1431d5142623271a63379e0ec2af5",
    ),
}


def prepare_structural_diagnostic_fields(upstream: Path, index_recovery: Path, output: Path) -> None:
    if output.resolve() in {upstream.resolve(), index_recovery.resolve()}:
        raise ValueError("Keep the verified structural diagnostic inputs unchanged")
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned structural diagnostic patch differs")
    originals = {}
    for name, (expected, _) in FILES.items():
        source = upstream if name == HEADER else index_recovery
        original = (source / name).read_bytes()
        if digest(original) != expected:
            raise ValueError(f"Pinned structural diagnostic input differs: {name}")
        originals[(f"a/{name}", f"b/{name}")] = original.decode("utf-8")
    prepared = apply_exact_patch(patch, originals)
    if set(prepared) != set(FILES):
        raise ValueError("Unexpected structural diagnostic patch files")
    for name, (_, expected) in FILES.items():
        if digest(prepared[name]) != expected:
            raise ValueError(f"Prepared structural diagnostic source differs: {name}")
    prepared[TYPE_FUNCTIONS] = (index_recovery / TYPE_FUNCTIONS).read_bytes()
    for name, content in prepared.items():
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_bytes() != content:
            path.write_bytes(content)
