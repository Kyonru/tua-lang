"""Extract one Prototype Kit GLB and adapt its UV metadata for Tua."""
import argparse
import json
from pathlib import Path
import struct
from zipfile import ZipFile


def prepare_glb(source: bytes) -> bytes:
    magic, version, size, json_size, chunk_type = struct.unpack_from("<4sIII4s", source)
    if (magic, version, size, chunk_type) != (b"glTF", 2, len(source), b"JSON"):
        raise ValueError("expected a GLB 2.0 file with a JSON chunk")
    doc = json.loads(source[20:20 + json_size])
    transform_name = "KHR_texture_transform"
    for material in doc["materials"]:
        texture = material.get("pbrMetallicRoughness", {}).get("baseColorTexture")
        if not texture:
            continue
        extensions = texture.get("extensions", {})
        if transform_name not in extensions:
            continue
        if extensions[transform_name] != {"texCoord": 0} or texture.get("texCoord", 0) != 0:
            raise ValueError("the base-color texture has a custom transform; bake its UVs first")
        del extensions[transform_name]
        if not extensions:
            del texture["extensions"]

    # The two chosen files use the extension only on their base-color texture.
    data = json.dumps(doc, separators=(",", ":")).encode()
    if f'"{transform_name}":'.encode() not in data:
        for key in ("extensionsUsed", "extensionsRequired"):
            if transform_name in doc.get(key, []):
                doc[key].remove(transform_name)
                if not doc[key]:
                    del doc[key]
        data = json.dumps(doc, separators=(",", ":")).encode()
    data += b" " * (-len(data) % 4)

    binary_chunks = source[20 + json_size:]
    header = struct.pack(
        "<4sIII4s", magic, version, 20 + len(data) + len(binary_chunks), len(data), chunk_type
    )
    return header + data + binary_chunks


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("model", choices=["crate-color", "figurine"])
    args = parser.parse_args()
    model = f"{args.model}.glb"
    prefix = "Models/GLB format/"
    output = Path("models")
    textures = output / "Textures"
    textures.mkdir(parents=True, exist_ok=True)
    with ZipFile(args.archive) as archive:
        (output / model).write_bytes(prepare_glb(archive.read(prefix + model)))
        (textures / "colormap.png").write_bytes(archive.read(prefix + "Textures/colormap.png"))
        license_lines = archive.read("License.txt").decode("utf-8").splitlines()
        license_text = "\n".join(line.rstrip() for line in license_lines).strip("\n")
        (output / "License.txt").write_text(license_text + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
