"""Check provider and placement identity on a warm joined → single → joined replay."""
import argparse
import base64
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

from watershed import heights, modules

FORMS = ("planet scatter-v1 scatter-layered scatter-prototypes scatter-stream scatter-solid-stream "
         "scatter-detail-v1 height-source-stream-v1 height-source-detail-v1 bare ice ground landforms sea "
         "height-source-v1 height-source-radius-v1 weather-grid-v2 weather-sea-ice-v1\nsun toward")


def sample_page(env, offer, lat, lon, digest):
    """All three controls lie inside ±X. Hold slope fixed to isolate substrate changes."""
    phi, theta = map(math.radians, [lat, lon])
    x, y, z = math.cos(phi)*math.sin(theta), math.sin(phi), math.cos(phi)*math.cos(theta)
    assert abs(x) > max(abs(y), abs(z))
    face = int(x < 0)
    u = (math.atan(-z/x)*2/math.pi+.5)*65536
    v = (math.atan(-y/abs(x))*2/math.pi+.5)*65536
    m, n = int(u), int(v)
    cells, halo = [], []
    for j in range(-1, 9):
        for i in range(-1, 9):
            a = math.tan(((m*8+i+.5)/524288-.5)*math.pi/2)
            b = math.tan(((n*8+j+.5)/524288-.5)*math.pi/2)
            r = math.hypot(1, a, b)
            p = [-1/r, -b/r, a/r] if face else [1/r, -b/r, -a/r]
            (cells if 0 <= i < 8 and 0 <= j < 8 else halo).append(p)
    for p, h in zip(cells+halo, heights(env, offer, cells+halo), strict=True):
        p.extend([h, 0, .03, int(h <= 0)])
    return (dict(home=[face, m, n], cells=cells, halo=halo, facts=True, heightSource=digest,
                 radiusM=offer["recipe"]["radiusKm"]*1000),
            dict(x=128*(u-m), z=128*(v-n), radius=2))


def check(args, root, name, seed, body, lat, lon):
    looks = args.bin / "looks"
    world = subprocess.check_output([args.bin / "system", str(seed), "--with", "climate", "--with", "biosphere"])
    env = dict(os.environ, SPLATIVERSE_SETTINGS=str(root / "settings"), SPLATIVERSE_TERRAIN_SESSION=str(root),
               SPLATIVERSE_REGION_WORKER=str(looks), SPLATIVERSE_HEIGHT_PROVIDER=str(args.bin / "libplanet_height.so"),
               SPLATIVERSE_SURFACE_PROFILE="community-v4")
    for key in ("SPLATIVERSE_PLANET_PROFILE", "SPLATIVERSE_TERRAIN_LEASE"):
        env.pop(key, None)
    single = root / name / args.cache.name
    single.mkdir(parents=True)
    (root / "profile").write_text(json.dumps(dict(graph="bodies.sample", modules=["bodies.planet"])))
    site = dict(id="spot", kind="scene", parent=body, asset="survey/reference", latitude=lat, longitude=lon, height=0)
    (root / "world").write_bytes(world+b"\n"+json.dumps(site).encode()+b"\n")

    def visit(cache, expected):
        env["SPLATIVERSE_TERRAIN_CACHE"] = str(cache)
        scene = json.loads(subprocess.check_output(
            [looks, body, "--scenes", modules / "bodies/looks/scenes", f"--at={lat},{lon}",
             "--epoch=18000", "--ray-forms", FORMS], input=world, env=env, timeout=40))
        req = json.loads((root / "request.json").read_text())
        assert req["selected"] == expected
        files = scene["files"]
        offer, grid, worker = [json.loads(files[k]) for k in ("planet.height", "planet.conditions", "surface.json")]
        digest = hashlib.sha256(files["planet.height"].encode()).hexdigest()
        assert worker["terrainRevision"] == worker["heightSource"] == scene["surfaceStream"]["heightSource"] == digest
        assert worker["populationRevision"] == 1
        profile = dict(body=body, recipe=offer["recipe"], forcing="body", watershed=True)
        response = subprocess.check_output(
            [args.splat, "graph", "--profile", root / "profile", "--world", root / "world",
             "--sample", "spot", "0", "0", "0", "18000", "2", body],
            env=dict(env, SPLATIVERSE_PLANET_PROFILE=json.dumps(profile)), timeout=40)
        target = json.loads(response)["targets"][0]
        ground, routes, air, runoff = [target["planet."+k]["patch"]
                                       for k in ("surface", "watershed", "conditions", "runoff")]
        assert offer["terrain"] == ground["terrain"] == routes["terrain"] == air["terrain"] == runoff["terrain"]
        assert air["revision"] == grid["revision"] == runoff["weather"]
        assert routes["revision"] == runoff["drainage"]
        page, disk = sample_page(env, offer, lat, lon, digest)
        queries = [page]
        if name != "coast":
            assert worker["groundSurvey"] == offer
            queries += [dict(page, groundWindow=disk), dict(page, detail=[64, 64, 80, 80])]
        path = root / "surface.json"
        path.write_text(files["surface.json"])
        rows = subprocess.check_output([looks, "--surface-worker", path], env=env, text=True, timeout=30,
                                       input="".join(json.dumps(q)+"\n" for q in queries))
        page, *detail = map(json.loads, rows.splitlines())
        count = struct.unpack_from("<I", base64.b64decode(page["records"]))[0]
        result = [page["records"]]
        if name == "coast":
            assert ground["wet"] and count == 0
        else:
            window = detail[0]["groundWindow"]
            surface = window["surface"]
            assert surface["terrain"] == offer["terrain"]
            assert surface["footprintM"] == ground["footprintM"] == 4
            assert abs(surface["observation"]["height_m"] - ground["observation"]["height_m"]) < 1e-5
            assert surface["dryMaterials"] == ground["dryMaterials"]
            assert count and detail[1]["detail"]["supplied"] > 0
            assert detail[1]["detail"]["populationProvider"] == "botanist.population"
            result += [window["patch"]["decisions"], detail[1]["records"]]
        print(name, expected, digest, count, ground["dryMaterials"], flush=True)
        return digest, result, req

    joined, records, request = visit(args.cache, "joined")
    index = args.cache / request["local"]
    shutil.copyfile(index, single / index.name)
    data = index.read_text()+".survey"
    shutil.copyfile(args.cache / data, single / data)
    local, other, _ = visit(single, "local")
    assert local != joined and records == other
    assert visit(args.cache, "joined")[:2] == (joined, records)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("bin", "splat", "cache"):
        parser.add_argument("--"+flag, required=True, type=Path)
    args = parser.parse_args()
    args.splat = args.splat.resolve()
    args.bin = args.bin.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        check(args, Path(tmp), "fir", 704, "p2", 30., -68.)
        check(args, Path(tmp), "wash", 704, "p2", 35.75657858, -68.01558495)
        check(args, Path(tmp), "coast", 9354, "p6", -5.6371012, 67.4764364)
