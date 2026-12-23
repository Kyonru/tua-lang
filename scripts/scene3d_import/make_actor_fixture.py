"""Create the original two-bone, cutout zombie for the instance playback example."""
import binascii
import json
from pathlib import Path
import struct
import zlib

OUT = Path(__file__).resolve().parents[2] / "examples/3d/scene3d-actors/models/zombie.glb"


def build():
    binary = bytearray()
    doc = dict(asset={"version":"2.0"}, scene=0, scenes=[{"nodes":[0]}], bufferViews=[], accessors=[])

    def view(data):
        binary.extend(bytes(-len(binary) % 4))
        doc["bufferViews"].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data)))
        binary.extend(data)
        return len(doc["bufferViews"]) - 1

    def attr(kind, component, fmt, rows):
        data = b"".join(struct.pack("<"+fmt, *r) for r in rows)
        doc["accessors"].append(dict(bufferView=view(data), type=kind, componentType=component, count=len(rows)))
        return len(doc["accessors"]) - 1

    palette = {".":(0,0,0,0),"G":(128,173,92,255),"g":(69,110,69,255),
               "X":(47,41,47,255),"r":(227,92,71,255),"B":(56,92,120,255)}
    art = ["..GGGG..","..GXXr..","..ggGg..",".BBBBBGG","g.BBBB..","..BBBB..","..gg.g..","..XX.X.."]
    def chunk(kind, data):
        return struct.pack(">I",len(data))+kind+data+struct.pack(">I",binascii.crc32(kind+data))
    pixels = b"".join(b"\0"+b"".join(bytes(palette[c]) for c in row) for row in art)
    png = (b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">2I5B",8,8,8,6,0,0,0))
           +chunk(b"IDAT",zlib.compress(pixels))+chunk(b"IEND",b""))
    doc["images"] = [dict(bufferView=view(png),mimeType="image/png")]
    doc["samplers"] = [dict(minFilter=9728,magFilter=9728,wrapS=33071,wrapT=33071)]
    doc["textures"] = [dict(source=0,sampler=0)]
    doc["materials"] = [dict(alphaMode="MASK",doubleSided=True,pbrMetallicRoughness={"baseColorTexture":{"index":0}})]
    # One quad per opaque pixel. The outstretched hand and right leg each follow a joint.
    points, tex, joints, indices = [], [], [], []
    for row, line in enumerate(art):
        for col, color in enumerate(line):
            if color == ".":
                continue
            base = len(points)
            joint = 1 if row == 3 and col >= 6 else 2 if row >= 6 and col >= 4 else 0
            for dx,dy in [(0,0),(1,0),(1,1),(0,1)]:
                points.append(((col+dx-4)/4,(8-row-dy)/4,0))
                tex.append(((col+0.5)/8,(row+0.5)/8))
                joints.append((joint,0,0,0))
            indices.extend((base+i,) for i in (0,1,2,0,2,3))
    n = len(points)
    attributes = dict(POSITION=attr("VEC3",5126,"3f",points), NORMAL=attr("VEC3",5126,"3f",[(0,0,-1)]*n),
                      TEXCOORD_0=attr("VEC2",5126,"2f",tex), JOINTS_0=attr("VEC4",5121,"4B",joints),
                      WEIGHTS_0=attr("VEC4",5126,"4f",[(1,0,0,0)]*n))
    doc["accessors"][attributes["POSITION"]].update(min=list(map(min,zip(*points))), max=list(map(max,zip(*points))))
    doc["meshes"] = [dict(primitives=[dict(attributes=attributes, material=0, indices=attr("SCALAR",5123,"H",indices))])]
    doc["nodes"] = [dict(name="Actor",children=[1,4]),dict(name="Body",children=[2,3]),
                    dict(name="Hand"),dict(name="Leg"),dict(name="Sprite",mesh=0,skin=0)]
    doc["skins"] = [dict(joints=[1,2,3])]
    times = attr("SCALAR",5126,"f",[(0,),(0.5,),(1,)])
    doc["accessors"][times].update(min=[0],max=[1])
    doc["animations"] = []
    for name,node,offset in [("walk",3,(0,.2,.1)),("attack",2,(.4,.1,-.2))]:
        output = attr("VEC3",5126,"3f",[(0,0,0),offset,(0,0,0)])
        doc["animations"].append(dict(name=name,samplers=[dict(input=times,output=output)],
                                      channels=[dict(sampler=0,target=dict(node=node,path="translation"))]))
    doc["buffers"] = [dict(byteLength=len(binary))]
    header = json.dumps(doc,separators=(",",":")).encode()
    header += b" " * (-len(header)%4)
    binary.extend(bytes(-len(binary)%4))
    chunks = struct.pack("<I4s",len(header),b"JSON")+header+struct.pack("<I4s",len(binary),b"BIN\0")+binary
    return struct.pack("<4sII",b"glTF",2,len(chunks)+12)+chunks


if __name__ == "__main__":
    OUT.write_bytes(build())
