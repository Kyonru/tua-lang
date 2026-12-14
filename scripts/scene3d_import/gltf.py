"""Decode the textured, indexed triangle profile of glTF 2.0 at build time."""
import base64
import json
import math
import struct
from urllib.parse import unquote, urlsplit


WHITE_PIXEL = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC")

def require(condition, message):
    if not condition:
        raise ValueError(message)


def item(sequence, index, label):
    require(type(index) is int and 0 <= index < len(sequence), f"invalid {label} index {index}")
    return sequence[index]


def uri_bytes(uri, directory, inputs):
    if uri.startswith("data:"):
        header, data = uri.split(",", 1)
        require(header.endswith(";base64"), "only base64 data URIs are supported")
        return base64.b64decode(data, validate=True)
    url = urlsplit(uri)
    require(not any((url.scheme, url.netloc, url.query, url.fragment)), "expected a relative asset URI")
    return inputs.read(directory, unquote(url.path))


def load_container(path):
    data = path.read_bytes()
    if path.suffix.lower() == ".gltf":
        return json.loads(data), None
    magic, version, length = struct.unpack_from("<4sII", data)
    require((magic, version, length) == (b"glTF", 2, len(data)), "invalid GLB 2 header")
    offset, document, binary = 12, None, None
    while offset < length:
        size, kind = struct.unpack_from("<I4s", data, offset)
        end = offset + 8 + size
        require(size % 4 == 0 and end <= length, "invalid GLB chunk length")
        chunk = data[offset + 8:end]
        if offset == 12:
            require(kind == b"JSON", "expected JSON as first GLB chunk")
            document = json.loads(chunk)
        elif kind == b"BIN\0":
            require(binary is None, "duplicate GLB binary chunk")
            binary = chunk
        elif kind == b"JSON":
            raise ValueError("duplicate GLB JSON chunk")
        offset = end
    require(document is not None, "missing GLB document")
    return document, binary


def vector(values, count, label):
    require(len(values) == count and all(type(x) in (float, int) and math.isfinite(x)
            for x in values), f"invalid {label}")
    return values


def multiply(a, b):
    return [sum(a[k * 4 + row] * b[col * 4 + k] for k in range(4))
            for col in range(4) for row in range(4)]


IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]


def matrix(node):
    if "matrix" in node:
        require(not any(k in node for k in ("rotation", "translation", "scale")), "matrix mixed with TRS")
        m = vector(node["matrix"], 16, "node matrix")
        require(m[3::4] == [0, 0, 0, 1], "expected affine node matrix")
        return m
    x, y, z, w = vector(node.get("rotation", [0, 0, 0, 1]), 4, "rotation")
    require(abs(x*x + y*y + z*z + w*w - 1) < 1e-4, "expected unit quaternion")
    sx, sy, sz = vector(node.get("scale", [1, 1, 1]), 3, "scale")
    t = vector(node.get("translation", [0, 0, 0]), 3, "translation")
    return [sx*(1-2*(y*y+z*z)), sx*2*(x*y+z*w), sx*2*(x*z-y*w), 0,
            sy*2*(x*y-z*w), sy*(1-2*(x*x+z*z)), sy*2*(y*z+x*w), 0,
            sz*2*(x*z+y*w), sz*2*(y*z-x*w), sz*(1-2*(x*x+y*y)), 0, *t, 1]


def cross(a, b):
    return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]


def uses_plain_base_color_uvs(ref):
    tex_coord = ref.get("texCoord", 0)
    if type(tex_coord) is not int or tex_coord != 0:
        return False
    extensions = ref.get("extensions", {})
    if not extensions:
        return True
    if not isinstance(extensions, dict) or set(extensions) != {"KHR_texture_transform"}:
        return False
    transform = extensions["KHR_texture_transform"]
    if not isinstance(transform, dict) or transform.keys() - {"offset", "rotation", "scale", "texCoord"}:
        return False

    offset = transform.get("offset", [0, 0])
    scale = transform.get("scale", [1, 1])
    rotation = transform.get("rotation", 0)
    override = transform.get("texCoord", 0)
    return (
        type(override) is int and override == 0
        and type(rotation) in (int, float) and rotation == 0
        and isinstance(offset, list) and offset == [0, 0]
        and isinstance(scale, list) and scale == [1, 1]
        and all(type(value) in (int, float) for value in offset + scale)
    )


def process(path, inputs, animated=False):
    doc, binary = load_container(path)
    require(doc["asset"]["version"] == "2.0", "expected glTF 2.0")
    require(not doc.get("extensionsRequired"), f"unsupported required extensions: {doc.get('extensionsRequired')}")
    require(animated or (not doc.get("animations") and not doc.get("skins")), "static profile excludes animations and skins")
    buffers = []
    for i, desc in enumerate(doc.get("buffers", [])):
        data = uri_bytes(desc["uri"], path.parent, inputs) if "uri" in desc else binary
        length = desc["byteLength"]
        require(type(length) is int and length >= 0 and data is not None and len(data) >= length,
                f"invalid buffer {i} length")
        require("uri" in desc or (i == 0 and len(data)-length <= 3), "invalid GLB binary buffer")
        buffers.append(memoryview(data)[:length])

    def view(index):
        desc = item(doc["bufferViews"], index, "bufferView")
        data = item(buffers, desc["buffer"], "buffer")
        start, size = desc.get("byteOffset", 0), desc["byteLength"]
        require(type(start) is int and type(size) is int and start >= 0 and size > 0
                and start + size <= len(data), f"invalid bufferView {index} range")
        return data[start:start + size], desc

    def accessor(index, kind, formats, normalized=False):
        desc = item(doc["accessors"], index, "accessor")
        require(desc["type"] == kind and desc["componentType"] in formats
                and not desc.get("sparse") and (normalized or not desc.get("normalized")), f"unsupported accessor {index}")
        if normalized:
            require(bool(desc.get("normalized")) == (desc["componentType"] != 5126),
                    f"integer skin weights must be normalized and float weights unnormalized: {index}")
        data, layout = view(desc["bufferView"])
        count = {"VEC3": 3, "VEC2": 2, "VEC4": 4, "SCALAR": 1, "MAT4": 16}[kind]
        fmt = struct.Struct("<" + formats[desc["componentType"]] * count)
        step, offset, n = layout.get("byteStride", fmt.size), desc.get("byteOffset", 0), desc["count"]
        require(all(type(v) is int for v in (offset, step, n)) and offset >= 0 and step >= fmt.size
                and n > 0 and offset + step*(n-1) + fmt.size <= len(data), f"invalid accessor {index} range")
        values = [fmt.unpack_from(data, offset + i * step) for i in range(n)]
        if desc.get("normalized"):
            denominator = {5121: 255, 5123: 65535}[desc["componentType"]]
            return [tuple(v/denominator for v in row) for row in values]
        return values

    images, primitives, visited = {}, [], set()

    def material_for(primitive):
        if "material" in primitive:
            return item(doc.get("materials", []), primitive["material"], "material")
        return {}

    def texture(primitive):
        material = material_for(primitive)
        pbr = material.get("pbrMetallicRoughness", {})
        ref = pbr.get("baseColorTexture")
        tint = vector(pbr.get("baseColorFactor", [1]*4), 4, "base-color multiplier")
        require(all(0 <= v <= 1 for v in tint), "invalid base-color multiplier")
        require(material.get("alphaMode", "OPAQUE") in ("OPAQUE", "MASK")
                and material.get("alphaCutoff", 0.5) == 0.5, "unsupported alpha mode or cutoff")
        if ref is None:
            return WHITE_PIXEL, {"tint": tint}, material.get("alphaMode", "OPAQUE") == "OPAQUE"
        require(uses_plain_base_color_uvs(ref),
                "expected an untransformed TEXCOORD_0 base-color texture; bake any UV transform into TEXCOORD_0")
        tex = item(doc["textures"], ref["index"], "texture")
        source = tex["source"]
        image = item(doc["images"], source, "image")
        if source not in images:
            images[source] = (uri_bytes(image["uri"], path.parent, inputs) if "uri" in image
                              else bytes(view(image["bufferView"])[0]))
        sampler = item(doc["samplers"], tex["sampler"], "sampler") if "sampler" in tex else {}
        return images[source], dict(sampler, tint=tint), material.get("alphaMode", "OPAQUE") == "OPAQUE"

    rig = {"nodes": [], "parts": [], "skins": [], "clips": []}
    node_ids = {}

    def visit(index, parent, parent_id=0):
        node = item(doc["nodes"], index, "node")
        require(index not in visited, f"node {index} appears twice or forms a cycle")
        visited.add(index)
        m = multiply(parent, matrix(node))
        node_id = len(node_ids) + 1
        node_ids[index] = node_id
        if animated:
            record = {"parent": parent_id, "name": node.get("name", f"node_{index}")}
            if "matrix" in node:
                record["matrix"] = node["matrix"]
            else:
                record.update(t=node.get("translation", [0,0,0]), r=node.get("rotation", [0,0,0,1]),
                              s=node.get("scale", [1,1,1]))
            rig["nodes"].append(record)
        if "mesh" in node:
            mesh = item(doc["meshes"], node["mesh"], "mesh")
            cols = [m[i:i+3] for i in (0, 4, 8)]
            co = [cross(cols[1], cols[2]), cross(cols[2], cols[0]), cross(cols[0], cols[1])]
            det = sum(a*b for a, b in zip(cols[0], co[0]))
            require(det != 0, f"singular transform on mesh node {index}")
            for pr in mesh["primitives"]:
                require(pr.get("mode", 4) == 4 and not pr.get("targets"), "expected static triangles")
                attr = pr["attributes"]
                require(not any(k.startswith("COLOR_") or (k.startswith(("JOINTS_", "WEIGHTS_"))
                            and (not animated or k not in ("JOINTS_0", "WEIGHTS_0"))) for k in attr),
                        "unsupported vertex colors or skin attributes")
                positions = accessor(attr["POSITION"], "VEC3", {5126: "f"})
                normals = accessor(attr["NORMAL"], "VEC3", {5126: "f"})
                if "TEXCOORD_0" in attr:
                    uv = accessor(attr["TEXCOORD_0"], "VEC2", {5126: "f"})
                else:
                    pbr = material_for(pr).get("pbrMetallicRoughness", {})
                    require("baseColorTexture" not in pbr, "textured primitive needs TEXCOORD_0")
                    uv = [(0., 0.)] * len(positions)
                require(len(positions) == len(normals) == len(uv), "mismatched vertex counts")
                indices = ([v[0] for v in accessor(pr["indices"], "SCALAR", {5121:"B",5123:"H",5125:"I"})]
                           if "indices" in pr else list(range(len(positions))))
                require(len(indices) % 3 == 0 and max(indices) < len(positions), "invalid triangle indices")
                rows = []
                for pos, norm, coords in zip(positions, normals, uv):
                    p = [m[12+j] + sum(cols[k][j]*pos[k] for k in range(3)) for j in range(3)]
                    n = [sum(co[k][j]*norm[k] for k in range(3))/det for j in range(3)]
                    length = math.hypot(*n)
                    require(length > 0, "zero vertex normal")
                    rows.append(vector([*p, *(v/length for v in n), *coords], 8, "vertex"))
                if animated:
                    rows = [vector([*p, *n, *u], 8, "vertex") for p, n, u in zip(positions, normals, uv)]
                    part = {"node": node_id}
                    if "skin" in node:
                        skin = item(doc["skins"], node["skin"], "skin")
                        joints = accessor(attr["JOINTS_0"], "VEC4", {5121:"B", 5123:"H"})
                        weights = accessor(attr["WEIGHTS_0"], "VEC4", {5121:"B", 5123:"H", 5126:"f"}, True)
                        require(len(joints) == len(rows) == len(weights), "mismatched skin vertex counts")
                        part["skin"] = node["skin"]+1
                        for row, joint, weight in zip(rows, joints, weights):
                            require(all(j < len(skin["joints"]) for j in joint), "joint outside skin palette")
                            total = sum(weight)
                            require(all(math.isfinite(w) and w >= 0 for w in weight) and total > 0,
                                    "invalid skin weights")
                            row.extend(j+1 for j in joint)
                            row.extend(w/total for w in weight)
                    rig["parts"].append(part)
                elif det < 0:
                    indices[1::3], indices[2::3] = indices[2::3], indices[1::3]
                primitives.append((rows, indices, *texture(pr)))
        for child in node.get("children", []):
            visit(child, m, node_id)

    scene = item(doc.get("scenes", []), doc.get("scene", 0), "scene")
    for node in scene.get("nodes", []):
        visit(node, IDENTITY)
    require(primitives, "scene contains no textured triangle primitives")
    if not animated:
        return primitives
    for skin in doc.get("skins", []):
        joints = [node_ids[j] for j in skin["joints"]]
        require(joints and len(set(joints)) == len(joints), "invalid skin joint list")
        inverse = (accessor(skin["inverseBindMatrices"], "MAT4", {5126:"f"})
                   if "inverseBindMatrices" in skin else [IDENTITY]*len(joints))
        require(len(inverse) == len(joints), "inverse bind matrix count differs from joint count")
        rig["skins"].append({"joints": joints, "inverse": [vector(m, 16, "inverse bind") for m in inverse]})
    names = set()
    for index, animation in enumerate(doc.get("animations", [])):
        name = animation.get("name", f"clip_{index}")
        require(name and name not in names, "clip names must be unique")
        names.add(name)
        clip = {"name": name, "duration": 0, "tracks": []}
        targets = set()
        for channel in animation["channels"]:
            sampler = item(animation["samplers"], channel["sampler"], "animation sampler")
            mode = sampler.get("interpolation", "LINEAR")
            require(mode in ("LINEAR", "STEP"), f"{name}: unsupported interpolation {mode}")
            target = channel["target"]
            node = node_ids[target["node"]]
            prop = {"translation":"t", "rotation":"r", "scale":"s"}.get(target["path"])
            require(prop and (node, prop) not in targets and "matrix" not in rig["nodes"][node-1],
                    f"{name}: invalid or duplicate node track")
            targets.add((node, prop))
            times = [t[0] for t in accessor(sampler["input"], "SCALAR", {5126:"f"})]
            require(times[0] >= 0 and all(math.isfinite(t) for t in times)
                    and all(a < b for a,b in zip(times, times[1:])), f"{name}: invalid key times")
            values = accessor(sampler["output"], "VEC4" if prop == "r" else "VEC3", {5126:"f"})
            require(len(times) == len(values), f"{name}: key count mismatch")
            for v in values:
                vector(v, 4 if prop == "r" else 3, "key value")
                if prop == "r":
                    require(abs(math.hypot(*v)-1) < 1e-4, f"{name}: invalid rotation key")
            clip["duration"] = max(clip["duration"], times[-1])
            clip["tracks"].append(dict(node=node, property=prop, mode=mode, times=times, values=values))
        rig["clips"].append(clip)
    return primitives, rig
