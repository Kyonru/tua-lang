import copy
import json
from pathlib import Path
import tempfile
import unittest

import gltf
import obj
from import_model import Inputs, output

FIXTURE = Path(__file__).resolve().parents[2] / "examples/scene3d-model/models/crate.glb"


class ModelImport(unittest.TestCase):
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
