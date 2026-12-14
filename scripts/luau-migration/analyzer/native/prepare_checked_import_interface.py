"""Expose a scoped import interface override during upstream checking."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-checked-import-interface.patch"
PATCH_SHA256 = "8d5383260a9b72089228c2a369d28c24234711ee8e8394b09fb1396579a0d0d2"
FILES = {
    "Analysis/include/Luau/Frontend.h": (
        "06b489ec228e26d3b139e6ddb7d446d8647d2825a32992b137906afbdcaa339d",
        "c7a15ef0aab8f61ef1956f55b77c93193ef9b2531a804ea179b14062106eba79",
    ),
    "Analysis/src/Frontend.cpp": (
        "8c9471f4fd057d9e39a85cff19a2eb58ceb75a20eb0c72754b1775da84707368",
        "606caaabf30c69bf0fc860c815f1f7fc9bed483259f59ddf1728dc604a41c6bd",
    ),
    "Analysis/include/Luau/Module.h": (
        "8611188eefff5c44b260babb27878ec30d9c2fde5030ea67e8947492297a7e10",
        "7d99bc08422fb76ef56636e114fd875757c49f1206e0177e267213eec7c22ef8",
    ),
}


def prepare_checked_import_interface(upstream: Path, observed: Path, output: Path) -> None:
    if output.resolve() in {upstream.resolve(), observed.resolve()}:
        raise ValueError("Keep the qualified Frontend inputs unchanged")
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned checked-import interface patch differs")
    originals = {}
    for name, (expected, _) in FILES.items():
        source = upstream if name.endswith("/Module.h") else observed
        original = (source / name).read_bytes()
        if digest(original) != expected:
            raise ValueError(f"Pinned checked-import interface input differs: {name}")
        originals[(f"a/{name}", f"b/{name}")] = original.decode("utf-8")
    prepared = apply_exact_patch(patch, originals)
    if set(prepared) != set(FILES):
        raise ValueError("Unexpected checked-import interface files")
    for name, (_, expected) in FILES.items():
        content = prepared[name]
        if digest(content) != expected:
            raise ValueError(f"Prepared checked-import interface differs: {name}")
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_bytes() != content:
            path.write_bytes(content)
