"""Materialize the pinned parser's recovery boundary for type declarations."""

from pathlib import Path

from prepare_context import digest
from prepare_ordered import apply_exact_patch


PATCH = Path(__file__).resolve().parents[2] / "contextual_hook/upstream-54a2ea0-table-type-recovery.patch"
PARSER = "Ast/src/Parser.cpp"
ORIGINAL_SHA256 = "fb0a18920c40708b89416c56c9455bd011955697f2d2d49ca61bac781a451f13"
PATCH_SHA256 = "4ca8c696d3fcd3753a6827e15667da051cf9a04a0239b9a202fd9ee6253c76f4"
PREPARED_SHA256 = "0e0834dce444fa67ac45b6229033fc056dbeff521819621235559d69e040f5d0"


def prepare_table_type_recovery(upstream: Path, output: Path) -> None:
    if upstream.resolve() == output.resolve():
        raise ValueError("Keep pinned upstream source separate from native materialization")
    original = (upstream / PARSER).read_bytes()
    patch = PATCH.read_bytes()
    if digest(original) != ORIGINAL_SHA256 or digest(patch) != PATCH_SHA256:
        raise ValueError("Pinned table type recovery inputs differ")
    result = apply_exact_patch(patch, {("a/" + PARSER, "b/" + PARSER): original.decode("utf-8")})
    if set(result) != {PARSER} or digest(result[PARSER]) != PREPARED_SHA256:
        raise ValueError("Prepared table type recovery parser source differs")
    path = output / PARSER
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != result[PARSER]:
        path.write_bytes(result[PARSER])
