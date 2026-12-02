"""Generate a packaged Scene3D mesh module and its base-color textures."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import struct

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
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, (list, tuple)):
        return "{" + ",".join(lua(v) for v in value) + "}"
    if isinstance(value, dict):
        return "{" + ",".join(k + "=" + lua(v) for k, v in value.items()) + "}"
    return json.dumps(value, allow_nan=False)


def output(parts, destination):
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
        primitives.append({"vertices": rows, "indices": [i+1 for i in indices],
                           "texture": textures.index(descriptor)+1, "opaque": opaque})
    for name, data in images.items():
        (destination / name).write_bytes(data)
    module = ('local loader = require("tuascene3d_model")\n'
              'local prefix = (...):gsub("%.", "/"):match("^(.*[/])") or ""\n'
              'local textures = ' + lua(textures) + '\nlocal parts = ' + lua(primitives) +
              '\nreturn { load = function() return loader.load(prefix, textures, parts) end }\n')
    (destination / "model.lua").write_text(module)
    return ["model.lua", *sorted(images)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("asset", help="project-relative .glb, .gltf or .obj")
    parser.add_argument("--up-axis", choices=["Y", "Z"], default="Y")
    parser.add_argument("--unit-scale", type=float, default=1.0)
    args = parser.parse_args()
    root = Path(os.environ["TUA_ASSET_PIPELINE_PROJECT_ROOT"])
    declared = map(Path, json.loads(os.environ["TUA_ASSET_PIPELINE_INPUTS"]))
    destination = Path(os.environ["TUA_ASSET_PIPELINE_OUTPUT_DIR"])
    inputs = Inputs(root, declared)
    manifest = {"version": 1, "outputs": [], "diagnostics": []}
    try:
        path = inputs.resolve(root, args.asset)
        decoder = {".glb": gltf, ".gltf": gltf, ".obj": obj}.get(path.suffix.lower())
        gltf.require(decoder, "expected a .glb, .gltf or .obj asset")
        parts = decoder.process(path, inputs)
        if args.up_axis != "Y" or args.unit_scale != 1:
            gltf.require(decoder is obj, "units and up-axis overrides apply only to OBJ")
            gltf.require(math.isfinite(args.unit_scale) and args.unit_scale > 0, "expected positive finite unit scale")
            for rows, *_ in parts:
                for row in rows:
                    if args.up_axis == "Z":
                        row[1], row[2], row[4], row[5] = row[2], -row[1], row[5], -row[4]
                    row[:3] = [v * args.unit_scale for v in row[:3]]
        manifest["outputs"] = output(parts, destination)
    except (ValueError, TypeError, KeyError, IndexError, OSError, RecursionError, struct.error) as error:
        manifest["diagnostics"].append({"severity": "error", "message": f"model import: {error}",
                                        "path": args.asset})
    Path(os.environ["TUA_ASSET_PIPELINE_MANIFEST"]).write_text(json.dumps(manifest))


if __name__ == "__main__":
    main()
