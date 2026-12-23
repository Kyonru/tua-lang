"""Export the two Inca auto-tile layers alongside Tua's built-in level import."""

import json
import os
from pathlib import Path
import shutil


def layer_source(name, layer):
    size = int(layer["__gridSize"])
    dx = int(layer["__pxTotalOffsetX"])
    dy = int(layer["__pxTotalOffsetY"])
    opacity = float(layer["__opacity"]) if layer["visible"] else 0
    lines = [
        f"local {name}: Layer = {{",
        f"  size = {size},",
        "  tiles = {",
    ]
    # Preserve draw order, including multiple tiles at the same position.
    for tile in layer["autoLayerTiles"]:
        x, y = map(int, tile["px"])
        u, v = map(int, tile["src"])
        flip = int(tile["f"])
        alpha = opacity * float(tile["a"])
        lines.append(
            f"    {{ x = {x + dx}, y = {y + dy}, u = {u}, v = {v}, flip = {flip}, alpha = {alpha:g} }},"
        )
    lines.extend(["  },", "}"])
    return "\n".join(lines)


def main():
    maps = Path("maps")
    output = Path(os.environ["TUA_ASSET_PIPELINE_OUTPUT_DIR"])
    manifest = Path(os.environ["TUA_ASSET_PIPELINE_MANIFEST"])
    config = json.loads((maps / "entities.json").read_text(encoding="utf-8"))["ldtk"]
    project = json.loads((maps / "Entities.ldtk").read_text(encoding="utf-8"))
    level = next(entry for entry in project["levels"] if entry["identifier"] == config["level"])
    layers = {layer["__identifier"]: layer for layer in level["layerInstances"]}
    color = bytes.fromhex(level["__bgColor"].lstrip("#"))
    source = [
        "type Tile = { x: number, y: number, u: number, v: number, flip: number, alpha: number }",
        "export type Layer = { size: number, tiles: { Tile } }",
    ]
    outputs = ["layers.tua", "LICENSE.txt"]
    shutil.copyfile(maps / "LICENSE.txt", output / "LICENSE.txt")

    # Only copy the two declared atlases. Map-supplied paths never select files.
    for name, identifier, atlas in [
        ("background", "Bg", "atlas/Inca_back2_by_Kronbits.png"),
        ("walls", "Collisions", "atlas/Inca_front_by_Kronbits-extended.png"),
    ]:
        layer = layers[identifier]
        if layer["__tilesetRelPath"] != atlas:
            raise ValueError(f"{identifier} must use {atlas}")
        source.append(layer_source(name, layer))
        shutil.copyfile(maps / atlas, output / f"{name}.png")
        outputs.append(f"{name}.png")

    r, g, b = color
    source.append(
        f"return {{ background = background, walls = walls, color = {{ {r}, {g}, {b} }} }}"
    )
    (output / "layers.tua").write_text("\n".join(source) + "\n", encoding="utf-8")
    manifest.write_text(json.dumps({"version": 1, "outputs": outputs}), encoding="utf-8")


if __name__ == "__main__":
    main()
