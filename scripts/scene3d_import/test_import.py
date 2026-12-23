import copy
import json
from pathlib import Path
import struct
import tempfile
import unittest

import gltf
import obj
from import_model import Inputs, output, packed_geometry

FIXTURE = Path(__file__).resolve().parents[2] / "examples/3d/scene3d-model/models/crate.glb"


class ModelImport(unittest.TestCase):
    def test_packed_geometry_layout_and_index_width(self):
        row = [2., 3., 5., 0., 1., 0., .25, .75]
        for last, key, code in ((65535, "uint16", "H"), (65536, "uint32", "I")):
            files = {}
            part = packed_geometry([row] * (last + 1), [0, last, 1], 0, files)
            self.assertEqual(part["indexType"], key)
            self.assertEqual(struct.unpack("<3" + code, files[part["indices"]]), (0, last, 1))
            self.assertEqual(struct.unpack_from("<8f", files[part["vertices"]]),
                             (2., 3., 5., .25, .75, 0., 1., 0.))
            self.assertEqual(part["minimum"], part["maximum"])

    def test_untextured_primitive(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            doc, binary = gltf.load_container(FIXTURE)
            primitive = doc["meshes"][0]["primitives"][0]
            primitive.pop("material")
            del primitive["attributes"]["TEXCOORD_0"]
            doc["buffers"][0]["uri"] = "mesh.bin"
            path = root / "mesh.gltf"
            path.write_text(json.dumps(doc))
            buffer = root / "mesh.bin"
            buffer.write_bytes(binary)
            rows, _, image, sampler, opaque = gltf.process(path, Inputs(root, [path, buffer]))[0]
            self.assertEqual(rows[0][6:], [0., 0.])
            self.assertEqual(image, gltf.WHITE_PIXEL)
            self.assertEqual(sampler["tint"], [1, 1, 1, 1])
            self.assertTrue(opaque)

    def test_identity_base_color_transform_preserves_uvs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            doc, binary = gltf.load_container(FIXTURE)
            buffer = root / "mesh.bin"
            buffer.write_bytes(binary)
            doc["buffers"][0]["uri"] = buffer.name
            path = root / "mesh.gltf"
            inputs = Inputs(root, [path, buffer])
            path.write_text(json.dumps(doc))
            expected = gltf.process(path, inputs)

            texture = doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]
            doc["extensionsUsed"] = ["KHR_texture_transform"]
            for transform in ({}, {"texCoord": 0}, {"offset": [0, 0], "scale": [1, 1], "rotation": 0}):
                with self.subTest(transform=transform):
                    texture["extensions"] = {"KHR_texture_transform": transform}
                    path.write_text(json.dumps(doc))
                    self.assertEqual(gltf.process(path, inputs), expected)

            for transform in ({"offset": [0, 1]}, {"scale": [2, 1]}, {"rotation": 0.1},
                              {"texCoord": 1}, {"texCoord": False}, {"offset": [False, 0]}, None):
                with self.subTest(transform=transform):
                    texture["extensions"] = {"KHR_texture_transform": transform}
                    path.write_text(json.dumps(doc))
                    with self.assertRaisesRegex(ValueError, "bake any UV transform"):
                        gltf.process(path, inputs)

    def test_glb_sidecar_and_obj_equivalence(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "crate.glb"
            source.write_bytes(FIXTURE.read_bytes())
            doc, binary = gltf.load_container(source)
            expected = gltf.process(source, Inputs(root, [source]))
            rows, indices, image, _, _ = expected[0]
            self.assertEqual((len(rows), len(indices)), (24, 36))
            self.assertEqual((min(r[1] for r in rows), max(r[1] for r in rows)), (0, 1))
            sidecar = root / "crate.bin"
            sidecar.write_bytes(binary)
            png = root / "latch.png"
            png.write_bytes(image)
            doc["buffers"][0]["uri"] = sidecar.name
            doc["images"] = [{"uri": png.name}]
            external = root / "crate.gltf"
            external.write_text(json.dumps(doc))
            allowed = Inputs(root, [sidecar, png, external])
            self.assertEqual(expected, gltf.process(external, allowed))
            with self.assertRaisesRegex(ValueError, "declared pipeline inputs"):
                gltf.process(external, Inputs(root, [external, sidecar]))
            for change in ({"skins": [{}]}, {"animations": [{}]}, {"extensionsRequired": ["test"]}):
                external.write_text(json.dumps({**doc, **change}))
                with self.assertRaises(ValueError):
                    gltf.process(external, allowed)
            bad = copy.deepcopy(doc)
            bad["accessors"][0]["count"] += 1
            external.write_text(json.dumps(bad))
            with self.assertRaisesRegex(ValueError, "accessor"):
                gltf.process(external, allowed)
            external.write_text(json.dumps(doc))
            first_outputs = output(expected, root)
            png.write_bytes(image + b"changed")
            self.assertNotEqual(output(gltf.process(external, allowed), root), first_outputs)

            obj_path, mtl = root / "crate.obj", root / "crate.mtl"
            def record(tag, values):
                return tag + " " + " ".join(map(str, values))
            lines = ["mtllib crate.mtl", "usemtl Crate"]
            for row in rows:
                lines.extend([record("v", row[:3]), record("vn", row[3:6]), record("vt", (row[6], 1-row[7]))])
            for i in range(0, len(rows), 4):
                lines.append(record("f", [f"{j}/{j}/{j}" for j in range(i+1, i+5)]))
            obj_path.write_text("\n".join(lines))
            mtl.write_text("newmtl Crate\nmap_Kd latch.png\n")
            actual = obj.process(obj_path, Inputs(root, [obj_path, mtl, png]))
            self.assertEqual(actual[0][:2], expected[0][:2])


if __name__ == "__main__":
    unittest.main()
