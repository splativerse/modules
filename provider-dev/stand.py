"""Check the developer stand, compact buffers and GLB without a graphics device."""
import json
from pathlib import Path
import struct
import subprocess
import tempfile


def check_stand(binary):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        args = [binary, "stand", "--preset", "Prairie grass", "--seed", "42",
                "--set", "mode=Stand", "--set", "reproduction=Seed heads",
                "--json", root / "stand.json", "--set"]
        subprocess.run([*args, "grassDensity=70", "--export", f"glb={root}/stand.glb",
                        "--export", f"blades={root}/blades", "--export", f"poses={root}/poses"],
                       check=True, capture_output=True)
        data = json.loads((root / "stand.json").read_bytes())
        plants, repeats = data["plants"], data["repeats"]
        assert (len(plants), len(repeats)) == (9, 98)
        assert abs(data["side_m"] - 2.690349575708453) < 1e-12
        assert sum(len(p["heads"]) for p in plants) == 53
        assert abs(plants[0]["heads"][0]["size"] - 0.16522522376255427) < 1e-12
        assert repeats[0]["source"] == 6 and abs(repeats[0]["turn"] - 2.2303080370991344) < 1e-12
        buf = (root / "blades").read_bytes()
        assert len(buf) == 1856 * 64
        i = 0
        for plant in plants:
            assert plant["first_blade"] == i
            for b in plant["blades"]:
                pos = i * 64
                assert buf[pos:pos+48] == struct.pack("<12f", *b["origin"], b["len"], *b["dir"],
                                                       b["half"], *b["side"], b["bend"])
                assert buf[pos+60:pos+64] == struct.pack("<f", b["twist"])
                i += 1
        assert i == 1856
        assert (root / "poses").read_bytes() == b"".join(
            struct.pack("<I3f", p.get("source", j), p["x"], p["z"], p.get("turn", 0))
            for j, p in enumerate(plants + repeats))
        glb = (root / "stand.glb").read_bytes()
        magic, version, size, n, kind = struct.unpack_from("<4sIII4s", glb)
        assert (magic, version, size, kind) == (b"glTF", 2, len(glb), b"JSON")
        scene = json.loads(glb[20:20+n])
        assert struct.unpack_from("<I4s", glb, 20+n) == (size-28-n, b"BIN\0")
        assert len(scene["meshes"]) == 18
        count = vertices = triangles = 0
        for node in scene["nodes"]:
            copies = 1
            if "extensions" in node:
                attrs = node["extensions"]["EXT_mesh_gpu_instancing"]["attributes"]
                a, b = (scene["accessors"][attrs[k]]["count"] for k in ("TRANSLATION", "ROTATION"))
                assert a == b
                count += a
                copies = a
            mesh = scene["meshes"][node["mesh"]]["primitives"][0]
            vertices += copies * scene["accessors"][mesh["attributes"]["POSITION"]]["count"]
            triangles += copies * scene["accessors"][mesh["indices"]]["count"] // 3
        assert (vertices, triangles) == (220805, 223394)
        assert count == len(repeats)
        for density in (0, 150):
            subprocess.run([*args, f"grassDensity={density}"], check=True, capture_output=True)
            other = json.loads((root / "stand.json").read_bytes())
            assert other["plants"] == plants
            if density == 0:
                assert not other["repeats"]
            else:
                assert all(r in other["repeats"] for r in repeats)
        invalid = subprocess.run([*args, "grassDensity=151"], capture_output=True)
        assert invalid.returncode != 0 and b"grassDensity" in invalid.stderr
