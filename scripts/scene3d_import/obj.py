"""Static Wavefront geometry with independent UV/normal indices and diffuse maps."""
import math
import shlex
from gltf import cross, require, vector


def lines(data):
    for number, line in enumerate(data.decode("utf-8-sig").splitlines(), 1):
        parts = shlex.split(line, comments=True)
        if parts:
            yield number, parts[0], parts[1:]


def process(path, inputs):
    positions, texcoords, normals, materials, groups = [], [], [], {}, {}
    current = None
    for line, op, args in lines(path.read_bytes()):
        try:
            if op == "v":
                positions.append(vector(list(map(float, args)), 3, "position"))
            elif op == "vt":
                u, v = vector(list(map(float, args)), 2, "UV")
                texcoords.append((u, 1-v))
            elif op == "vn":
                n = vector(list(map(float, args)), 3, "normal")
                length = math.hypot(*n)
                require(length > 0, "zero normal")
                normals.append([x/length for x in n])
            elif op == "mtllib":
                for name in args:
                    mtl = inputs.resolve(path.parent, name)
                    active = None
                    for ln, key, values in lines(mtl.read_bytes()):
                        if key == "newmtl":
                            active = " ".join(values)
                            require(active not in materials, f"duplicate material {active}")
                            materials[active] = None
                        elif key == "map_Kd":
                            require(active is not None and values and not values[0].startswith("-"),
                                    f"{mtl.name}:{ln} expected a diffuse texture path")
                            materials[active] = inputs.read(mtl.parent, " ".join(values))
                        elif key in ("d", "Tr"):
                            require(float(values[0]) == (1 if key == "d" else 0), "unsupported transparency")
                        elif key == "Kd":
                            require(list(map(float, values)) == [1, 1, 1], "unsupported diffuse multiplier")
            elif op == "usemtl":
                current = " ".join(args)
            elif op == "f":
                require(materials.get(current), "face needs a material with map_Kd")
                rows, indices, known = groups.setdefault(current, ([], [], {}))
                face = []
                for corner in args:
                    fields = corner.split("/")
                    require(len(fields) == 3 and all(fields), "expected position/UV/normal indices")
                    resolved = []
                    for field, values in zip(fields, (positions, texcoords, normals)):
                        idx = int(field)
                        require(idx != 0, "OBJ indices start at one")
                        idx = idx-1 if idx > 0 else len(values)+idx
                        require(0 <= idx < len(values), "face index outside data")
                        resolved.append(idx)
                    key = tuple(resolved)
                    if key not in known:
                        p, t, n = key
                        known[key] = len(rows)
                        rows.append([*positions[p], *normals[n], *texcoords[t]])
                    face.append(known[key])
                require(len(face) >= 3 and len(set(face)) == len(face), "invalid face")
                points = [rows[i][:3] for i in face]
                def edge(i, j):
                    return [b-a for a, b in zip(points[i], points[j])]
                axis = cross(edge(0, 1), edge(0, 2))
                length = math.hypot(*axis)
                require(length > 0, "degenerate face")
                axis = [v/length for v in axis]
                for i in range(len(face)):
                    j = (i+1) % len(face)
                    turn = cross(edge(i, j), edge(j, (j+1) % len(face)))
                    require(sum(a*b for a,b in zip(axis,turn)) > 0, "triangulate concave faces before import")
                    require(abs(sum(a*b for a,b in zip(axis,edge(0,i)))) < 1e-6,
                            "triangulate nonplanar faces before import")
                for i in range(1, len(face)-1):
                    indices.extend((face[0], face[i], face[i+1]))
            elif op not in ("o", "g", "s"):
                raise ValueError(f"unsupported OBJ keyword {op}")
        except (IndexError, ValueError) as error:
            raise ValueError(f"line {line}: {error}") from error
    require(groups, "OBJ contains no supported faces")
    return [(rows, indices, materials[name], {}, True) for name, (rows, indices, _) in groups.items()]
