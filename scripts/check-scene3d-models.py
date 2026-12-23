"""Package the same crate in each model format and check animation under standalone Lua."""
import argparse
import binascii
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts/scene3d_import"))
import gltf
from import_model import Inputs

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--tua", type=Path, required=True)
parser.add_argument("--lua", nargs="+", default=["lua"])
parser.add_argument("--fbx-dependencies", type=Path, help="node_modules containing locked three@0.185.1")
args = parser.parse_args()
compiler = args.tua.resolve()
examples = ROOT / "examples" / "3d"
fixtures = ROOT / "scripts/scene3d_import/fixtures"
original = examples / "scene3d-model/models/crate.glb"
doc, binary = gltf.load_container(original)
rows, indices, image, _, _ = gltf.process(original, Inputs(original.parent, [original]))[0]


def project(root, source, inputs, animated=False, fbx=False):
    (root / "src").mkdir(parents=True)
    example = "scene3d-animation" if animated else "scene3d-model"
    shutil.copyfile(examples / example / "src/main.tua", root / "src/main.tua")
    options = [f'source = "{source}"']
    if animated:
        options.append("animation = true")
    if fbx:
        options.append('fbx = "three-0.185.1"')
    module = "rig" if animated else "crate"
    config = (examples / example / "tua.toml").read_text().split("[[asset_pipelines]]")[0]
    (root / "tua.toml").write_text(config + f"""[[asset_pipelines]]
name = "{module}"
builtin = "scene3d-model"
inputs = {json.dumps(inputs)}
output = "src/generated/{module}"
options = {{ {', '.join(options)} }}
""")


def package(root, animated=False):
    subprocess.run([compiler, "package", "--target", "love", "--name", "check"], cwd=root, check=True)
    with zipfile.ZipFile(root / "dist/check.love") as archive:
        names = archive.namelist()
        assert archive.testzip() is None
        assert ("tuascene3d_animation.lua" in names) == animated
        assert not any(n.endswith((".fbx",".glb",".gltf",".obj",".mjs")) for n in names)
        images = [n for n in names if n.endswith(".png")]
        assert len(images) == 1
        result = archive.read(images[0])
        archive.extractall(root / "extracted")
        if not animated:
            triangles = subprocess.check_output([*args.lua, str(ROOT / "scripts/scene3d_import/check_triangles.lua")],
                                                cwd=root / "extracted")
            assert triangles.count(b"\n") == 12
            (root / "triangles.txt").write_bytes(triangles)
        if animated:
            subprocess.run([*args.lua, str(ROOT / "scripts/scene3d_import/check_animation.lua")],
                           cwd=root / "extracted", check=True)
        return result


with tempfile.TemporaryDirectory(prefix="tua-model-qualification-") as directory:
    base = Path(directory)
    glb = base / "glb"
    project(glb, "crate.glb", ["crate.glb"])
    shutil.copyfile(original, glb / "crate.glb")
    assert package(glb) == image

    subprocess.run([*args.lua, str(ROOT / "scripts/scene3d_import/check_model_placement.lua")],
                   cwd=glb / "extracted", check=True)
    main = glb / "src/main.tua"
    original_main = main.read_bytes()
    main.write_text('print("2D")\n')
    subprocess.run([compiler, "package", "--target", "love", "--name", "check"], cwd=glb, check=True)
    with zipfile.ZipFile(glb / "dist/check.love") as archive:
        assert [n for n in archive.namelist() if not n.endswith("/")] == ["main.lua"]
    assert not (glb / "build/tuascene3d.lua").exists()
    main.write_bytes(original_main)
    assert package(glb) == image

    # An in-place package must preserve authoring files while omitting their runtime bytes.
    inplace = base / "inplace"
    project(inplace, "crate.glb", ["crate.glb"])
    shutil.copyfile(original, inplace / "crate.glb")
    config = inplace / "tua.toml"
    config.write_text(config.read_text().replace('out = "build"', 'out = "src"'))
    (inplace / "src/main.tua").unlink()
    lua_entry = inplace / "src/main.lua"
    lua_entry.write_text('return require("generated.crate.model")\n')
    assert package(inplace) == image
    lua_entry.write_text('print("2D")\n')
    subprocess.run([compiler, "package", "--target", "love", "--name", "check"], cwd=inplace, check=True)
    with zipfile.ZipFile(inplace / "dist/check.love") as archive:
        assert [n for n in archive.namelist() if not n.endswith("/")] == ["main.lua"]
    assert (inplace / "src/generated/crate/model.lua").is_file()

    external = base / "gltf"
    project(external, "crate.gltf", ["crate.gltf","mesh.bin","latch.png"])
    doc["buffers"][0]["uri"] = "mesh.bin"
    doc["images"] = [{"uri":"latch.png"}]
    (external / "crate.gltf").write_text(json.dumps(doc))
    (external / "mesh.bin").write_bytes(binary)
    (external / "latch.png").write_bytes(image)
    assert package(external) == image
    cache_text = (external / "src/generated/crate/model.lua").read_bytes()
    assert package(external) == image
    chunk = b"tEXt" + b"author\0Tua qualification"
    tagged = image[:-12] + struct.pack(">I", len(chunk)-4) + chunk + struct.pack(">I", binascii.crc32(chunk)) + image[-12:]
    (external / "latch.png").write_bytes(tagged)
    assert package(external) == tagged
    assert (external / "src/generated/crate/model.lua").read_bytes() != cache_text

    obj = base / "obj"
    project(obj, "crate.obj", ["crate.obj","crate.mtl","latch.png"])
    lines = ["mtllib crate.mtl", "usemtl Crate"]
    for r in rows:
        for tag, values in [("v",r[:3]), ("vn",r[3:6]), ("vt",(r[6],1-r[7]))]:
            lines.append(tag+" "+" ".join(map(str,values)))
    for off in range(0, len(indices), 3):
        lines.append("f "+" ".join(f"{j+1}/{j+1}/{j+1}" for j in indices[off:off+3]))
    (obj / "crate.obj").write_text("\n".join(lines))
    (obj / "crate.mtl").write_text("newmtl Crate\nmap_Kd latch.png\n")
    (obj / "latch.png").write_bytes(image)
    assert package(obj) == image

    for root in (obj, external):
        assert (root / "triangles.txt").read_bytes() == (glb / "triangles.txt").read_bytes()

    animation = base / "animation"
    project(animation, "rig.glb", ["rig.glb"], animated=True)
    shutil.copyfile(examples / "scene3d-animation/models/rig.glb", animation / "rig.glb")
    assert package(animation, animated=True) == image

    actors = base / "actors"
    shutil.copytree(examples / "scene3d-actors", actors, ignore=shutil.ignore_patterns("build", "dist", ".tua", "generated"))
    subprocess.run([compiler, "package", "--target", "love", "--name", "actors"], cwd=actors, check=True)
    with zipfile.ZipFile(actors / "dist/actors.love") as archive:
        archive.extractall(actors / "extracted")
    subprocess.run([*args.lua, str(ROOT / "scripts/scene3d_import/check_actors.lua")],
                   cwd=actors / "extracted", check=True)

    if args.fbx_dependencies:
        static = base / "static-fbx"
        project(static, "crate.fbx", ["crate.fbx","crate.png","package-lock.json"], fbx=True)
        for name in ("package.json", "package-lock.json", "crate.fbx"):
            shutil.copyfile(fixtures / name, static / name)
        (static / "node_modules").symlink_to(args.fbx_dependencies.resolve(), target_is_directory=True)
        (static / "crate.png").write_bytes(image)
        assert package(static) == image
        assert (static / "triangles.txt").read_bytes() == (glb / "triangles.txt").read_bytes()
        fbx = base / "fbx"
        project(fbx, "rig.fbx", ["rig.fbx","crate.png","package-lock.json"], animated=True, fbx=True)
        for name in ("package.json","package-lock.json","rig.fbx"):
            shutil.copyfile(fixtures / name, fbx / name)
        (fbx / "node_modules").symlink_to(args.fbx_dependencies.resolve(), target_is_directory=True)
        (fbx / "crate.png").write_bytes(image)
        assert package(fbx, animated=True) == image
    print("Standalone packages and texture-only cache invalidation passed.")
