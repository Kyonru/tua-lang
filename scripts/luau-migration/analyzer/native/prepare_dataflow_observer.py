"""Expose the dataflow graph built for each dirty module to trusted tooling."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-dataflow-observer.patch"
PATCH_SHA256 = "7927ad64634efd0358d9dba01f60ebc79eea07ea9c3a01effcfd557237a11e77"
FILES = {
    "Analysis/include/Luau/Frontend.h": (
        "621e4146c33d2ed0ff5b18cdd47f3c4514be37a9e9d9d27d9cc6b3aa46f6f50c",
        "06b489ec228e26d3b139e6ddb7d446d8647d2825a32992b137906afbdcaa339d",
    ),
    "Analysis/src/Frontend.cpp": (
        "40f524be83bb3c150262cf2e137c795e326bd399dfc0015e75d57ca37bcdde9f",
        "8c9471f4fd057d9e39a85cff19a2eb58ceb75a20eb0c72754b1775da84707368",
    ),
}


def prepare_dataflow_observer(upstream: Path, output: Path) -> None:
    if upstream.resolve() == output.resolve():
        raise ValueError("Keep the pinned Frontend sources unchanged")
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned dataflow observer patch differs")
    originals = {}
    for name, (expected, _) in FILES.items():
        original = (upstream / name).read_bytes()
        if digest(original) != expected:
            raise ValueError(f"Pinned dataflow observer source differs: {name}")
        originals[(f"a/{name}", f"b/{name}")] = original.decode("utf-8")
    prepared = apply_exact_patch(patch, originals)
    if set(prepared) != set(FILES):
        raise ValueError("Unexpected dataflow observer files")
    for name, (_, expected) in FILES.items():
        content = prepared[name]
        if digest(content) != expected:
            raise ValueError(f"Prepared dataflow observer source differs: {name}")
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_bytes() != content:
            path.write_bytes(content)
