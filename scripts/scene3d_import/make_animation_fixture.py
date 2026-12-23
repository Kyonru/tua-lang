"""Regenerate the hinged and weighted test rig from the example crate."""
import json
import math
from pathlib import Path
import struct

from gltf import load_container

EXAMPLES = Path(__file__).resolve().parents[2] / "examples" / "3d"


def build():
    doc, buffer = load_container(EXAMPLES / "scene3d-model/models/crate.glb")
    buffer = bytearray(buffer)

    def accessor(kind, component, fmt, values):
        buffer.extend(bytes(-len(buffer) % 4))
        offset = len(buffer)
        for value in values:
            buffer.extend(struct.pack("<" + fmt, *value))
        view = len(doc["bufferViews"])
        doc["bufferViews"].append(dict(buffer=0, byteOffset=offset, byteLength=len(buffer)-offset))
        doc["accessors"].append(dict(bufferView=view, componentType=component, count=len(values), type=kind))
        return len(doc["accessors"]) - 1

    attributes = doc["meshes"][0]["primitives"][0]["attributes"]
    count = doc["accessors"][attributes["POSITION"]]["count"]
    attributes["JOINTS_0"] = accessor("VEC4", 5121, "4B", [[0,1,0,0]] * count)
    attributes["WEIGHTS_0"] = accessor("VEC4", 5126, "4f", [[0.25,0.75,0,0]] * count)
    doc["nodes"] = [
        dict(name="root", children=[1,2,4]),
        dict(name="hinge", mesh=0, translation=[0,1,0], scale=[1,0.15,1]),
        dict(name="base", children=[3]),
        dict(name="hand", translation=[0,0.25,0]),
        dict(name="body", mesh=0, skin=0),
    ]
    doc["scenes"] = [dict(nodes=[0])]
    identity = [1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]
    inverse = identity.copy()
    inverse[13] = -0.25
    binds = accessor("MAT4", 5126, "16f", [identity, inverse])
    doc["skins"] = [dict(joints=[2,3], inverseBindMatrices=binds)]
    times = accessor("SCALAR", 5126, "f", [[0],[1]])
    doc["accessors"][times].update(min=[0], max=[1])
    rotation = accessor("VEC4", 5126, "4f", [[0,0,0,1],[math.sqrt(0.5),0,0,math.sqrt(0.5)]])
    move = accessor("VEC3", 5126, "3f", [[0,0.25,0],[1,0.25,0]])
    def clip(name, node, path, output):
        return dict(name=name, samplers=[dict(input=times, output=output, interpolation="LINEAR")],
                    channels=[dict(sampler=0, target=dict(node=node, path=path))])
    doc["animations"] = [clip("open", 1, "rotation", rotation), clip("reach", 3, "translation", move)]
    doc["buffers"] = [dict(byteLength=len(buffer))]
    header = json.dumps(doc, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    buffer.extend(bytes(-len(buffer) % 4))
    chunks = struct.pack("<I4s",len(header),b"JSON") + header + struct.pack("<I4s",len(buffer),b"BIN\0") + buffer
    return struct.pack("<4sII", b"glTF", 2, 12+len(chunks)) + chunks


if __name__ == "__main__":
    (EXAMPLES / "scene3d-animation/models/rig.glb").write_bytes(build())
