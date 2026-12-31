"""A full surface page can answer the same disk as the graph sampler."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

system, looks, sample, scenes = sys.argv[1:]
here = Path(__file__).resolve().parent
catalogue = subprocess.check_output([system, "5158", "--with", "climate", "--with", "biosphere"])
env = dict(os.environ, SPLATIVERSE_REGION_WORKER=looks)
forms = "planet bare ice air scatter-v1 scatter-sample scatter-layered scatter-prototypes scatter-stream\nsun toward"
scene = json.loads(subprocess.check_output([looks, "p3", "--scenes", scenes, "--ray-forms", forms],
                                           input=catalogue, env=env))
manifest = json.loads(scene["files"]["surface.json"])
profile = json.loads((here.parents[1]/"patch/layers.json").read_text())


def page(z, offset):
    # +Z chart at the equator. Each side uses the same survey on the halo.
    cells, halo = [], []
    for j in range(-1, 9):
        for i in range(-1, 9):
            u, v = (math.tan(((n+.5)/524288-.5)*math.pi/2) for n in (54613*8+i, z*8+j))
            r = math.hypot(1, u, v)
            target = cells if 0 <= i < 8 and 0 <= j < 8 else halo
            target.append([u/r, -v/r, 1/r, 4, -3, 0, 0])
    return dict(home=[4, 54613, z], radiusM=6371000, cells=cells, halo=halo, facts=True,
                groundWindow=dict(x=128/3, z=offset, radius=2))


with TemporaryDirectory() as tmp:
    path = Path(tmp)/"surface.json"
    probe = Path(tmp)/"fixture"
    probe.write_bytes((here.parent/"sample/terrain_fixture.py").read_bytes())
    probe.chmod(0o700)

    def run(data, *pages):
        path.write_text(json.dumps(data))
        inputs = "".join(json.dumps(p)+"\n" for p in pages)
        lines = subprocess.check_output([looks, "--surface-worker", path], input=inputs,
                                        text=True, timeout=30).splitlines()
        assert len(lines) == len(pages)
        return list(map(json.loads, lines))

    south, north = page(32768, 0), page(32767, 127.75)
    plain = {k:v for k,v in south.items() if k != "groundWindow"}
    before, refused = run(manifest, plain, south)
    assert "error" in refused and "records" in before
    active = dict(manifest, groundProfile=profile)
    a, other, after, again = run(active, south, north, plain, south)
    assert before == after and a == again
    assert run(active, north, south) == [other, a]
    assert a["groundWindow"]["status"] == "available", str(a)[:200]
    rows = a["groundWindow"]["patch"]["decisions"]
    overlap = other["groundWindow"]["patch"]
    shared = [r for r in rows if math.dist(r["body_m"], overlap["centre_m"]) <= 2]
    assert shared and shared == [r for r in overlap["decisions"]
                                 if math.dist(r["body_m"], a["groundWindow"]["patch"]["centre_m"]) <= 2]

    site = dict(id="site", kind="scene", parent="p3", asset="test/site", latitude=0, longitude=30, height=0)
    args = [sample, *("--with="+s.removeprefix("bodies.") for s in profile["modules"]),
            "site", "0", "0", "0", "0", "2", "p3"]
    reference = json.loads(subprocess.check_output(args, input=catalogue+json.dumps(site).encode(),
                           env=dict(env, SPLATIVERSE_TERRAIN_PROBE=str(probe), PROBE_RESULT="plain")))
    expected = reference["targets"][0]["ground.layers"]["patch"]["decisions"]
    assert rows == expected, (len(rows), len(expected))
    assert {"flower","stone","short","tuft"} == {r["kind"] for r in rows if r["admitted"]}

    missing = dict(south)
    del missing["halo"]
    malformed = dict(south, groundWindow=dict(x=128, z=0, radius=2))
    mismatch = dict(south, cells=[south["cells"][0]]*64)
    bad, outside, unknown, restored = run(active, missing, malformed, mismatch, south)
    assert "error" in bad and "error" in outside and restored == a
    assert unknown["groundWindow"]["status"] == "missing"

    # The graph's authored exclusion must reach the same providers.
    reserved = dict(site, **{"ground-radius":25})
    cleared, = run(dict(active, catalogue=active["catalogue"]+[reserved]), south)
    assert not cleared["groundWindow"]["patch"]["decisions"]
    assert cleared["groundWindow"]["patch"]["skipped"] > 0
    founders = json.loads((here.parents[1]/"patch/founders.json").read_text())
    first, = run(dict(active, groundProfile=founders), south)
    assert first["groundWindow"]["patch"]["decisions"] == [r for r in rows if r["kind"] != "short"]
