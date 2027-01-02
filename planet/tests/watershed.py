"""Replay the 704/p2 land corner using a warm Planet cache and ordinary Splat."""
import argparse
import ctypes as ct
from unittest.mock import patch
import hashlib
import json
import math
import os
import resource
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

modules = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(modules / "planet/tools"))
import cache_store


def heights(env, offer, directions, *, reject=False):
    """Read the graph export through the same signed-height ABI as Ray."""
    lib = ct.CDLL(env["SPLATIVERSE_HEIGHT_PROVIDER"])
    lib.splat_height_open_v1.argtypes = [ct.c_char_p, ct.c_size_t, ct.c_double, ct.c_double]
    lib.splat_height_open_v1.restype = ct.c_void_p
    lib.splat_height_close_v1.argtypes = [ct.c_void_p]
    lib.splat_height_close_v1.restype = None
    lib.splat_height_sample_v1.argtypes = [ct.c_void_p, ct.POINTER(ct.c_double), ct.c_size_t, ct.POINTER(ct.c_float)]
    def load(data):
        raw = json.dumps(data, separators=(",", ":")).encode()
        recipe = data["recipe"]
        return lib.splat_height_open_v1(raw, len(raw), 1000 * recipe["radiusKm"], recipe["coverage"]/100)
    with patch.dict(os.environ, env):
        handle = load(offer)
        if reject:
            assert not handle
            return None
        assert handle, offer["terrain"]
        try:
            size = len(directions)
            up = (ct.c_double*(3*size))(*(v for p in directions for v in p))
            values = (ct.c_float*size)()
            assert lib.splat_height_sample_v1(handle, up, size, values) == 1
            return list(values)
        finally:
            lib.splat_height_close_v1(handle)


def check_height(env, offer, section):
    points = section["points"]
    values = heights(env, offer, [p["up"] for p in points])
    delta = max(abs(p["groundM"]-z) for p, z in zip(points, values))
    print("Signed height max bank error (m)", delta)
    assert delta < .001
    changed = dict(offer, banks=dict(offer["banks"]))
    strip = changed["banks"]["strips"][0]
    changed["banks"]["strips"] = [dict(strip, widthM=strip["widthM"]+1)]
    heights(env, changed, [], reject=True)


def check_worker(args, root, world, forms, env, station):
    """One wet disk read through two rotated habitat pages and a fresh worker."""
    looks = args.bin / "looks"
    env = dict(env, SPLATIVERSE_REGION_WORKER=str(looks), SPLATIVERSE_SURFACE_PROFILE="community-v4")
    scene = json.loads(subprocess.check_output(
        [looks, "p2", "--scenes", modules / "bodies/looks/scenes", "--epoch=18000",
         "--at=37.56491188446,-129.72430336", "--ray-forms", forms], env=env, input=world, timeout=30))
    files = scene["files"]
    worker = json.loads(files["surface.json"])
    grid = json.loads(files["planet.conditions"])
    digest = hashlib.sha256(files["planet.height"].encode()).hexdigest()
    assert worker["heightSource"] == grid["currentHeight"] == digest
    assert worker["currents"] == grid["currents"]
    offer = worker["groundSurvey"]
    assert offer == json.loads(files["planet.height"])
    centre = station["points"][16]
    _, y, z = centre["up"]
    along = (math.atan2(z, y)*2/math.pi+.5)*65536
    n = int(along)
    offset = (along-n)*128
    radius = worker["referenceRadiusM"]

    def page(face):
        cells, halo = [], []
        for j in range(-1, 9):
            for i in range(-1, 9):
                a, b = (i, j) if face == 2 else (j, i)
                f = face
                if a < 0:
                    f, a = 3-f, -a-1
                u = math.tan(((a+.5)/524288-.5)*math.pi/2)
                v = math.tan(((b+n*8+.5)/524288-.5)*math.pi/2)
                r = math.hypot(1, u, v)
                up = [u/r, 1/r, v/r] if f == 2 else [-1/r, -u/r, v/r]
                (cells if 0 <= i < 8 and 0 <= j < 8 else halo).append(up)
        # Real signed heights. A dry sea mask alone misses this inland water.
        for row, h in zip(cells + halo, heights(env, offer, cells + halo), strict=True):
            row.extend([h, 0, .03, 0])
        return dict(home=[face, 0, n] if face == 2 else [face, n, 0], cells=cells, halo=halo,
                    facts=True, heightSource=digest, radiusM=radius)

    a, b = page(2), page(1)
    west = dict(a, groundWindow=dict(x=0, z=offset, radius=2))
    east = dict(b, groundWindow=dict(x=offset, z=0, radius=2))
    row = 16*int(offset/16)
    draw = dict(a, detail=[0, row, 16, row+16])
    inland = dict(a, detail=[112, row, 128, row+16])
    path = root / "surface.json"
    path.write_text(files["surface.json"])
    cases = [west, east, draw, inland, west, inland]
    wire = "".join(json.dumps(q)+"\n" for q in cases)
    cmd = [looks, "--surface-worker", path]
    replies = subprocess.check_output(cmd, env=env, input=wire, text=True, timeout=30)
    assert replies == subprocess.check_output(cmd, env=env, input=wire, text=True, timeout=30)
    left, right, wet, dry, back, repeat = map(json.loads, replies.splitlines())
    assert left == back and dry == repeat
    assert wet["detail"]["supplied"] == 0 < dry["detail"]["supplied"]
    for result in (left, right):
        s = result["groundWindow"]["surface"]
        assert s["terrain"] == offer["terrain"] and s["base"] == offer["banks"]["base"]
        assert s["wet"] and s["contact"] == worker["contact"]
        assert abs(s["observation"]["height_m"] - centre["groundM"]) < 1e-6
        assert abs(s["stageM"] - station["levelM"]) < 1e-6
    assert left["groundWindow"]["surface"]["dryMaterials"] == right["groundWindow"]["surface"]["dryMaterials"]
    path.write_text(json.dumps(dict(worker, currents=[])))
    bad = subprocess.run(cmd, env=env, input=wire, text=True, capture_output=True, timeout=30)
    assert bad.returncode == 2 and "Channel mask differs" in bad.stderr
    print("Worker contact", digest, station["levelM"], dry["detail"]["supplied"], "dry details")


def replay(args, root):
    cache = root / "cache" / args.cache.name
    cache.mkdir(parents=True)
    env = dict(os.environ, SPLATIVERSE_SETTINGS=str(root / "settings"),
               SPLATIVERSE_HEIGHT_PROVIDER=str(args.bin / "libplanet_height.so"),
               SPLATIVERSE_TERRAIN_CACHE=str(cache))
    for key in ("SPLATIVERSE_SURFACE_PROFILE", "SPLATIVERSE_PLANET_PROFILE", "SPLATIVERSE_TERRAIN_LEASE", "SPLATIVERSE_TERRAIN_SESSION"):
        env.pop(key, None)
    world = subprocess.check_output([args.bin / "system", "704", "--with", "climate", "--with", "biosphere"])
    point = dict(id="spot", kind="scene", parent="p2", asset="survey/reference",
                 latitude=math.degrees(math.atan2(1, math.sqrt(2))), longitude=-135, height=0)
    (root / "profile").write_text(json.dumps(dict(graph="bodies.sample", modules=["bodies.planet"])))

    # Ask Looks to select the three actual camera footprints. No online
    # producer runs and no indexes in the operator's cache are changed.
    forms = ("planet scatter-v1 scatter-layered scatter-prototypes scatter-stream scatter-solid-stream "
             "scatter-detail-v1 height-source-stream-v1 height-source-detail-v1 bare ice ground landforms sea height-source-v1 height-source-radius-v1 "
             "weather-grid-v2 weather-sea-ice-v1 weather-currents-v1\nsun toward")
    charts = {}

    def visit(x, count):
        z = math.tan((x / 128 - .5) * math.pi / 2)
        lat = math.degrees(math.atan2(1, math.hypot(-1, z)))
        lon = math.degrees(math.atan2(-1, z))
        raw = subprocess.check_output(
            [args.bin / "looks", "p2", "--scenes", modules / "bodies/looks/scenes",
             f"--at={lat},{lon}", "--ray-forms", forms], input=world, timeout=30,
            env=dict(env, SPLATIVERSE_TERRAIN_CACHE=str(args.cache),
                     SPLATIVERSE_TERRAIN_SESSION=str(root), SPLATIVERSE_SURFACE_PROFILE="community-v3",
                     SPLATIVERSE_REGION_WORKER=str(args.bin / "looks")))
        offer = json.loads(json.loads(raw)["files"]["planet.height"])
        cells = [c for c in offer["recipe"]["reliefModel"]["mosaic-v1"] if c]
        assert len(cells) == count, "warm all five land surveys first"
        for cell in cells:
            previous = charts.setdefault(cell["index"], cell)
            assert previous == cell
        return offer

    offers = [visit(0, 3), visit(.5, 2), visit(1, 4)]
    assert len(charts) == 5
    cells = list(charts.values())

    def copy(cell):
        name = bytes(cell["digest"]).hex() + ".survey"
        shutil.copyfile(args.cache / name, cache / name)
        return cache / name

    for cell in cells:
        copy(cell)
    # Only copies ever face cache pressure. Hold the same live lease as
    # the launcher while inspecting, then release and evict the surveys.
    lease = cache.parent / ".live" / ("a" * 32)
    lease.mkdir(parents=True)
    env["SPLATIVERSE_TERRAIN_LEASE"] = str(lease)
    (cache.parent / ".eviction.lock").touch()

    def sample(i, width, members, forcing="body", up=None, widths=None, bank=None, seconds=0):
        if up is not None:
            x, y, z = up
            site = dict(point, latitude=math.degrees(math.asin(y)), longitude=math.degrees(math.atan2(x, z)))
        else:
            site = point
        (root / "world").write_bytes(world + b"\n" + json.dumps(site).encode() + b"\n")
        profile = dict(
            body="p2", recipe=offers[i]["recipe"], watershed=members, forcing=forcing, channel=True)
        if widths is not None:
            profile["channelWidthsM"] = widths
        if bank is not None:
            profile["bankSection"] = bank
        env["SPLATIVERSE_PLANET_PROFILE"] = json.dumps(profile)
        raw = subprocess.check_output(
            [args.splat, "graph", "--profile", root / "profile", "--world", root / "world",
             "--sample", "spot", "0", "0", "0", str(seconds), str(width), "p2"], env=env, timeout=30)
        target = json.loads(raw)["targets"][0]
        record = target["planet.watershed"]
        assert target["planet.surface"]["status"] == "available"
        event = target["planet.runoff"]
        if record["status"] == "unsupported":
            assert event["status"] == "unsupported"
            return None
        route = record["patch"]
        assert route.pop("terrain") == target["planet.surface"]["patch"]["terrain"] == offers[i]["terrain"]
        assert event["status"] == "available" and event["unit"] == "m3/s", event
        flow = event["patch"]
        assert flow["model"] == "water-event-v2" and flow["revision"].startswith(flow["model"] + "/")
        assert flow["terrain"] == offers[i]["terrain"] and flow["drainage"] == route["revision"]
        air = target["planet.conditions"]["patch"]
        assert flow["weather"] == air["revision"] and flow["tick"] == air["tick"]
        assert flow["reach"]["cell"] == route["cell"]
        assert flow["reach"]["dischargeM3S"] == event["value"]
        assert abs(flow["residualM3"]) < 1e-10 * max(1, flow["balance"]["rainM3"] + flow["balance"]["snowM3"])
        # The weather revision includes the active view. Compare all fluxes
        # and the catchment identity across different camera memberships.
        route["flow"] = {k: v for k, v in flow.items() if k not in ("weather", "revision", "terrain")}
        route["forcing"] = air["forcing"]
        return route

    with cache_store.locked(cache.parent / "producer.lock"):
        def pressure():
            return cache_store.trim(cache.parent, manual=True, policy=(1, 0, 80))
        with cache_store.locked(lease / "owner"):
            start = time.monotonic()
            expected = sample(0, 0, cells)
            assert expected and expected["receiver"] is not None
            assert len(cache_store.pins(cache.parent)) == 5
            assert pressure() == (False, 0)
            assert sample(1, 7.5, cells) == sample(2, 45, cells) == expected
        assert pressure()[0] and not list(cache.glob("*.survey"))
        env.pop("SPLATIVERSE_TERRAIN_LEASE")
        reverse = cells[::-1]
        for cell in reverse:
            copy(cell)
        assert sample(1, 7.5, reverse) == sample(0, 0, reverse) == expected
        print("Five fresh graph queries including pressure and reload", time.monotonic() - start, "s")
        event = expected["flow"]
        print(event["reach"], event["path"], event["terminal"], event["balance"], event["residualM3"])
        assert event["reach"]["dischargeM3S"] > 0 and event["upstream"] == [73728]
        assert event["terminal"] == "lake" and not event["truncated"]
        end = sample(0, 0, cells, up=event["outletCenter"])["flow"]
        assert end["reach"]["cell"] == event["reach"]["outlet"]
        assert end["reach"]["dischargeM3S"] == 0 and end["basin"]["storageM3"] > 0
        assert event["path"][-2] in end["upstream"]
        # Cell 73728 is the first cell on +Y. Its receiver is on -X.
        from_edge = math.tan(math.pi / 4 - math.pi / (4 * 192))
        n = math.hypot(1, from_edge, from_edge)
        source = sample(2, 0, cells, up=(-from_edge/n, 1/n, -from_edge/n))
        head = source["flow"]
        first, second = source["channel"], expected["channel"]
        assert first["to"] == second["from"] == event["reach"]["cell"]
        assert first["directions"][-1] == second["directions"][0]
        assert first["bedM"][-1] == second["bedM"][0] == expected["heightM"]
        for bed in (first, second):
            assert 0 < bed["riseM"] < bed["directRiseM"]
            assert len(bed["directions"]) == len(bed["bedM"])
            print("Potential channel", bed["from"], bed["to"], bed["lengthM"], bed["directRiseM"], bed["riseM"])
        assert head["path"] == [73728] + event["path"]
        assert math.isclose(head["reach"]["dischargeM3S"] * event["seconds"], event["reach"]["inflowM3"])
        dry = sample(1, 0, cells, dict(expected["forcing"], clear=True))
        assert dry["channel"] == expected["channel"]
        assert dry["revision"] == expected["revision"] and dry["flow"]["reach"]["dischargeM3S"] == 0
        assert dry["flow"]["balance"]["seaM3"] == 0 and dry["flow"]["terminal"] == "dry"
        # On both sides of the cube edge a one-metre bed has more
        # storage than this event delivers. The receiver still has rain.
        origin = (-from_edge/n, 1/n, -from_edge/n)
        wide = {73728: 1., 36864: 1.}
        trapped = sample(0, 0, cells, up=origin, widths=wide)["flow"]
        local = sample(0, 0, cells, widths=wide)["flow"]
        assert sample(2, 45, reverse, widths=wide)["flow"] == local
        assert local["reach"]["inflowM3"] == 0 and not local["upstream"]
        for link in (trapped, local):
            reach, pool = link["reach"], link["channelStorage"]
            assert link["current"] is None and pool["samples"] > 16000
            assert link["terminal"] == "channel pool" and reach["receiver"] is None
            assert reach["dischargeM3S"] == 0
            assert 0 < pool["storedM3"] == reach["localM3"] < pool["capacityM3"]
            print("Channel pool", reach["cell"], pool)
        assert math.isclose(local["balance"]["channelStorageM3"],
                            trapped["reach"]["localM3"] + local["reach"]["localM3"])
        # A narrower head spills just the excess across the same edge.
        slim = {73728: .1}
        spill = sample(1, 0, cells, up=origin, widths=slim)["flow"]
        delivery = sample(2, 0, reverse, widths=slim)["flow"]
        stored = spill["channelStorage"]["storedM3"]
        assert math.isclose(stored * 10, trapped["channelStorage"]["capacityM3"])
        excess = head["reach"]["localM3"] - stored
        assert excess > 0 and math.isclose(excess, delivery["reach"]["inflowM3"])
        assert math.isclose(excess, spill["reach"]["dischargeM3S"] * spill["seconds"])
        assert spill["path"] == head["path"] and delivery["upstream"] == [73728]
        print("Spilled across edge (m³)", excess)
        # A wet pair farther down the same catchment. The water follows
        # the ordered knots. Compare both sides of the shared junction.
        def check_current(flow):
            surface = flow["current"]
            assert surface["from"] == flow["reach"]["cell"]
            assert surface["to"] == flow["reach"]["receiver"]
            assert surface["dischargeM3S"] == flow["reach"]["dischargeM3S"] > 0
            assert surface["widthM"] == flow["channelStorage"]["widthM"]
            levels = surface["levelM"]
            assert all(a >= b for a, b in zip(levels, levels[1:]))
            for k, (z, bed, v, ice) in enumerate(zip(
                    levels, surface["bedM"], surface["speedMS"], surface["iceFraction"], strict=True)):
                assert 0 <= ice <= 1 and z > bed and v > 0
                assert math.isclose((z-bed)*surface["widthM"]*v, surface["dischargeM3S"])
                assert math.isclose(math.hypot(*surface["directions"][k]), 1.)
            print("Wet link", surface["from"], surface["to"], surface["dischargeM3S"],
                  levels[0], levels[-1], min(surface["speedMS"]), max(surface["speedMS"]))
            return surface
        crossing = check_current(spill)
        assert crossing["directions"] == first["directions"]
        assert crossing["iceFraction"][0] == 1
        next_site = second["directions"][-1]
        start = sample(0, 0, cells, up=next_site)["channel"]["directions"][-1]
        pair = {37250: 5., 37443: 9.}
        bank = dict(station=170, cutM=3.)
        left = sample(0, 0, cells, up=start, widths=pair, bank=bank)["flow"]
        assert sample(2, 45, reverse, up=start, widths=pair, bank=bank)["flow"] == left
        a = check_current(left)
        right = sample(1, 7.5, cells, up=a["directions"][-1], widths=pair, bank=bank)["flow"]
        b = check_current(right)
        for key in ("directions", "bedM", "levelM", "iceFraction"):
            assert a[key][-1] == b[key][0]
        assert b["iceFraction"][-1] == 0 and a["from"] in right["upstream"]
        assert right["reach"]["inflowM3"] >= left["seconds"]*a["dischargeM3S"] - 1.e-7
        clear = sample(1, 0, cells, dict(expected["forcing"], clear=True), start, widths=pair, bank=bank)["flow"]
        assert clear["current"] is None and clear["reach"]["dischargeM3S"] == 0
        # An incision study is distinct from the unmodified terrain.
        # Check both shoulders and the dry bed at the identical station.
        for wet in (left, right):
            report = wet["bank"]
            section = report["section"]
            points = section["points"]
            print("Bank stations contained", section["from"], report["contained"], "/", report["stations"])
            assert 0 < report["contained"] < report["stations"]
            print("Between stations", report["containedSpans"], "/", report["checkedSpans"],
                  report["maxSpacingM"], section["span"])
            assert report["checkedSpans"] == report["stations"]-1
            assert 0 < report["containedSpans"] < report["checkedSpans"]
            assert report["maxSpacingM"] <= 3.
            span = section["span"]
            assert span["contained"] and span["minDepthM"] > 0 and span["minBankM"] > 0
            assert section["contained"] and section["cutM"] == 3
            assert points[16]["depthM"] > 0 and points[16]["up"] == wet["current"]["directions"][170]
            assert points[16]["groundM"] == points[16]["originalM"] - 3
            assert all(p["depthM"] == 0 and p["groundM"] == p["originalM"] for p in (points[4], points[28]))
        assert left["bank"]["revision"] == clear["bank"]["revision"]
        assert clear["bank"]["contained"] == clear["bank"]["checkedSpans"] == 0
        assert clear["bank"]["section"]["span"] is None
        for p, q in zip(left["bank"]["section"]["points"], clear["bank"]["section"]["points"], strict=True):
            assert p["up"] == q["up"] and p["groundM"] == q["groundM"]
            assert q["depthM"] == 0
        # The outer endpoints remain uncut. Inside the chain, sample
        # both sides of the join from different resident survey sets.
        last = sample(1, 0, cells, up=start, widths=pair,
                      bank=dict(station=len(a["levelM"])-1, cutM=3.))["flow"]["bank"]
        first = sample(2, 0, reverse, up=a["directions"][-1], widths=pair,
                       bank=dict(station=0, cutM=3.))["flow"]["bank"]
        assert first["revision"] == last["revision"] == left["bank"]["revision"]
        inlet, outlet = first["section"], last["section"]
        assert inlet["contained"] and outlet["contained"]
        assert inlet["cutM"] == outlet["cutM"] == 3.
        assert inlet["levelM"] == outlet["levelM"] == a["levelM"][-1] - 3.
        assert inlet["points"][16] == outlet["points"][16]
        print("Joined bank level (m)", inlet["levelM"])
        export = dict(bank, cell=37250, export=True)
        wet = sample(0, 0, cells, up=start, widths=pair, bank=export)["flow"]["bank"]
        scene = subprocess.check_output(
            [args.bin / "looks", "p2", "--scenes", modules / "bodies/looks/scenes",
             "--at=34.58801576,-133.59411282", "--ray-forms", forms], input=world, env=env, timeout=30)
        source = json.loads(scene)["files"]["planet.height"]
        assert json.loads(source) == wet["heightSource"]
        assert len(json.loads(source)["banks"]["strips"]) == 2
        grid = json.loads(json.loads(scene)["files"]["planet.conditions"])
        assert grid["currentHeight"] == hashlib.sha256(source.encode()).hexdigest()
        assert grid["currents"] == wet["currents"]
        for link, branch in [(37250, left), (37443, right)]:
            sheets = [c for c in wet["currents"] if c["link"] == link]
            assert sum(len(c["knots"])-1 for c in sheets) == branch["bank"]["containedSpans"]
            for sheet in sheets:
                knots = sheet["knots"]
                assert len(knots) >= 2 and all(k[4] > 0 and 0 <= k[5] <= 1 for k in knots)
                assert all(a[3] >= b[3] for a,b in zip(knots, knots[1:]))
        print("Looks height source bytes", len(source.encode()))
        bare = sample(0, 0, cells, dict(expected["forcing"], clear=True), start, pair, export)["flow"]["bank"]
        assert wet["heightSource"] == bare["heightSource"]
        assert bare["currents"] == []
        check_height(env, wet["heightSource"], wet["section"])
        # A warm confluence and a direct sea receiver on the same planet.
        widths = {40704: 5.72, 40896: 9.9, 40897: 12.18}
        lat, lon = map(math.radians, [26.55162367, -134.296875])
        fork = math.cos(lat)*math.sin(lon), math.sin(lat), math.cos(lat)*math.cos(lon)
        coast = dict(cell=40897, station=257, cutM=5., export=True)
        joined = sample(0, 0, cells, up=fork, widths=widths, bank=coast, seconds=18000)["flow"]
        assert joined["path"] == [40897, 40898] and joined["terminal"] == "sea"
        assert set(joined["upstream"]) == {40704, 40896}
        bank = joined["bank"]
        sheets = {s["link"]:s["knots"] for s in bank["currents"]}
        assert len(bank["currents"]) == 3 and set(sheets) == set(widths)
        assert sheets[40704][-1][:4] == sheets[40896][-1][:4] == sheets[40897][0][:4]
        assert sheets[40897][-1][3] == 0 and bank["seaContacts"] == 1
        assert bank["section"]["span"]["seaContact"] and bank["section"]["span"]["minDepthM"] > 0
        assert len(sheets[40897]) == bank["containedSpans"] + 2
        check_height(env, bank["heightSource"], bank["section"])
        volume = 0.
        for link in joined["upstream"]:
            donor = sample(2, 0, reverse, up=sheets[link][0][:3], widths=widths, seconds=18000)["flow"]
            assert donor["reach"]["cell"] == link and donor["path"] == [link, 40897, 40898]
            volume += donor["reach"]["dischargeM3S"] * donor["seconds"]
        assert math.isclose(volume, joined["reach"]["inflowM3"])
        assert math.isclose(volume + joined["reach"]["localM3"],
                            joined["reach"]["dischargeM3S"] * joined["seconds"] + joined["channelStorage"]["storedM3"])
        print("At the sea", joined["reach"], bank["section"]["span"])
        # +Y to -X. The centre knot lies on the rotated cube seam.
        widths = {75648: 8.38, 75840: 1.35, 36875: 10.16}
        source = (-.6077505400572487, .6115647229696717, -.5065845148434278)
        seam = dict(cell=75840, station=153, cutM=5., export=True)
        brook = sample(0, 0, cells, up=source, widths=widths, bank=seam, seconds=18000)["flow"]
        brook_env = env.copy()
        assert brook["path"] == [75840, 36875, 37067, 37260, 37453, 37646, 37839, 38032]
        assert brook["terminal"] == "sea"
        sheets = {s["link"]:s["knots"] for s in brook["bank"]["currents"]}
        assert sheets[75840][-1][:4] == sheets[75648][-1][:4] == sheets[36875][0][:4]
        seam_section = brook["bank"]["section"]
        p = seam_section["points"][16]
        assert abs(p["up"][0]+p["up"][1]) < 1e-12 and p["depthM"] > 0
        assert seam_section["span"]["contained"] and sheets[75840][117][:3] == p["up"]
        assert abs(sheets[75840][117][3]-seam_section["levelM"]) < 1e-10
        for i in [116,118]:
            other = sample(2, 45, reverse, up=sheets[75840][i][:3], widths=widths, bank=seam, seconds=18000)["flow"]
            assert other["reach"]["cell"] == (75840 if i==116 else 36875)
            contact = other["bank"]["contact"]
            assert contact["wet"] and contact["terrain"] == other["bank"]["heightSource"]["terrain"]
            assert abs(contact["stageM"] - sheets[75840][i][3]) < 1e-6
            assert other["bank"]["section"] == seam_section
            assert other["bank"]["currents"] == brook["bank"]["currents"]
        check_height(env, brook["bank"]["heightSource"], seam_section)
        check_worker(args, root, world, forms, brook_env, seam_section)
        print("Brook at rotated seam", p, brook["path"])
        print("Largest child peak RSS (KiB)", resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)
        # Corrupt only a nonresident tributary. The map must refuse
        # the request even though the local surface itself is valid.
        offscreen = next(c for c in cells if c not in offers[1]["recipe"]["reliefModel"]["mosaic-v1"])
        copy(offscreen).write_bytes(b"damaged")
        assert sample(1, 0, cells) is None
        copy(offscreen)
        assert sample(1, 0, cells) == expected


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("splat", "bin", "cache"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    if not cache_store.NAMESPACE.fullmatch(args.cache.name):
        parser.error("select a cpu-… or gpu-… cache namespace")
    if not __debug__:
        parser.error("assertions required for verification")
    args.splat = args.splat.absolute()
    args.bin = args.bin.absolute()
    with tempfile.TemporaryDirectory() as tmp:
        replay(args, Path(tmp))
