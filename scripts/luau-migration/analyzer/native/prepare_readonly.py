"""Materialize the narrow pinned native deep-borrow type relation.

Subtyping and ConstraintGenerator are original pinned upstream TUs. Unifier2
starts from the independently qualified late generic-bound preparation.
Only the trusted Readonly type function identity and marker alter behavior.
"""
import argparse
from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch

HERE = Path(__file__).resolve().parent
PATCH = HERE.parents[1] / "contextual_hook/upstream-54a2ea0-readonly-borrow.patch"
PATCH_SHA256 = "57442f0acc2dab68c849d24d47d04bb0d344f1c3657b94d0926c9c3523894d0a"
FILES = {
    "Analysis/src/Subtyping.cpp": (
        "8198f6cea4054b524440631e0f17b09471df4ab3187515becf4cdcb38b4e7269",
        "c405de793ac7c95bd64ec958bbd50c3f2d9906a6620bccdfa01d0eaaa3b8067d",
    ),
    "Analysis/src/Unifier2.cpp": (
        "04599452bc73f7ca10dcecd94c72109a91e02f7110c55bfe3fbc8de3a71667a4",
        "17db6b5121c2b2575fc05c6d2fcec364c2fa6e5079efd38cfbdc908cd56b3be4",
    ),
    "Analysis/src/ConstraintGenerator.cpp": (
        "c27292693ea735e108f93f67ecab4b174822386484c0fb5539124539aa012e20",
        "f6bcaeb31a8677b0e6ced885b10a64c2885bba9576de1ef05b686125ec462d19",
    ),
}


def prepare_readonly(upstream: Path, context: Path, output: Path) -> Path:
    if upstream.resolve() == output.resolve() or context.resolve() == output.resolve():
        raise ValueError("Keep pinned upstream/context source separate from readonly materialization")
    patch = PATCH.read_bytes()
    if digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned readonly patch differs")
    inputs = {}
    for rel, (expected, _) in FILES.items():
        base = context if rel.endswith("Unifier2.cpp") else upstream
        content = (base / rel).read_bytes()
        if digest(content) != expected:
            raise ValueError(f"Pinned readonly input differs: {rel}")
        inputs[("a/" + rel, "b/" + rel)] = content.decode("utf-8")
    result = apply_exact_patch(patch, inputs)
    if set(result) != set(FILES):
        raise ValueError("Readonly patch source paths differ")
    for rel, (_, expected) in FILES.items():
        content = result[rel]
        if digest(content) != expected:
            raise ValueError(f"Prepared readonly source differs: {rel}")
        path = output / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_bytes() != content:
            path.write_bytes(content)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, required=True)
    parser.add_argument("--context", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    print(prepare_readonly(args.upstream, args.context, args.output))
