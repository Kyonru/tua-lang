#!/usr/bin/env python3
"""Build the bundled example gate in clean copies without touching local output."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[1]
EXAMPLES = ("framework/pause-input", "love/love-minimal", "love/love-full", "love/love-save",
            "games/love-tua", "love/audio-system", "features", "tooling/logging",
            "tooling/project-model", "games/starfall", "framework/resources", "framework/fixed-step",
            "games/hex-scout", "games/grid-tactics",
            "framework/collision", "framework/physics", "framework/motion", "framework/prefabs")


def copy_project(name, destination):
    relative = Path("examples") / name
    listed = subprocess.check_output(["git", "ls-files", "-z", "--", str(relative)],
                                     cwd=REPO).decode().split("\0")
    files = [Path(item) for item in listed if item]
    if not files:
        raise ValueError(f"No tracked authored files in {relative}")
    project = destination / relative
    for item in files:
        suffix = item.relative_to(relative)
        source = REPO / item
        if source.is_symlink() or not source.is_file():
            raise ValueError(f"Expected regular authored source: {source}")
        output = project / suffix
        output.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, output)
    return project


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", required=True, type=Path)
    parser.add_argument("--features-lsp", action="store_true",
                        help="Run the actual Features protocol smoke instead of building examples")
    args = parser.parse_args()
    tua = args.tua.resolve()
    if not tua.is_file():
        raise ValueError(f"Missing CLI: {tua}")
    # Windows short paths contain a tilde. Exercise equivalent URI encodings
    # on every host when checking LSP links and definitions.
    prefix = "tua-clean-examples~" if args.features_lsp else "tua-clean-examples-"
    with tempfile.TemporaryDirectory(prefix=prefix) as directory:
        destination = Path(directory)
        if args.features_lsp:
            project = copy_project("features", destination)
            subprocess.run(["node", str(REPO / "editors/vscode/scripts/lsp-features-smoke.js"),
                            str(tua), str(project)], cwd=REPO, check=True, timeout=180)
        else:
            for name in EXAMPLES:
                project = copy_project(name, destination)
                print(f"Qualify clean examples/{name}", flush=True)
                for command in (["fmt", "--check"], ["check"], ["build"]):
                    subprocess.run([str(tua), *command], cwd=project, check=True, timeout=180)


if __name__ == "__main__":
    main()
