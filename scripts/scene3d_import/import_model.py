"""Generate a packaged Scene3D mesh module and its base-color textures."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import struct
import subprocess
import tempfile

import gltf
import obj


class Inputs:
    def __init__(self, root, declared):
        self.root = root.resolve()
        self.files = {p.resolve() for p in declared}

    def resolve(self, directory, name):
        relative = Path(name)
        if relative.is_absolute():
            raise ValueError(f"expected a relative asset path: {name}")
        path = (directory / relative).resolve()
        if not path.is_relative_to(self.root) or path not in self.files:
            raise ValueError(f"asset outside declared pipeline inputs: {name}")
        return path

    def read(self, directory, name):
        return self.resolve(directory, name).read_bytes()


def lua(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        return '"' + "".join(
            "\\" + c if c in ('"', "\\") else f"\\{ord(c):03d}" if ord(c) < 32 else c
            for c in value
        ) + '"'
    if isinstance(value, (list, tuple)):
        if len(value) <= 64:
            return "{" + ",".join(lua(v) for v in value) + "}"
        # Keep large meshes and tracks below LuaJIT's per-prototype constant limit.
        blocks = ["(function() local result = {}"]
        for start in range(0, len(value), 64):
            chunk = lua(value[start:start+64])
            blocks.append("for _,v in ipairs((function() return " + chunk + " end)()) do result[#result+1]=v end")
        blocks.append("return result end)()")
        return "\n".join(blocks)
    if isinstance(value, dict):
        return "{" + ",".join(k + "=" + lua(v) for k, v in value.items()) + "}"
    return json.dumps(value, allow_nan=False)


def packed_geometry(rows, indices, number, files):
    stem = f"mesh-v1-{number}"
    index_format = "H" if max(indices) < 65536 else "I"
    vertex = struct.Struct("<8f")
    vertices = bytearray(vertex.size * len(rows))
    for i, row in enumerate(rows):
        vertex.pack_into(vertices, i * vertex.size, *row[:3], *row[6:8], *row[3:6])
    files[stem + ".vertices"] = vertices
    files[stem + ".indices"] = struct.pack(f"<{len(indices)}{index_format}", *indices)
    used = [rows[i] for i in set(indices)]
    return {"vertices": stem + ".vertices", "indices": stem + ".indices",
            "indexType": "uint16" if index_format == "H" else "uint32",
            "minimum": [min(row[k] for row in used) for k in range(3)],
            "maximum": [max(row[k] for row in used) for k in range(3)]}


def output(parts, destination, rig=None, packed=False):
    wrap = {33071: "clamp", 33648: "mirroredrepeat", 10497: "repeat"}
    filters = {9728: "nearest", 9729: "linear"}
    mip = {9984: ("nearest", "nearest"), 9985: ("linear", "nearest"),
           9986: ("nearest", "linear"), 9987: ("linear", "linear")}
    images, textures, primitives = {}, [], []
    for rows, indices, data, sampler, opaque in parts:
        if data.startswith(b"\x89PNG\r\n\x1a\n"):
            ext = ".png"
        elif data.startswith(b"\xff\xd8\xff"):
            ext = ".jpg"
        else:
            raise ValueError("base-color texture must be PNG or JPEG")
        filename = hashlib.sha256(data).hexdigest() + ext
        images[filename] = data
        minimum = sampler.get("minFilter", 9729)
        descriptor = {"file": filename, "mag": filters[sampler.get("magFilter", 9729)],
                      "s": wrap[sampler.get("wrapS", 10497)], "t": wrap[sampler.get("wrapT", 10497)]}
        if minimum in mip:
            descriptor["min"], descriptor["mipmap"] = mip[minimum]
        else:
            descriptor["min"] = filters[minimum]
        if descriptor not in textures:
            textures.append(descriptor)
        part = (packed_geometry(rows, indices, len(primitives), images) if packed else
                {"vertices": rows, "indices": [i+1 for i in indices]})
        part.update(texture=textures.index(descriptor)+1, opaque=opaque, tint=sampler.get("tint", [1,1,1,1]))
        primitives.append(part)
    for name, data in images.items():
        (destination / name).write_bytes(data)
    helper = "tuascene3d_animation" if rig is not None else "tuascene3d_model"
    model_type = "SceneAnimatedModel" if rig is not None else "SceneStaticModel"
    module = [
        f'local loader = require("{helper}")',
        'local prefix = (...):gsub("%.", "/"):match("^(.*[/])") or ""',
        "local textures = " + lua(textures),
        "local parts = " + lua(primitives),
    ]
    arguments = "prefix, textures, parts"
    if rig is not None:
        module.append("local rig = " + lua(rig))
        arguments += ", rig"
    entry = "loadPackedV1" if packed else "load"
    module.extend([f"---@return {model_type}", "local function load()",
                   f"  return loader.{entry}({arguments})", "end", "return { load = load }"])
    (destination / "model.lua").write_text("\n".join(module) + "\n")
    return ["model.lua", *sorted(images)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("asset", help="project-relative .glb, .gltf or .obj")
    parser.add_argument("--up-axis", choices=["Y", "Z"], default="Y")
    parser.add_argument("--unit-scale", type=float, default=1.0)
    parser.add_argument("--fbx", choices=["three-0.185.1"])
    parser.add_argument("--animation", choices=["true", "false"], default="false")
    parser.add_argument("--packed", choices=["true", "false"], default="false")
    args = parser.parse_args()
    root = Path(os.environ["TUA_ASSET_PIPELINE_PROJECT_ROOT"])
    declared = map(Path, json.loads(os.environ["TUA_ASSET_PIPELINE_INPUTS"]))
    destination = Path(os.environ["TUA_ASSET_PIPELINE_OUTPUT_DIR"])
    inputs = Inputs(root, declared)
    manifest = {"version": 1, "outputs": [], "diagnostics": []}
    with tempfile.TemporaryDirectory() as temporary:
        convert(args, root, inputs, destination, manifest, Path(temporary))
    Path(os.environ["TUA_ASSET_PIPELINE_MANIFEST"]).write_text(json.dumps(manifest))


def convert(args, root, inputs, destination, manifest, temporary):
    try:
        path = inputs.resolve(root, args.asset)
        if path.suffix.lower() == ".fbx":
            gltf.require(args.fbx, "FBX requires the opt-in fbx converter profile")
            generated = temporary / "converted.gltf"
            result = subprocess.run(["node", str(Path(__file__).with_name("fbx.mjs")), str(path), str(generated)],
                                    capture_output=True, text=True)
            gltf.require(result.returncode == 0, result.stderr.strip() or "FBX conversion failed")
            path = generated
        elif args.fbx:
            raise ValueError("the fbx option applies only to FBX sources")
        decoder = {".glb": gltf, ".gltf": gltf, ".obj": obj}.get(path.suffix.lower())
        gltf.require(decoder, "expected a .glb, .gltf or .obj asset")
        rig = None
        if args.animation == "true":
            gltf.require(decoder is gltf, "animation requires glTF or GLB")
            parts, rig = gltf.process(path, inputs, animated=True)
        else:
            parts = decoder.process(path, inputs)
        if args.up_axis != "Y" or args.unit_scale != 1:
            gltf.require(decoder is obj, "units and up-axis overrides apply only to OBJ")
            gltf.require(math.isfinite(args.unit_scale) and args.unit_scale > 0, "expected positive finite unit scale")
            for rows, *_ in parts:
                for row in rows:
                    if args.up_axis == "Z":
                        row[1], row[2], row[4], row[5] = row[2], -row[1], row[5], -row[4]
                    row[:3] = [v * args.unit_scale for v in row[:3]]
        packed = args.packed == "true"
        gltf.require(not packed or rig is None, "packed output supports static models")
        manifest["outputs"] = output(parts, destination, rig, packed)
    except (ValueError, TypeError, KeyError, IndexError, OSError, RecursionError, struct.error) as error:
        manifest["diagnostics"].append({"severity": "error", "message": f"model import: {error}",
                                        "path": args.asset})


if __name__ == "__main__":
    main()
