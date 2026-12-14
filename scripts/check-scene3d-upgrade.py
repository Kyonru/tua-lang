"""Qualify the first solid Scene3D preview against a candidate compiler."""
import argparse
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PREVIEW = "2a4a24c326d4136c74b47c5acd5a6de5bc9e8401"
EXAMPLE = "examples/scene3d/"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--tua", default="tua")
parser.add_argument("--lua", nargs="+", default=["lua"], help="Lua interpreter command")
parser.add_argument("--readback-package", type=Path, help="also write the native LÖVE pixel test archive")
args = parser.parse_args()
compiler = str(Path(args.tua).resolve()) if "/" in args.tua else args.tua


def git(*command):
    return subprocess.check_output(["git", *command], cwd=ROOT)


def package(project):
    subprocess.run([compiler, "package", "--target", "love", "--name", "candidate"],
                   cwd=project, check=True)
    return zipfile.ZipFile(project / "dist/candidate.love")


with tempfile.TemporaryDirectory(prefix="tua-scene3d-upgrade-") as directory:
    root = Path(directory)
    project = root / "project"
    for name in git("ls-tree", "-r", "--name-only", PREVIEW, EXAMPLE).decode().splitlines():
        file = project / name[len(EXAMPLE):]
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(git("show", f"{PREVIEW}:{name}"))
    fixture = root / "preview.lua"
    fixture.write_bytes(git("show", f"{PREVIEW}:crates/tua-cli/tests/fixtures/scene3d_runtime.lua"))
    with package(project) as archive:
        assert archive.testzip() is None
        assert archive.read("assets/battery.png") == (project / "src/assets/battery.png").read_bytes()
        archive.extractall(root / "standalone")
        if args.readback_package:
            fixture_path = ROOT / "crates/tua-cli/tests/fixtures/scene3d_depth.lua"
            args.readback_package.parent.mkdir(parents=True, exist_ok=True)
            with zipfile.ZipFile(args.readback_package, "w", zipfile.ZIP_DEFLATED) as result:
                for name in archive.namelist():
                    result.writestr(name, fixture_path.read_bytes() if name == "main.lua" else archive.read(name))
    subprocess.run([*args.lua, str(fixture)], cwd=root / "standalone", check=True)
    print("Packaged preview camera, picking, clipping and bridge contacts passed.", flush=True)

    # Use a fresh project for ownership tests. A referenced child owns the image.
    source = root / "ownership/src"
    source.mkdir(parents=True)
    (source.parent / "tua.toml").write_bytes((project / "tua.toml").read_bytes())
    image = (project / "src/assets/battery.png").read_bytes()
    (source / "atlas.png").write_bytes(image)
    (source / "child.tua").write_text('local atlas = image "atlas.png"\nreturn atlas\n')
    main = source / "main.tua"
    main.write_text('local Scene3D = require("child")\nprint(Scene3D)\n')
    with package(source.parent) as archive:
        assert archive.read("atlas.png") == image and "child.lua" in archive.namelist()
        assert not any(name.startswith("tuascene3d") for name in archive.namelist())
    replacement = b'return { world = function() return "custom" end }\n'
    (source / "tuascene3d.lua").write_bytes(replacement)
    main.write_text('assert(Scene3D.world() == "custom")\n')
    with package(source.parent) as archive:
        assert archive.read("tuascene3d.lua") == replacement
        archive.extractall(root / "replacement")
    subprocess.run([*args.lua, "main.lua"], cwd=root / "replacement", check=True)
    print("Local shadow, transitive asset and packaged runtime replacement passed.")
