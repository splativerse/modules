"""The appearance offer may change the receiver, never the placement replay."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from region_facts_test import inspect

system, looks, scenes, life = sys.argv[1:]
forms = ("planet scatter-v1 scatter-sample scatter-layered scatter-prototypes scatter-stream "
         "scatter-solid-stream ground bare height-map radius air cover-zero thermal ice sea sea-full solid-facets"
         "\nsun toward\ndistant light track focus\nfar-lights\nsurface-gravity\nepoch")
wet = dict(wetting=True, moisture=0.6)
channels = ["albedo", "normal", "roughness", "height", "occlusion"]


def check(mixed, folder):
    data = subprocess.check_output(
        [system, "17305" if mixed else "-", "--with", "climate", *(["--with", "biosphere"] if mixed else [])],
        input=b"" if mixed else (Path(scenes).parents[1]/"system/kept-190.jsonl").read_bytes())

    def scene(profile, side=64, supported=True, ice=False):
        caps = forms.replace("planet ", "planet ground-finish-v1 ") if supported else forms
        host = "p4.m1" if ice else "p2" if mixed else "p5"
        return json.loads(subprocess.check_output(
            [looks, host, "--scenes", scenes, "--maps", folder, "--plate", "unused", "--ray-forms", caps],
            input=data, timeout=15, env=dict(os.environ, SPLATIVERSE_REGION_WORKER=looks,
                SPLATIVERSE_MINERAL_FINISH="" if profile is None else "off" if profile == "off" else json.dumps(profile),
                SPLATIVERSE_MINERAL_SIDE=str(side))))

    base = scene(None)
    assert "groundFinish" not in base
    disabled = scene("off")
    assert disabled["groundFinish"]["reason"] == "Offer disabled"
    for fallback in (disabled, scene(wet, supported=False), scene(wet, side=4096), scene(dict(moisture=-1))):
        assert fallback["groundFinish"]["status"] == "fallback"
        assert fallback["scene"] == base["scene"] and fallback["files"] == base["files"]
    if not mixed:
        assert scene(wet, ice=True)["groundFinish"]["reason"] == "Ice surface"

    def tile(profile, side=64):
        result = scene(profile, side)
        assert result["surfaceStream"]["id"] == base["surfaceStream"]["id"]
        assert all(result["files"][k] == v for k, v in base["files"].items())
        assert "(ground-finish surface-tile)" in result["scene"]
        delivery = result["groundFinish"]
        assert delivery["status"] == "delivered" and delivery["receiver"] == "ground-finish-v1"
        assert f'(tile-blend {delivery["blendSeed"]})' in result["scene"]
        host = "p2" if mixed else "p5"
        observed = json.loads(subprocess.check_output(
            [Path(looks).with_name("sample"), "--with=mineral-finish", host, "0", "0", "0", "0", "0", host],
            input=data, timeout=10, env=dict(os.environ, SPLATIVERSE_MINERAL_FINISH=json.dumps(profile))
        ))["targets"][0]["lithos.granite"]
        assert observed["patch"] == delivery["patch"] and observed["value"] == delivery["effectiveRoughness"]
        digest = hashlib.sha256()
        planes = {}
        total = 0
        for channel in channels:
            rgb = channel in ("albedo", "normal")
            key = "surface-" + channel + (".ppm" if rgb else ".pgm")
            raw = result["files"][key].encode()
            digest.update(raw)
            total += len(raw)
            kind, w, h, maximum, *samples = raw.split()
            assert kind == (b"P3" if rgb else b"P2") and int(w) == int(h) == side and maximum == b"255"
            assert len(samples) == side * side * (3 if rgb else 1)
            planes[channel] = bytes(map(int, samples))
        assert digest.hexdigest() == delivery["sha256"] and total == delivery["textBytes"]
        assert delivery["rawBytes"] == 9 * side * side <= delivery["patch"]["offer"]["max_raw_bytes"]
        for r, h in zip(planes["roughness"], planes["height"]):
            assert abs(r - 255 * delivery["effectiveRoughness"] - 0.12 * (127.5 - h)) <= 0.561
        return result, planes

    chosen, first = tile(wet)
    _, large = tile(wet, 128)
    _, dry = tile({})
    _, locked = tile(dict(wet, locked=True))
    _, worn = tile(dict(wet, exposure=0.9))
    assert worn["roughness"] != first["roughness"] and worn["normal"] != first["normal"]
    assert dry == locked and first["roughness"] != dry["roughness"]
    assert all(first[k] == dry[k] for k in channels if k != "roughness")
    # No resident tile survives a worker exit. Recreate after a different request.
    assert first == tile(wet)[1] and len(large["height"]) == 4 * len(first["height"])
    args = ((6371000, "land.population/1", ["heightM"]) if mixed else
            (2095517, "substrate.fragments/1/visible-2", ["majorM", "minorM", "thicknessM", "burialM"]))
    before = inspect(looks, folder, base, *args)
    assert before and inspect(looks, folder, chosen, *args) == before
    print("mixed" if mixed else "mineral", len(before), "placements", chosen["groundFinish"]["sha256"])


with tempfile.TemporaryDirectory() as folder:
    check(False, folder)
    if life == "1":
        check(True, folder)
