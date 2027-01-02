"""Exercise a recipe-free planet profile through the inspector and Looks."""
import base64
import hashlib
import struct
import json
import math
import os
import subprocess
import sys
import tempfile
from pathlib import Path

system, looks, sample, scenes = sys.argv[1:5]
placement = sys.argv[5:] == ["1"]
forms = "planet bare ice ground landforms sea height-source-v1 height-source-radius-v1 weather-grid-v2 weather-sea-ice-v1\nsun toward"
env = os.environ.copy()
for key in ("SPLATIVERSE_TERRAIN_SESSION", "SPLATIVERSE_TERRAIN_CACHE", "SPLATIVERSE_REGION_WORKER", "SPLATIVERSE_PLANET_RELIEF", "SPLATIVERSE_HEIGHT_PROVIDER",
            "SPLATIVERSE_SURFACE_PROFILE"):
    env.pop(key, None)


def generated(seed, *args):
    return subprocess.check_output([system, str(seed), "--with", "climate", *args], env=env)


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


def check_seam(files, radius):
    source = json.loads(files["surface.json"])
    scatter = json.loads(files["surface.scatter.json"])
    height = hashlib.sha256(files["planet.height"].encode()).hexdigest()
    assert source["heightSource"] == scatter["heightSource"] == height
    assert scatter["detailSpan"] == 16 and source["groundProfile"]
    assert source["groundSurvey"] == json.loads(files["planet.height"])
    assert "bodies.planet" in source["groundProfile"]["modules"]
    # Same 2 m disk on the +Z/+X seam with a sunlit dry survey.
    # The two charts agree to a fraction of a millimetre at the centre.
    side = 8 * 65536

    def page(face, grade):
        cells, halo = [], []
        x = 65535 if face == 4 else 0
        for j in range(-1, 9):
            for i in range(-1, 9):
                f, a = face, x * 8 + i
                if a >= side:
                    f, a = 0, a - side
                elif a < 0:
                    f, a = 4, a + side
                u = math.tan(((a + .5) / side - .5) * math.pi / 2)
                v = math.tan((j + .5) / side * math.pi / 2)
                r = math.hypot(u, v, 1)
                up = [u/r, -v/r, 1/r] if f == 4 else [1/r, -v/r, -u/r]
                target = cells if 0 <= i < 8 and 0 <= j < 8 else halo
                target.append(up + [500, 0, grade, 0])
        return dict(home=[face, x, 32768], radiusM=radius, heightSource=height,
                    cells=cells, halo=halo, facts=True)

    left, right = page(4, .02), page(0, .02)
    west = dict(left, groundWindow=dict(x=128-1e-8, z=8, radius=2))
    east = dict(right, groundWindow=dict(x=0, z=8, radius=2))
    cliff = dict(page(0, 2.), groundWindow=east["groundWindow"])
    draw = dict(left, detail=[120, 0, 128, 16])
    wet = dict(draw, **{k: [row[:-1]+[1.] for row in draw[k]] for k in ("cells", "halo")})
    requests = [west, east, cliff, draw, dict(draw, radiusM=radius+1), wet, draw]
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory)/"surface.json"
        invalid = dict(source, groundSurvey=dict(source["groundSurvey"], owner="0"))
        path.write_text(json.dumps(invalid))
        rejected = subprocess.run([looks, "--surface-worker", str(path)], env=env, timeout=30,
                                  input=json.dumps(west)+"\n", capture_output=True, text=True)
        assert rejected.returncode == 2 and "Ground survey differs from terrain snapshot" in rejected.stderr
        path.write_text(files["surface.json"])
        replies = subprocess.check_output([looks, "--surface-worker", str(path)], env=env, timeout=30,
                                          input="".join(json.dumps(q)+"\n" for q in requests), text=True)
    a, b, steep, full, stale, submerged, repeat = map(json.loads, replies.splitlines())
    assert submerged["detail"]["supplied"] == 0 and full["detail"]["supplied"] > 0
    assert full == repeat and full["detail"]["populationProvider"] == "botanist.population"
    assert "terrain snapshot" in stale["error"]
    assert math.isclose(a["groundWindow"]["terrainCellM"], 2 * radius / 6371000)
    first, second, changed = [p["groundWindow"]["patch"] for p in (a, b, steep)]
    assert first["surveys"] == second["surveys"]
    for survey in first["surveys"]:
        weights = survey["inputs"]["materials"]
        assert len(weights)==4 and sum(weights)==255 and weights[3]==0
    assert first["decisions"] == second["decisions"] and first["decisions"]
    assert first["sides"] == side * round(16 * radius / 6371000)
    assert {row["owner"][0] for row in first["decisions"]} == {0, 4}
    assert all(abs(math.hypot(*row["body_m"]) - radius) < 1e-6 for row in first["decisions"])
    assert changed["surveys"] != second["surveys"]
    # Returned placement coordinates must project back to the actual proposal,
    # including when the physical plot count does not divide the page width.
    admitted = {r["id"]: r for r in first["decisions"] if r["admitted"]}
    buf = base64.b64decode(full["records"])
    at, checked = 4, 0
    for _ in range(struct.unpack_from("<I", buf)[0]):
        length = buf[at]
        key = buf[at+1:at+1+length].decode()
        at += 1 + length
        x, z = struct.unpack_from("<ff", buf, at+2)
        at += 18
        if not key.startswith("ground-1/"):
            continue
        assert 120 <= x < 128 and 0 <= z < 16
        if key in admitted:
            item = admitted[key]
            assert item["owner"][0] == 4
            for offset, n, uv, tile in zip((x, z), item["owner"][1:], item["uv"], left["home"][1:]):
                assert abs((n+uv)*16*side/first["sides"] - tile*128 - offset) < 1e-5
            checked += 1
    assert at == len(buf)
    if full["detail"]["supplied"] > 100:
        assert checked > 0
    print("Physical seam", radius, first["sides"]//side, len(first["decisions"]), full["detail"]["supplied"])


def check_placement(seed, radius, grid):
    rows = subprocess.check_output([system, str(seed), "--with", "climate", "--with", "biosphere"], env=env)
    caps = forms.replace("planet ", "planet scatter-v1 scatter-layered scatter-prototypes scatter-stream "
                         "scatter-solid-stream scatter-detail-v1 height-source-stream-v1 ")
    env["SPLATIVERSE_REGION_WORKER"] = looks
    legacy = render(rows, caps.replace("height-source-stream-v1", ""))
    assert "weatherFallback" in legacy and "weatherSource" not in legacy
    assert "heightSource" not in legacy["surfaceStream"]
    env["SPLATIVERSE_SURFACE_PROFILE"] = "community-v3"
    stand = render(rows, caps)
    assert "surface profile" in stand["weatherFallback"] and "weatherSource" not in stand
    assert "groundProfile" in json.loads(stand["files"]["surface.json"])
    scaled = render(rows, caps.replace("planet ", "planet height-source-detail-v1 "))
    assert scaled["files"]["planet.conditions"].encode() == grid
    check_seam(scaled["files"], radius)
    if seed == 704:
        check_approach(rows, scaled, caps.replace("planet ", "planet height-source-detail-v1 "))
    axis = {"excavated-v1": [168, 29, -458]}
    env["SPLATIVERSE_PLANET_PROFILE"] = json.dumps(dict(body="p2", forcing="body", reliefModel=axis))
    cut = render(rows, caps.replace("planet ", "planet height-source-detail-v1 "))
    del env["SPLATIVERSE_PLANET_PROFILE"]
    height = json.loads(cut["files"]["planet.height"])
    assert height["recipe"]["reliefModel"] == axis
    assert height["terrain"] != json.loads(scaled["files"]["planet.height"])["terrain"]
    assert height == json.loads(cut["files"]["surface.json"])["groundSurvey"]
    del env["SPLATIVERSE_SURFACE_PROFILE"]
    placed = render(rows, caps)
    del env["SPLATIVERSE_REGION_WORKER"]
    files = placed["files"]
    height = hashlib.sha256(files["planet.height"].encode()).hexdigest()
    assert files["planet.conditions"].encode() == grid
    stream = placed["surfaceStream"]
    scatter = json.loads(files["surface.scatter.json"])
    source = json.loads(files["surface.json"])
    assert stream["id"] == scatter["id"] != legacy["surfaceStream"]["id"]
    assert stream["heightSource"] == scatter["heightSource"] == source["heightSource"] == height
    assert stream["referenceRadiusM"] == source["referenceRadiusM"] == radius
    assert stream["prototypeCount"] and "detailSpan" not in scatter and "groundProfile" not in source

    cell = [0, .6, .8, 5, 0, .08, 0]
    survey = dict(heightSource=height, radiusM=radius, cells=[cell]*64,
                  home=[4, 8192, 1480], woodyOnly=True, surveyLevel=2)
    exact = dict(heightSource=height, radiusM=radius, cells=[cell]*64,
                 home=[4, 32768, 5920], halo=[cell]*36, facts=True)
    missing = exact.copy()
    del missing["heightSource"]
    requests = [exact, missing, dict(exact, radiusM=radius+1), dict(survey, heightSource="0"*64),
                survey, exact]
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory)/"surface.json"
        path.write_text(files["surface.json"])
        replies = subprocess.check_output([looks, "--surface-worker", str(path)], env=env, timeout=30,
                                          input="".join(json.dumps(q)+"\n" for q in requests), text=True)
    first, absent, scaled, stale, coarse, repeat = map(json.loads, replies.splitlines())
    assert first == repeat and "records" in first
    assert coarse["surveyLevel"] == 2 and "records" in coarse
    assert all("terrain snapshot" in reply["error"] for reply in (absent, scaled, stale))


def check_approach(rows, control, caps=forms):
    # Use small synthetic surveys so the normal test needs no external weights.
    with tempfile.TemporaryDirectory() as folder:
        cache = Path(folder)
        env.update(SPLATIVERSE_TERRAIN_CACHE=folder, SPLATIVERSE_TERRAIN_SESSION=folder)
        assert render(rows, caps) == control
        request = json.loads((cache / "request.json").read_text())
        assert request["height"] == json.loads(control["files"]["planet.height"])
        assert len({request[k] for k in ("global", "local", "neighbor")}) == 3

        def publish(stage):
            height = request["height"]
            x, y, z = request["neighborGuides" if stage == "neighbor" else "localGuides"][0]
            a, b = math.asin(y), math.atan2(x, z)
            sa, ca, sb, cb = math.sin(a), math.cos(a), math.sin(b), math.cos(b)
            axes = [[cb,0,-sb], [-sa*sb,ca,-sa*cb], [ca*sb,sa,ca*cb]] if stage != "global" else None
            meta = dict(version=1, terrainId=height["terrain"].split("/", 3)[3].removesuffix("/geologic-v1"),
                        seed=height["recipe"]["landSeed"], axes=axes, modelSha256="a"*64, shelfPct=20 if axes else 0)
            data = json.dumps(meta).encode() + b"\n" + bytes(4*(12*128**2 + (2*1024**2 if axes else 0)))
            digest = hashlib.sha256(data)
            path = cache / (digest.hexdigest() + ".survey")
            path.write_bytes(data + digest.digest())
            (cache / request[stage]).write_text(digest.hexdigest())
            result = render(rows, caps)
            offer = json.loads(result["files"]["planet.height"])
            if stage == "neighbor":
                pair = sorted([(request["cells"]["local"], local.stem),
                               (request["cells"]["neighbor"], path.stem)])
                ids = ",".join(str(i) for i, _ in pair)
                assert offer["terrain"].endswith("/mosaic-v1/" + ids + "/" + "/".join(d for _, d in pair))
                weather = json.loads(result["files"]["planet.conditions"])["revision"]
                assert len(weather) <= 512 and hashlib.sha256(offer["terrain"].encode()).hexdigest() in weather
                members = offer["recipe"]["reliefModel"]["mosaic-v1"]
                assert [(m["index"], bytes(m["digest"]).hex()) for m in members if m] == pair
            else:
                assert offer["terrain"].endswith("/diffusion-v1/fine-v2/" + digest.hexdigest())
                assert bytes(offer["recipe"]["reliefModel"]["prepared-v1"]) == digest.digest()
            assert "planet.conditions" in result["files"]
            replay = dict(env, SPLATIVERSE_PLANET_PROFILE=json.dumps(dict(body="p2", recipe=offer["recipe"])))
            inspected = json.loads(subprocess.check_output(
                [sample, "--with=planet", "p2", "0", "0", "1", "0", ".5", "p2"], input=rows, env=replay))
            surface = inspected["targets"][0]["planet.surface"]["patch"]
            assert surface["terrain"] == offer["terrain"] and surface["owner"] == offer["owner"]
            if placement:
                assert json.loads(result["files"]["surface.json"])["groundSurvey"] == offer
            return path, result

        def preview(scene):
            # Browsing must neither supersede a live target nor pin a survey.
            live = (cache/"request.json").read_bytes()
            lease = cache/"lease"
            lease.mkdir(exist_ok=True)
            opts = dict(env, SPLATIVERSE_TERRAIN_LEASE=str(lease))
            expected = json.loads(scene["files"]["planet.height"])["terrain"]
            binary = Path(looks).parent
            portrait = subprocess.check_output([binary/"plate", "p2"], input=rows, env=opts)
            assert b"planetTerrain\0" + expected.encode() in portrait
            atlas = json.loads(subprocess.check_output([binary/"regions", "p2"], input=rows, env=opts))
            assert atlas["planetTerrain"] == expected and atlas["previewStepDeg"] == 360/192
            assert (cache/"request.json").read_bytes() == live and not list(lease.iterdir())
            return portrait.split(b"IDAT", 1)[1], atlas["coasts"]

        original = preview(control)
        globe, coarse = publish("global")
        prepared = preview(coarse)
        assert original[0] != prepared[0] and original[1] != prepared[1]
        local, detailed = publish("local")
        assert render(rows, caps) == detailed
        def selection():
            return json.loads((cache / "request.json").read_text())

        assert request["selected"] == "procedural"
        assert selection()["requestId"] != request["requestId"]
        assert selection()["selected"] == "local" and selection()["selectedDigest"] == local.stem
        other, joined = publish("neighbor")
        assert selection()["selected"] == "joined" and selection()["neighborDigest"] == other.stem
        assert selection()["selectedDigest"] == local.stem and render(rows, caps) == joined
        assert preview(coarse) == prepared  # the same global view while a local pair is active
        other.write_bytes(b"damaged")
        assert render(rows, caps) == detailed
        (cache / request["local"]).write_text(globe.stem)
        assert render(rows, caps) == coarse and selection()["selected"] == "global"
        (cache / request["global"]).write_text(local.stem)
        assert render(rows, caps) == control and selection()["selected"] == "procedural"
        (cache / request["local"]).write_text(local.stem)
        (cache / request["global"]).write_text(globe.stem)
        local.write_bytes(b"truncated")
        assert render(rows, caps) == coarse
        globe.write_bytes(b"truncated")
        assert render(rows, caps) == control
        del env["SPLATIVERSE_TERRAIN_SESSION"], env["SPLATIVERSE_TERRAIN_CACHE"]


def check_mineral_survey():
    """A signed rocky shore supplies the same mineral page without a Life query."""
    caps = forms.replace("planet ", "planet scatter-v1 scatter-layered scatter-prototypes "
                         "scatter-stream scatter-solid-stream height-source-stream-v1 ")
    env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
    env["SPLATIVERSE_REGION_WORKER"] = looks
    rows = generated(9354)
    without = render(rows, caps.replace("scatter-solid-stream", ""), body="p6")
    assert "surfaceStream" not in without
    pages = []
    for status in ("omitted", "unknown", "sterile"):
        catalogue = list(map(json.loads, rows.splitlines()))
        host = next(p for p in catalogue if p["id"] == "p6")
        if status != "omitted":
            host["biosphere"] = ({"value": "sterile", "origin": "follows"} if status == "sterile"
                                 else {"value": None, "none": "unresolved"})
        data = b"".join(json.dumps(p).encode()+b"\n" for p in catalogue)
        scene = render(data, caps, body="p6")
        files = scene["files"]
        stream = scene["surfaceStream"]
        assert stream["support"] == "ground" and stream["biosphere"] == status
        assert files["planet.height"] == without["files"]["planet.height"]
        assert files["planet.conditions"] == without["files"]["planet.conditions"]
        worker = json.loads(files["surface.json"])
        assert worker["plateFragments"] == 1 and "key" not in worker and "groundProfile" not in worker
        query = dict(home=[4,32768,5920], radiusM=stream["referenceRadiusM"],
                     heightSource=stream["heightSource"], facts=True, cells=[[0,.6,.8,100,0,.25,0]]*64)
        drowned = dict(query, cells=[[0,.6,.8,-5,0,.25,1]]*64)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"surface.json"
            path.write_text(files["surface.json"])
            replies = subprocess.check_output([looks, "--surface-worker", str(path)], env=env, timeout=30,
                input="".join(json.dumps(q)+"\n" for q in (query, drowned, dict(query,heightSource="stale"))), text=True)
        dry, wet, stale = map(json.loads, replies.splitlines())
        assert len(base64.b64decode(dry["records"])) > 4
        assert base64.b64decode(wet["records"]) == bytes(4)
        assert "error" in stale
        pages.append(dry)
    assert pages[0] == pages[1] == pages[2]

    # A real river page includes alluvium with zero exposed parent. Floating
    # subtraction used to leave a negative area and drop the entire page.
    finish = caps.replace("planet ", "planet height-source-finish-v1 weather-currents-v1 ")
    scene = json.loads(subprocess.check_output(
        [looks, "p6", "--scenes", scenes, "--at=5.1533763,-162.8906250",
         "--epoch", "43200", "--ray-forms", finish], input=rows, env=env))
    files = scene["files"]
    assert json.loads(files["planet.height"])["finish"] == "regolith-v1"
    assert scene["course"]["coverage"][-1]["seaContact"]
    assert not any(row["unresolved"] for row in scene["course"]["coverage"])
    stream = scene["surfaceStream"]
    def bank_page(x, z):
        cells = []
        for j in range(8):
            for i in range(8):
                u, v = [math.tan(((a*8+b+.5)/(8*65536)-.5)*math.pi/2)
                        for a, b in ((x, i), (z, j))]
                r = math.hypot(u, v, 1)
                cells.append([-u/r, -v/r, -1/r, 750., 0., .2, 0.])
        return dict(home=[5,x,z], radiusM=stream["referenceRadiusM"],
                    heightSource=stream["heightSource"], facts=True, cells=cells)
    a, b = bank_page(44566,28217), bank_page(44567,28218)
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory)/"surface.json"
        path.write_text(files["surface.json"])
        replies = subprocess.check_output([looks, "--surface-worker", str(path)], env=env, timeout=30,
            input="".join(json.dumps(q)+"\n" for q in (a, b, b, a)), text=True)
    banks = list(map(json.loads, replies.splitlines()))
    assert len(banks) == 4 and banks == banks[::-1]
    for page in banks:
        assert "error" not in page, page
        labels = page["facts"]["labels"]
        assert labels and all(l["estimatedParent"] in ("granite", "basalt") and
                              l["wear"] in ("angular", "transported") for l in labels)
    del env["SPLATIVERSE_REGION_WORKER"], env["SPLATIVERSE_HEIGHT_PROVIDER"]


def check_clear_survey():
    kept = Path(__file__).resolve().parents[1]/"system/kept-190.jsonl"
    rows = subprocess.check_output([system, "-", "--with", "climate"], input=kept.read_bytes(), env=env)
    env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
    env["SPLATIVERSE_REGION_WORKER"] = looks
    caps = forms.replace("planet ", "planet air cover-zero scatter-v1 scatter-layered "
                         "scatter-prototypes scatter-stream scatter-solid-stream height-source-stream-v1 ")
    old = render(rows, caps, body="p12")
    assert "unsupported water atmosphere" in old["weatherFallback"]
    assert "planet.height" not in old.get("files", {})
    caps = caps.replace("planet ", "planet height-source-clear-v1 ")
    doc = render(rows, caps, body="p12")
    assert doc["weatherFallback"] == old["weatherFallback"]
    assert "planet.conditions" not in doc["files"] and "weatherSource" not in doc
    assert "(cover 0)" in doc["scene"] and "(weather " not in doc["scene"]
    assert doc["terrain"]["referenceRadiusM"] == 6588379
    surface = json.loads(subprocess.check_output(
        [sample, "--with=planet", "p12", "0", "0", "1", "0", "0", "p12"],
        input=rows, env=env))["targets"][0]["planet.surface"]["patch"]
    assert doc["heightSource"]["terrain"] == surface["terrain"]
    assert doc["heightSource"]["recipe"] == surface["recipe"]
    assert doc["surfaceStream"]["heightSource"] == doc["terrain"]["heightSource"]
    # A named assembly needs the same surveyed terrain that advertised it.
    # A coordinate on that body must still take the generated height source.
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        assets = root/"assemblies"
        assets.mkdir()
        (assets/"room.inc").write_text("; local geometry\n")
        (assets/"catalog.json").write_text(json.dumps({
            "room": dict(file="room.inc", eye=[0, 1.8, 0], target=[2, 1, 0], focalLength=20)
        }))
        sites = root/"placements"/"190"
        sites.mkdir(parents=True)
        (sites/"1-plates-sea0.11.jsonl").write_text(json.dumps(dict(
            id="hut", kind="scene", parent="p12", asset="room",
            latitude=30.42337962631, longitude=-21.49019635010, height=628.41295)))
        local = dict(env, SPLATIVERSE_RESOURCES=folder)
        def visit(*args):
            return json.loads(subprocess.check_output(
                [looks, "p12", "--scenes", scenes, "--ray-forms", caps, *args], input=rows, env=local))
        assert "hut" in visit("--quick")["places"]
        room = visit("--place", "hut")
        assert "room.inc" in room["scene"] and "heightSource" not in room
        assert visit("--at", "7.7,45")["heightSource"] == doc["heightSource"]
    env["SPLATIVERSE_PLANET_PROFILE"] = json.dumps(dict(body="p12", forcing="body"))
    render(rows, caps, b"unsupported water atmosphere", body="p12")
    del env["SPLATIVERSE_PLANET_PROFILE"], env["SPLATIVERSE_REGION_WORKER"], env["SPLATIVERSE_HEIGHT_PROVIDER"]


check_clear_survey()
check_mineral_survey()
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
    assert recipe["reliefModel"] == "geologic-v1" and recipe["detailPct"] == 0
    assert field["terrain"].endswith("/geologic-v1")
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
        clear = generated(seed, "--set", "p2.cloud=0")
        sky = query(clear)["patch"]
        assert sky["terrain"] == field["terrain"] and sky["revision"] != field["revision"]
        assert "cloud" in sky["reads"] and sky["forcing"]["clear"]
        parcel = sky["observation"]["parcel"]
        assert parcel["lower"] is None and parcel["tau"] == parcel["upper"]["tau"] == parcel["veil"] == 0
        assert sky["observation"]["water"] == field["observation"]["water"]
        explicit = render(clear)
        assert explicit["ground"] == doc["ground"] and explicit["weatherSource"] == sky["revision"]
        blank = json.loads(explicit["files"]["planet.conditions"])
        assert blank["seaIce"] == ice and not any(any(row) for row in blank["detail"])
        assert any(row[0] for row in packet["rows"]) and any(row[3] for row in packet["rows"])
        for a,b in zip(packet["rows"],blank["rows"],strict=True):
            assert a[4:16] == b[4:16] and a[23:] == b[23:]
            assert b[0] == b[3] == b[16] == b[22] == 0
        del env["SPLATIVERSE_PLANET_PROFILE"]
        env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
        if not placement:
            assert render(clear) == explicit
        del env["SPLATIVERSE_HEIGHT_PROVIDER"]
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
        check_placement(seed, radius, grid)
    else:
        assert automatic == doc
        if seed == 704:
            check_approach(rows, automatic)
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
    if body == "p5":
        continue
    render(generated(seed), body=body, error=reason.encode())
    del env["SPLATIVERSE_PLANET_PROFILE"]
    env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
    env["SPLATIVERSE_REGION_WORKER"] = looks
    caps = forms.replace("planet ", "planet air cover-zero sea-full scatter-v1 scatter-layered "
                         "scatter-prototypes scatter-stream scatter-solid-stream height-source-stream-v1 ")
    preview = render(generated(seed), caps, body=body)
    assert reason in preview["weatherFallback"] and "weatherSource" not in preview
    assert "(weather " not in preview["scene"] and "planet.conditions" not in preview["files"]
    assert ("(air 0)" if status == "inapplicable" else "(cover 0)") in preview["scene"]
    if seed == 704:
        assert any("4.68652e-06" in text for text in preview["said"])
    del env["SPLATIVERSE_REGION_WORKER"], env["SPLATIVERSE_HEIGHT_PROVIDER"]

if not placement:
    env["SPLATIVERSE_HEIGHT_PROVIDER"] = "/declared/planet-height"
    unresolved = render(generated(1), body="p3")
    assert "denser air" in unresolved["weatherFallback"]
    assert "weatherSource" not in unresolved
