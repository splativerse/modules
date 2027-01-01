"""Exercise a recipe-free planet profile through the inspector and Looks."""
import hashlib
import json
import math
import os
import subprocess
import sys

system, looks, sample, scenes = sys.argv[1:5]
placement = sys.argv[5:] == ["1"]
forms = "planet bare ice ground landforms sea height-source-v1 height-source-radius-v1 weather-grid-v2 weather-sea-ice-v1\nsun toward"
env = os.environ.copy()
for key in ("SPLATIVERSE_REGION_WORKER", "SPLATIVERSE_PLANET_RELIEF", "SPLATIVERSE_HEIGHT_PROVIDER"):
    env.pop(key, None)


def generated(seed):
    return subprocess.check_output([system, str(seed), "--with", "climate"], env=env)


def query(rows, body="p2", tick=0, **profile):
    env["SPLATIVERSE_PLANET_PROFILE"] = json.dumps(dict(body=body, forcing="body", **profile))
    result = subprocess.check_output([sample, "--with=planet", body, "0", "0", "1",
                                      str(tick * 10800), "0", body], input=rows, env=env)
    return json.loads(result)["targets"][0]["planet.conditions"]


def render(rows, caps=forms, error=None, body="p2"):
    result = subprocess.run([looks, body, "--scenes", scenes, "--at", "7.7,45", "--ray-forms", caps],
                            input=rows, env=env, capture_output=True, timeout=30)
    if error:
        assert result.returncode and error in result.stderr, result.stderr
        return
    assert result.returncode == 0, result.stderr
    return json.loads(result.stdout)


seeds = set()
for seed in (704, 17305):
    rows = generated(seed)
    host = next(p for p in map(json.loads, rows.splitlines()) if p["id"] == "p2")
    field = query(rows)["patch"]
    doc = render(rows)
    recipe = doc["heightSource"]["recipe"]
    radius = round(host["radius"]["value"] * 6371000)
    assert math.isclose(recipe["radiusKm"] * 1000, radius)
    assert f"(radius {radius})" in doc["scene"] and doc["ground"].endswith(f"-r{radius}")
    assert doc["terrain"]["referenceRadiusM"] == radius and doc["terrain"]["radiusExplicit"]
    assert recipe["coverage"] == round(host["sea"]["value"] * 100)
    assert field["terrain"] == doc["heightSource"]["terrain"]
    grid = doc["files"]["planet.conditions"].encode()
    assert json.loads(grid)["revision"] == doc["weatherSource"] == field["revision"]
    assert hashlib.sha256(grid).hexdigest() in doc["scene"]
    assert field["forcing"]["reservoir"] == "airTemperature"
    packet = json.loads(grid)
    assert packet["seed"] == field["seed"] == field["forcing"]["climate"]["seed"]
    ice = packet["seaIce"]
    assert len(ice) == 128 * 65
    wet = [row[15] for row in packet["rows"]]
    assert all(0 <= f <= w for f, w in zip(ice, wet, strict=True))
    assert any(w and f == 0 for f,w in zip(ice,wet))
    if seed == 704:
        assert any(f == 1 for f in ice) and any(0 < f < 1 for f in ice)
        assert all(not any(row[7:15]) for f,row in zip(ice,packet["rows"]) if f == 1)
    print(seed, "ice / wet sites", sum(ice), sum(wet))
    climate = field["forcing"]["climate"]
    seeds.add(climate["seed"])
    assert math.isclose(climate["temperatureC"], host["warmth"]["value"] - 273.15)
    assert math.isclose(climate["pressureHpa"], host["climate-pressure"]["value"] * 1000)
    assert climate["gravity"] == host["gravity"]["value"]
    assert field["bodyClimate"]["dayHours"] == host["day"]["value"]
    assert field["bodyClimate"]["tiltDeg"] == host["tilt"]["value"]
    future = query(rows, tick=1000001)["patch"]
    assert future["tick"] == 1000001 and future["revision"] != field["revision"]
    assert future["terrain"] == field["terrain"] and query(rows)["patch"] == field
    render(rows, forms.replace("weather-sea-ice-v1", ""), b"weather-sea-ice-v1")
    render(rows, forms.replace("height-source-radius-v1", ""), b"height-source-radius-v1")
    assert query(rows, recipe=dict(recipe, coverage=50))["status"] == "unsupported"
    del env["SPLATIVERSE_PLANET_PROFILE"]
    # Without a named profile the inspector resolves the target host.
    targets = json.loads(subprocess.check_output(
        [sample, "--with=planet", "p2", "0", "0", "1", "0", "0", "p2", "p3"],
        input=rows, env=env))["targets"]
    assert targets[0]["planet.conditions"]["patch"] == field
    assert "patch" not in targets[1]["planet.conditions"]
    assert "weatherSource" not in render(rows)
    # Only Ray opens the trusted library. Looks uses its declaration.
    env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
    automatic = render(rows)
    if placement:
        assert "weatherSource" not in automatic
    else:
        assert automatic == doc
        missing = render(rows, forms.replace("weather-grid-v2", ""))
        assert "weatherFallback" in missing and "weatherSource" not in missing
        assert "planet.conditions" not in missing["files"]
    del env["SPLATIVERSE_HEIGHT_PROVIDER"]
assert len(seeds) == 2

for seed, body, status, reason in [
    (5775, "p5", "inapplicable", "Envelope"),
    (6675, "p1", "unsupported", "Dry"),
    (6675, "p2", "inapplicable", "No active atmosphere"),
    (685713, "p2", "unsupported", "methane"),
    (704, "p4", "unsupported", "solid"),
    (1, "p3", "unknown", "denser air"),
]:
    field = query(generated(seed), body)
    assert field["status"] == status and reason in field["none"] and field["value"] is None, field

if not placement:
    env.pop("SPLATIVERSE_PLANET_PROFILE")
    env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
    unresolved = render(generated(1), body="p3")
    assert "denser air" in unresolved["weatherFallback"]
    assert "weatherSource" not in unresolved
