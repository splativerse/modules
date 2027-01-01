"""Exercise the native Planet recipe and distinguish missing relief from zero detail."""
import json
import os
from pathlib import Path
import subprocess
import sys

sample = sys.argv[1]
world = b"""{"id":"star","kind":"star","seed":17305}
{"id":"p2","kind":"planet","parent":"star","orbit":1,"radius":1}
{"id":"p3","kind":"planet","parent":"star","orbit":2,"radius":0.9}
"""
recipe = dict(landSeed=12, featureSeed=0, radiusKm=6371, peakKm=4, coverage=61,
              upliftPct=28, superUpliftPct=46, basinPct=38, marginPct=50, gorgePct=65, detailPct=0)
up = [0.7007213203268051, 0.1340867721996396, 0.7007213203268051]


def query(enabled=True, body="p2", detail=0, point=up, radius=0, asset=None, tick=0):
    env = dict(os.environ, SPLATIVERSE_PLANET_PROFILE=json.dumps(dict(body=body, recipe=dict(recipe, detailPct=detail))))
    env.pop("SPLATIVERSE_PLANET_RELIEF", None)
    if asset:
        env["SPLATIVERSE_PLANET_RELIEF"] = str(asset)
    args = ["--with=planet"] if enabled else []
    result = subprocess.run([sample, *args, "p2", *map(str,point), str(10800*tick), str(radius), "p2", "p3"],
                            input=world, capture_output=True, env=env, timeout=15)
    if detail and not asset:
        assert result.returncode and b"missing relief sample" in result.stderr, result
        return
    assert result.returncode == 0, result.stderr
    return json.loads(result.stdout)["targets"]


name = "planet.surface"
assert name not in query(False)[0]
a, b = query()
assert b[name]["status"] == "inapplicable"
assert query(body="p3")[1][name]["status"] == "unsupported"
assert query(point=[0,0,0])[0][name]["status"] == "unsupported"
query(detail=80)
broad = a[name]
assert broad["unit"] == "m" and broad["patch"]["observation"]["plate"] == 8
assert broad["patch"]["recipe"] == recipe
assert broad["patch"]["reads"] == ["radius"]
assert query(tick=64)[0][name]["patch"] == broad["patch"]
if len(sys.argv)>2:
    directory = Path(sys.argv[2])
    reference = json.loads((directory / "reference.json").read_text())
    coast = reference["coast"]
    args = dict(point=coast["up"], detail=80, asset=directory/"coast.i16")
    near = query(**args)[0][name]
    far = query(radius=7000, **args)[0][name]
    assert abs(near["value"]) < 0.001
    assert far["value"] == broad["value"]
    assert near["patch"]["terrain"] == far["patch"]["terrain"] != broad["patch"]["terrain"]
    assert near["patch"]["owner"] == broad["patch"]["owner"]
    # The seam has x == z and cannot detect swapped longitude conventions.
    gorge = reference["sites"][0]
    assert gorge["incision"] > 0 and abs(gorge["up"][0] - gorge["up"][2]) > 0.1
    away = query(point=gorge["up"], detail=80, asset=directory / "coast.i16")[0][name]
    assert abs(away["value"] - gorge["height"]) < 0.0001
    assert away["patch"]["terrain"] == near["patch"]["terrain"]
    print("Off-seam gorge (m)", away["value"], "reference", gorge["height"])
    print("Shore elevation (m)", near["value"], "broad (m)", far["value"], "ID", near["patch"]["terrain"])
