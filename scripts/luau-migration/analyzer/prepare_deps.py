#!/usr/bin/env python3
"""Prepare the exact native source archives; networking is explicit and optional."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile
import urllib.request

PINS = json.loads(Path(__file__).with_name("pins.json").read_text())


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def qualified_archives(root: Path, fetch: bool = False) -> dict[str, Path]:
    root.mkdir(parents=True, exist_ok=True)
    result = {}
    for name in ("luau", "luau_lsp"):
        pin = PINS[name]
        archive = root / pin["archive"]
        if not archive.exists():
            if not fetch:
                raise ValueError(f"Missing pinned archive {archive}; prepare it explicitly with --fetch")
            temporary = None
            try:
                with tempfile.NamedTemporaryFile(dir=root, delete=False) as output:
                    temporary = Path(output.name)
                    with urllib.request.urlopen(pin["url"], timeout=90) as response:
                        # Neither archive is large. Bound untrusted responses.
                        data = response.read(64 * 1024 * 1024 + 1)
                    if len(data) > 64 * 1024 * 1024:
                        raise ValueError(f"Archive exceeds input bound: {name}")
                    if hashlib.sha256(data).hexdigest() != pin["sha256"]:
                        raise ValueError(f"Unexpected archive digest: {name}")
                    output.write(data)
                temporary.replace(archive)
            finally:
                if temporary is not None:
                    temporary.unlink(missing_ok=True)
        if not archive.is_file() or archive.is_symlink() or digest(archive) != pin["sha256"]:
            raise ValueError(f"Existing archive differs from pin: {archive}")
        result[name] = archive
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deps", required=True, type=Path)
    parser.add_argument("--fetch", action="store_true", help="explicit development-only download")
    args = parser.parse_args()
    for name, archive in qualified_archives(args.deps.resolve(), args.fetch).items():
        print(f"{PINS[name]['sha256']}  {archive}")


if __name__ == "__main__":
    main()
