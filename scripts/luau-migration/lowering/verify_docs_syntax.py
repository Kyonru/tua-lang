#!/usr/bin/env python3
"""Qualify authored typed documentation fences with the pinned native parser/lowerer."""
import argparse
import ctypes
import json
from pathlib import Path
import re

# These three explicitly described tutorial excerpts are fields inside an
# enclosing constructor table, not independent files. Complete only that
# syntax context; the original authored fragment remains byte-for-byte.
TABLE_FIELDS = {
    ("tutorials/arena-game/playable-loop.md", "controls = {"),
    ("tutorials/arena-game/save-progress.md", "schema = Save.record({"),
    ("tutorials/arena-game/save-progress.md", "migration_schemas = {"),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True, type=Path)
    parser.add_argument("--docs", default=Path("docs"), type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    lib = ctypes.CDLL(str(args.library.resolve()))
    lib.tua_luau_lowering_plan.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    lib.tua_luau_lowering_plan.restype = ctypes.c_void_p
    lib.tua_luau_spike_free.argtypes = [ctypes.c_void_p]
    results = []
    found_fragments = set()
    for file in sorted(args.docs.rglob("*.md")):
        relative = file.relative_to(args.docs)
        if "plans" in relative.parts:
            continue  # Historical migration evidence includes deliberate legacy controls.
        document = file.read_text()
        for fence in re.finditer(r"^([ \t]*)```(?:tua|luau)(?:[^\n]*)\n([\s\S]*?)^\1```", document, re.M):
            code = "\n".join(line.removeprefix(fence[1]) for line in fence[2].split("\n"))
            first = code.splitlines()[0] if code else ""
            fragment = (relative.as_posix(), first) in TABLE_FIELDS
            if fragment:
                found_fragments.add((relative.as_posix(), first))
                code = "local options = {\n" + code + "}\nreturn options\n"
            source = code.encode()
            address = lib.tua_luau_lowering_plan(source, len(source))
            if not address:
                raise RuntimeError("native lowering returned no result")
            try:
                value = json.loads(ctypes.string_at(address))
            finally:
                lib.tua_luau_spike_free(address)
            results.append({
                "file": relative.as_posix(), "line": document[:fence.start()].count("\n") + 1,
                "tableFragment": fragment, "status": value["status"], "diagnostics": value.get("diagnostics", []),
            })
    assert found_fragments == TABLE_FIELDS, "documented fragment inventory changed"
    failures = [item for item in results if item["status"] != "checked"]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"syntaxOnly": True, "count": len(results),
                                     "failures": failures, "results": results}, indent=2) + "\n")
    assert not failures, failures
    print(f"Validated {len(results)} authored Luau documentation fences ({len(found_fragments)} enclosing table fragments)")


if __name__ == "__main__":
    main()
