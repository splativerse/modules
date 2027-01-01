"""A full surface page can answer the same disk as the graph sampler."""
import base64
import json
import math
import os
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

system, looks, sample, scenes = sys.argv[1:]
here = Path(__file__).resolve().parent
catalogue = subprocess.check_output([system, "5158", "--with", "climate", "--with", "biosphere"])
env = dict(os.environ, SPLATIVERSE_REGION_WORKER=looks)
env.pop('SPLATIVERSE_SURFACE_SHADERS', None)
env.pop('SPLATIVERSE_SURFACE_PROFILE', None)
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

    # The same worker produces ordinary render records when both ends
    # support bounded detail. Old resources never acquire new models.

    def records(reply):
        assert "error" not in reply, reply.get("error")
        buf = base64.b64decode(reply["records"])
        at = 4
        for _ in range(struct.unpack_from("<I", buf)[0]):
            size = buf[at]
            key = buf[at+1:at+1+size].decode()
            at += 1+size
            model, secondary, x, z, scale, turn = struct.unpack_from("<BBffff", buf, at)
            at += 18
            name, variant = reply["models"][model]
            yield key, secondary, (name, variant, x, z, scale, turn)
        assert at == len(buf)

    def placements(reply):
        detail = {}
        for key, secondary, placement in records(reply):
            if key.startswith("ground-1/"):
                assert key not in detail and secondary == 1
                detail[key] = placement
        assert len(detail) == reply["detail"]["supplied"] <= 4096
        return detail

    offer = forms.replace("scatter-stream", "scatter-stream scatter-solid-stream scatter-detail-v1")
    offered = json.loads(subprocess.check_output([looks, "p3", "--scenes", scenes, "--ray-forms", offer],
                                                input=catalogue, env=env))
    assert offered.get("terrain") == scene.get("terrain")
    assets = offered["files"]
    surface = json.loads(assets["surface.json"])
    scatter = json.loads(assets["surface.scatter.json"])
    stand = json.loads((here.parents[1]/"patch/sward.json").read_text())
    assert surface["groundProfile"] == stand and scatter["detailSpan"] == 16
    trial, = run(surface, south)
    patch = trial["groundWindow"]["patch"]
    assert all(s["inputs"]["sward"]["revision"] == 1 for s in patch["surveys"])
    stand_args = [sample, "--with=sward", *args[1:]]
    expected = json.loads(subprocess.check_output(stand_args, input=catalogue+json.dumps(site).encode(),
                          env=dict(env, SPLATIVERSE_TERRAIN_PROBE=str(probe), PROBE_RESULT="plain")))
    rows = patch["decisions"]
    assert rows == expected["targets"][0]["ground.layers"]["patch"]["decisions"]
    assert rows != a["groundWindow"]["patch"]["decisions"]
    assert len(scatter["prototypes"]) <= 72 and len(surface["detailModels"]) == 8
    for symbol, height in surface["detailModels"].items():
        obj = assets[symbol+".obj"].splitlines()
        assert obj[0] == "mtllib "+symbol+".mtl" and assets[symbol+".mtl"]
        assert abs(max(float(v.split()[2]) for v in obj if v.startswith("v "))-height) < 1e-6

    lower = dict(plain, detail=[39, 0, 46, 4])
    upper = dict(lower, home=north["home"], cells=north["cells"], halo=north["halo"], detail=[39,124,46,128])
    shifted = dict(plain, detail=[40, 0, 47, 4])
    one, two, three, restored = run(surface, lower, upper, shifted, south)
    assert restored == trial
    assert [two, one] == run(surface, upper, lower)
    lo, hi, moved = map(placements, [one, two, three])
    audited, = run(surface, dict(lower, placementAudit=True))
    omitted = audited["detail"].pop("workerOmitted")
    if "traversal" in audited:
        trace = audited.pop("traversal")
        assert trace["evaluations"] and trace["cacheHits"] and not trace["changed"]
    assert audited == one and len(omitted) + len(lo) == one["detail"]["admitted"]
    assert not lo.keys() & {key for key, _ in omitted}
    shaders = subprocess.run([sample, '--with=shaders', '--schema'], capture_output=True)
    if b'plantae.compute' in shaders.stdout:
        providers = [p["provider"] for p in json.loads(shaders.stdout)["capabilities"]
                     if p["provider"].endswith(".compute")]
        enabled = json.loads(subprocess.check_output([looks, 'p3', '--scenes', scenes, '--ray-forms', offer],
                             input=catalogue, env=dict(env, SPLATIVERSE_SURFACE_SHADERS='1')))
        active, = run(json.loads(enabled["files"]["surface.json"]), lower)
        assert sorted(active["detail"].pop("registeredCompute")) == sorted(providers)
        assert active == one
    assert lo and hi and not lo.keys() & hi.keys()
    assert {k:v for k,v in lo.items() if v[2]>=40} == {k:v for k,v in moved.items() if v[2]<46}
    emitted = lo | hi
    for row in rows:
        key = row["id"]
        assert (key in emitted) == row["admitted"]
        if key in emitted:
            name, variant, x, z, scale, turn = emitted[key]
            assert name == "ground-"+row["kind"]
            assert abs(x-row["owner"][1]%128-row["uv"][0]) < 1.1e-5
            assert abs(z-row["owner"][2]%128-row["uv"][1]) < 1.1e-5
            assert abs(scale*surface["detailModels"][name+str(variant)]-row["height_m"]) < 1e-6
    # Submit the actual catalogue. A reservation on the boundary must
    # survive the adapter, a change of page and removal of fine detail.
    def with_disk(capabilities):
        output = json.loads(subprocess.check_output([looks, "p3", "--scenes", scenes, "--ray-forms", capabilities],
                            input=catalogue+b"\n"+json.dumps(reserved).encode(), env=env))
        assert output["surfaceStream"]["groundReservations"] == 1
        assert output["surfaceStream"]["id"] != offered["surfaceStream"]["id"]
        return json.loads(output["files"]["surface.json"])

    def inside(reply, page):
        hits = set()
        outside = 0
        for key, _, (model, _, x, z, _, _) in records(reply):
            u, v = (math.tan(((128*n+p)/8388608-.5)*math.pi/2) for n,p in zip(page["home"][1:], (x,z)))
            norm = math.hypot(u, v, 1)
            distance = 6371000*math.dist((u/norm, -v/norm, 1/norm), (.5, 0, math.sqrt(.75)))
            if model == "ground-stand":
                assert distance >= 37
            if distance < 25:
                hits.add("detail" if key.startswith("ground-1/") else
                         "mineral" if model.startswith("mineral-") else "plant")
            else:
                outside += 1
        assert outside
        return hits

    # The same abiotic inputs drive a regional survey and a detailed
    # graph request. Life never supplies growth or placement in this profile.
    def community_files(extra=b'', version='community-v1', caps=offer):
        out = json.loads(subprocess.check_output([looks, "p3", "--scenes", scenes, "--ray-forms", caps],
                         input=catalogue+extra, env=dict(env, SPLATIVERSE_SURFACE_PROFILE=version)))
        return out["files"]

    def community(extra=b'', version='community-v1'):
        return json.loads(community_files(extra, version)["surface.json"])

    native = community()
    assert native["plantaeRevision"] == 2 and native["lineageRevision"] == 2
    assert set(native["foliage"]) == {row[0] for row in native["palette"]}
    assert all(name and name != "Automatic" for name in native["foliage"].values())
    path.write_text(json.dumps(dict(native, plantaeRevision=999)))
    unknown = subprocess.run([looks, "--surface-worker", path], input=json.dumps(plain)+"\n",
                             capture_output=True, text=True, timeout=30)
    assert "Unrecognized Plantae revision" in unknown.stdout + unknown.stderr, unknown
    assert native["canopyPalette"] == 1 and len(native["palette"]) < len(surface["palette"])
    assert native["groundProfile"] == json.loads((here.parents[1]/"patch/community.json").read_text())
    community_args = [sample, *("--with="+name.removeprefix("bodies.") for name in native["groundProfile"]["modules"]),
                      "site", "0", "0", "0", "0", "2", "p3"]
    result = json.loads(subprocess.check_output(community_args, input=catalogue+json.dumps(site).encode(),
                        env=dict(env, SPLATIVERSE_TERRAIN_PROBE=str(probe), PROBE_RESULT="plain")))["targets"][0]
    assert "botanist.community" in result and not any(k.startswith("life.") for k in result)
    disk, full, trees, restored = run(native, south, lower, dict(plain, woodyOnly=True, facts=False), lower)
    assert result["ground.layers"]["patch"]["decisions"] == disk["groundWindow"]["patch"]["decisions"]
    assert full == restored and full["facts"]["population"]["provider"] == "botanist.population"
    for survey in disk["groundWindow"]["patch"]["surveys"]:
        stand = survey["inputs"]["community"]
        assert "bodies.land-temperature" in stand["reads"]
        assert stand["inputs"]["temperature_k"] > 0
        mix = stand["cover"]["crown_mix"]
        assert set(mix) == {"pole", "compact", "branching"} and math.isclose(sum(mix.values()), 1)
    canopy = {k:v for k,_,v in records(trees)}
    assert canopy and canopy == {k:v for k,_,v in records(full) if k.startswith("stand-") and v[0]!="ground-tuft"}
    # A closed canopy can shed material and shelter shrubs even though
    # the field produced no meadow roots. Check across the page boundary.
    other, opposite, repeated = run(native, north, upper, south)
    assert repeated == disk
    page_roots = {k for reply in (full, opposite) for k, _, _ in records(reply) if k.startswith("stand-")}
    draws = placements(full) | placements(opposite)
    floor = disk["groundWindow"]["patch"]
    assert all(s["inputs"]["community"]["cover"]["density"] == 0 for s in floor["surveys"])
    assert {"botanist.forest-floor", "plantae.shedding"} <= floor["generators"].keys()
    assert "botanist.trials" not in floor["generators"]
    overlap = other["groundWindow"]["patch"]
    shared = [r for r in floor["decisions"] if math.dist(r["body_m"], overlap["centre_m"]) <= 2]
    assert shared == [r for r in overlap["decisions"] if math.dist(r["body_m"],floor["centre_m"]) <= 2]
    admitted = set()
    for row in shared:
        if row["kind"] == "stone":
            continue
        if row["kind"] in ("shrub","fern"):
            assert 0 <= row["shade"] <= 1
            assert row["sheltered_by"] in page_roots and "parent_id" not in row
        else:
            assert row["parent_id"] in page_roots
            assert native["foliage"][row["parent_lineage"]] == row["parent_foliage"]
            assert row["parent_stage"] == ("Mature" if row["parent_development"] < 57 else "Decline")
            if row["kind"] == "litter":
                assert row["variant"] == int(row["parent_foliage"] in
                    ("Fir","Pine","Larch","Sequoia","Douglas fir"))
        if row["admitted"]:
            admitted.add(row["kind"])
            assert draws[row["id"]][:2] == ("ground-"+row["kind"],row["variant"])
    assert admitted == {"shrub","fern","litter","deadwood"}
    # Partial cover lets the two layers compete. Every displaced root
    # must touch an admitted deposit with a traceable parent tree.
    edge = dict(south, **{k: [row[:5]+[.17,0.] for row in south[k]] for k in ("cells","halo")})
    edge_reply, = run(native, edge)
    claims = {r["id"]:r for r in edge_reply["groundWindow"]["patch"]["decisions"]}
    displaced = [r for r in claims.values() if r["reason"] == "surface_deposit"]
    assert {"tuft","short"} <= {r["kind"] for r in displaced}
    for root in displaced:
        drop = claims[root["blocked_by"]]
        assert not root["admitted"] and drop["admitted"] and drop["kind"] in ("litter","deadwood")
        assert root["blocked_by_parent"] == drop["parent_id"]
        assert math.dist(root["body_m"],drop["body_m"]) <= root["radius_m"]+drop["radius_m"]
    gap = dict(south, **{k: [row[:5]+[.3,0.] for row in south[k]] for k in ("cells","halo")})
    opening, = run(native,gap)
    opening = opening["groundWindow"]["patch"]
    assert all(s["inputs"]["canopy"] == 0 for s in opening["surveys"])
    assert {r["kind"] for r in opening["decisions"]} == {"stone","tuft","short","flower"}
    cleared, = run(dict(native, catalogue=native["catalogue"]+[reserved]), south)
    assert not cleared["groundWindow"]["patch"]["decisions"]
    assert cleared["groundWindow"]["patch"]["skipped"] > 0
    old = dict(native, detailModels={k:v for k,v in native["detailModels"].items()
                                   if not k.startswith(("ground-shrub","ground-fern","ground-deadwood","ground-litter"))})
    legacy, = run(old, south)
    assert legacy["groundWindow"]["patch"]["decisions"] == [r for r in floor["decisions"] if r["kind"]=="stone"]
    # Reducing penetrable soil leaves part of a closed canopy open to grass.
    mixed = dict(plain, **{k: [row[:-1]+[0.45] for row in lower[k]] for k in ("cells", "halo")})
    mixed_page, = run(native, mixed)
    assert any(k.startswith("stand-") and v[0]=="ground-tuft" for k,_,v in records(mixed_page))
    assert all(not k.startswith("growth-") for k,_,_ in records(full))
    dry = dict(plain, **{k: [row[:3]+[660.,14.,.1,0.] for row in lower[k]] for k in ("cells","halo")})
    dry_page, = run(native, dry)
    # The sward can batch secondary grass while keeping every root,
    # the wider survey and the original canopy palette.
    shoots = community(version='sward-stands')
    assert shoots["palette"] == surface["palette"] and shoots["groundProfile"] == surface["groundProfile"]
    assert "canopyPalette" not in shoots and shoots["standRevision"] == 1
    survey = dict(dry, woodyOnly=True, facts=False, coverV1=True)
    control, distant = run(surface, dry, survey)
    batched, focus, remote, repeated = run(shoots, dict(dry, placementAudit=True),
        dict(dry, placementAudit=True, detail=[32,0,48,16]), survey, dry)
    assert remote == distant and batched["facts"]["population"] == control["facts"]["population"]
    assert batched["standGroups"] == focus["standGroups"] and focus["detail"]["tapered"] > 0
    assert batched["records"] == repeated["records"] and "standGroups" not in repeated
    links = batched["standGroups"]
    assert links and set(links) == {k for k,s,v in records(batched) if s and v[0]=="ground-stand"}
    members = [k for ids in links.values() for k in ids]
    originals = {k:(s,v) for k,s,v in records(control)}
    assert len(members) == len(set(members)) and all(originals[k][0] for k in members)
    for k in members:
        del originals[k]
    assert originals == {k:(s,v) for k,s,v in records(batched) if k not in links}
    brush = community(version='sward-brush')
    assert brush["standRevision"] == 3
    left, right, far = run(brush, dict(dry, placementAudit=True, detail=[32,0,48,16]),
                           dict(dry, placementAudit=True, detail=[36,0,52,16]), survey)
    assert far == distant
    def stands(page):
        return {k:v for k,_,v in records(page) if v[0]=="ground-stand"}
    assert stands(left) == stands(right) and left["standGroups"] == right["standGroups"] == links
    covered = {(int(x//4), int(z//4)) for _,_,x,z,_,_ in stands(left).values()}
    for page in (left, right):
        assert page["facts"]["population"] == control["facts"]["population"]
        detail = page["detail"]
        by_form = detail["forms"]
        assert {"botanist.trials","lithos.trials","plantae.meadow"} <= detail["generators"].keys()
        assert detail["clearedPlots"] == 0
        assert sum(f["representedByStand"] for f in by_form.values()) == detail["representedByStand"] > 0
        assert sum(f["supplied"] for f in by_form.values()) == detail["supplied"]
        assert sum(sum(f["decisions"].values()) for f in by_form.values()) <= detail["examined"]
        for f in by_form.values():
            assert f["decisions"].get("admitted",0) == sum(f[k] for k in
                ("supplied","representedByStand","tapered","budgetOmitted"))
        for _,_,(name,_,x,z,_,_) in records(page):
            if name in ("ground-tuft", "ground-flower"):
                assert (int(x//4), int(z//4)) not in covered
    grouped = community(version='community-v2')
    assert grouped["standRevision"] == 1 and len(grouped["detailModels"]) == 18
    stand_page, detailed, coarse = run(grouped, dict(dry, placementAudit=True),
                                     dict(dry, detail=[32,0,48,16], placementAudit=True),
                                     dict(dry, woodyOnly=True, facts=False))
    assert "standGroups" in detailed, (detailed.keys(),detailed.get("error"))
    assert stand_page["standGroups"] == detailed["standGroups"]
    assert detailed["detail"]["tapered"] == len(detailed["detail"]["workerTapered"]) > 0
    bare = {k:v for k,_,v in records(dry_page) if k.startswith("stand-")}
    original = {k for k,v in bare.items() if v[0]=="ground-tuft"}
    singles = {k for k,_,v in records(stand_page) if v[0]=="ground-tuft"}
    aggregates = {k for k,_,v in records(stand_page) if v[0]=="ground-stand"}
    assert aggregates == stand_page["standGroups"].keys()
    linked = [k for ids in stand_page["standGroups"].values() for k in ids]
    assert len(linked) == len(set(linked)) and sorted(linked + list(singles)) == sorted(original)
    assert {k:v for k,_,v in records(coarse)} == {k:v for k,v in bare.items() if k not in original}
    assert stand_page["facts"]["population"] == dry_page["facts"]["population"]
    assert "standGroups" not in run(grouped, dry)[0]
    assert run(grouped, dict(dry, placementAudit=True))[0] == stand_page
    # Changes in drawing capabilities leave the graph and mesh intact.
    plain_assets = community_files(version='community-v3')
    grouped_assets = community_files(version='community-v3', caps=offer.replace("scatter-stream", "scatter-stream scatter-pieces-v1"))
    # The fitted palette requires complete optical support. A renderer
    # without the new hint still gets the ordinary tall stand.
    pieces_caps = offer.replace("scatter-stream", "scatter-stream scatter-pieces-v1")
    plain_shoots = community_files(version='sward-stands')
    optical_shoots = community_files(version='sward-stands', caps=pieces_caps)
    for variant in range(2):
        name = f"ground-stand{variant}.obj"
        mesh = optical_shoots[name]
        assert "# ray-piece-v1" in mesh
        assert "".join(line for line in mesh.splitlines(True)
                       if not line.startswith("# ray-piece-v1")) == plain_shoots[name]
        assert optical_shoots[f"ground-tuft{variant}.obj"] == plain_shoots[f"ground-tuft{variant}.obj"]
    aggregate_caps = pieces_caps.replace("scatter-stream", "scatter-stream scatter-aggregate-v1")
    assert community_files(version='community-v4', caps=pieces_caps) == grouped_assets
    assert community_files(version='community-v3', caps=aggregate_caps) == grouped_assets
    fitted_assets = community_files(version='community-v4', caps=aggregate_caps)
    fitted = json.loads(fitted_assets["surface.json"])
    assert fitted["standRevision"] == 2
    assert fitted["detailModels"] == json.loads(grouped_assets["surface.json"])["detailModels"]
    for obj, old in grouped_assets.items():
        if not obj.endswith(".obj"):
            continue
        if obj == "ground-stand1.obj":
            assert fitted_assets[obj].count("# ray-aggregate-v1") == 1
            assert fitted_assets[obj].count("\nf ") == old.count("\nf ")
            assert fitted_assets[obj].count("# ray-piece-v1") == old.count("# ray-piece-v1")
        else:
            assert fitted_assets[obj] == old
    # A capable renderer gets the same hints by default as with explicit opt-in.
    spectrum_caps = offer.replace("scatter-stream", "scatter-stream scatter-spectrum-v1")
    env.pop("RAY_SHAPE_DETAIL", None)
    assert community_files(version='community-v3') == plain_assets
    profiled = community_files(version='community-v3', caps=spectrum_caps)
    env["RAY_SHAPE_DETAIL"] = "1"
    assert community_files(version='community-v3', caps=spectrum_caps) == profiled
    env["RAY_SHAPE_DETAIL"] = "0"
    assert community_files(version='community-v3', caps=spectrum_caps) == plain_assets
    env.pop("RAY_SHAPE_DETAIL")
    assert profiled["surface.json"] == plain_assets["surface.json"]
    profiles = set()
    for name, original in plain_assets.items():
        if not name.endswith(".obj") or profiled[name] == original:
            continue
        source, bands = profiled[name].rsplit("\n# ray-spectrum-v1 ", 1)
        assert original == source
        low, high = map(int, bands.split())
        assert 0 <= low <= 7 and 0 <= high <= 7
        profiles.add((low, high))
    assert len(profiles) >= 2
    tall = json.loads(plain_assets["surface.json"])
    hinted = json.loads(grouped_assets["surface.json"])
    assert tall["groundProfile"] == json.loads((here.parents[1]/"patch/tallgrass.json").read_text())
    assert tall["detailModels"] == hinted["detailModels"]
    for model in tall["detailModels"]:
        obj = model + ".obj"
        src = plain_assets[obj]
        assert "# ray-piece" not in src
        if model.startswith("ground-stone"):
            assert grouped_assets[obj] == src
            continue
        assert grouped_assets[obj].startswith(src)
        materials = []
        for line in src.splitlines():
            if line.startswith("usemtl "):
                finish = line
            if line.startswith("f "):
                materials.append(finish)
        end = 0
        for hint in grouped_assets[obj][len(src):].splitlines():
            mark, version, first, count = hint.split()
            assert (mark,version) == ("#", "ray-piece-v1") and int(first) == end and int(count) > 0
            assert len(set(materials[end:end+int(count)])) == 1
            end += int(count)
        assert end == len(materials) > 0
    tall_args = [sample, *("--with="+name.removeprefix("bodies.") for name in tall["groundProfile"]["modules"]),
                 "site", "0", "0", "0", "0", "2", "p3"]
    target = json.loads(subprocess.check_output(tall_args, input=catalogue+json.dumps(site).encode(),
                        env=dict(env, SPLATIVERSE_TERRAIN_PROBE=str(probe), PROBE_RESULT="plain")))["targets"][0]
    tall_dry = dict(dry, detail=[32,0,48,16], placementAudit=True)
    snapshot, grass = run(tall, south, tall_dry)
    assert target["ground.layers"]["patch"]["decisions"] == snapshot["groundWindow"]["patch"]["decisions"]
    assert run(hinted, tall_dry)[0] == grass
    assert run(fitted, tall_dry)[0] == grass
    heights = [scale*tall["detailModels"][model+str(variant)] for _,_,(model,variant,_,_,scale,_) in records(grass)
               if model == "ground-stand"]
    assert heights and 1 <= min(heights) <= max(heights) <= 2.00001
    # A coarse layer is a bounded optical estimate. No extra roots or
    # changes to the woody records even in a mixed cell.
    remote = dict(dry, woodyOnly=True, facts=False, coverV1=True)
    def fractions(reply):
        layer = reply["coverV1"]
        assert layer["name"]+str(layer["variant"]) in tall["detailModels"]
        assert 0 < layer["areaRatio"] <= 16 and 0 < layer["heightM"] <= 2
        grid = base64.b64decode(layer["density"], validate=True)
        assert len(grid) == 64
        return grid
    old_style, layer, ocean = run(tall, dict(remote, coverV1=False), remote,
                                 dict(remote, cells=[row[:-1]+[1.] for row in dry["cells"]]))
    assert any(fractions(layer)) and not any(fractions(ocean))
    assert {k:v for k,v in layer.items() if k != "coverV1"} == old_style
    assert "coverV1" not in run(manifest, remote)[0]
    high = dict(remote, surveyLevel=3, home=[4,54613//8,remote["home"][2]//8])
    del high["halo"]
    for resource in (surface, native, grouped):
        for request in (remote, high):
            empty = dict(request, cells=[row[:-1]+[1.] for row in dry["cells"]])
            control, estimate, submerged, repeat = run(resource, dict(request,coverV1=False),
                                                        request, empty, request)
            assert estimate == repeat and estimate["coverV1"]["name"] == "ground-tuft"
            assert any(fractions(estimate)) and not any(fractions(submerged))
            assert {k:v for k,v in estimate.items() if k!="coverV1"} == control
    far, again = run(tall, high, remote)
    assert any(fractions(far)) and layer == again
    shore = dict(mixed, placementAudit=True)
    wet = dict(remote, cells=[row[:-1]+[1.] for row in dry["cells"]])
    fitted_far, fitted_layer, fitted_ocean, fitted_shore = run(fitted, high, remote, wet, shore)
    assert (fitted_far, fitted_layer, fitted_ocean) == (far, layer, ocean)
    assert fitted_shore == run(tall, shore)[0] and "standGroups" not in fitted_shore
    reserved_tall = community(b"\n"+json.dumps(reserved).encode(), version='community-v3')
    clear_layer, = run(reserved_tall, remote)
    assert 0 < sum(fractions(clear_layer)) < sum(fractions(layer))
    short_layer, = run(surface, remote)
    short_clear, = run(dict(surface, catalogue=surface["catalogue"]+[reserved]), remote)
    assert 0 < sum(fractions(short_clear)) < sum(fractions(short_layer))
    protected = community(b"\n"+json.dumps(reserved).encode(), version='community-v2')
    clear, = run(protected, dict(dry, detail=[36,0,52,8]))
    assert not inside(clear, dry)
    protected_shoots = community(b"\n"+json.dumps(reserved).encode(), version='sward-stands')
    clear, = run(protected_shoots, dict(dry, detail=[36,0,52,8]))
    assert not inside(clear, dry)
    near_water, = run(grouped, dict(mixed, placementAudit=True))
    assert "standGroups" not in near_water
    assert list(records(near_water)) == list(records(mixed_page))
    with_clear = community(b"\n"+json.dumps(reserved).encode())
    for reply, page in zip(run(with_clear, lower, upper), (lower,upper)):
        assert not inside(reply, page)
    mask = with_disk(offer)
    assert mask["catalogue"][-1] == reserved
    empty, opposite, coarse = run(mask, lower, upper, plain)
    assert not placements(empty) and not placements(opposite)
    assert empty["detail"]["clearedPlots"] > 0 and not empty["detail"]["forms"]
    assert {"plant", "detail", "mineral"} <= inside(one, lower) | inside(two, upper)
    assert not inside(empty, lower) and not inside(opposite, upper) and not inside(coarse, plain)
    assert not inside(run(with_disk(forms), plain)[0], plain)
    inspect = dict(plain, explain=dict(x=128/3, z=0, radius=8, limit=256, only=True))
    woody = dict(plain, woodyOnly=True, facts=False)
    reason, crowns = run(mask, inspect, woody)
    outcomes = {row["outcome"] for row in reason["explanation"]["decisions"]}
    assert "authored-exclusion" in outcomes and "established" not in outcomes
    assert not inside(crowns, woody)
    # A child on another planet cannot invalidate this host's resource.
    foreign = dict(reserved, parent="p2")
    unchanged = json.loads(subprocess.check_output([looks, "p3", "--scenes", scenes, "--ray-forms", offer],
                           input=catalogue+b"\n"+json.dumps(foreign).encode(), env=env))
    assert unchanged["files"]["surface.json"] == assets["surface.json"]
    assert "error" in run(manifest, lower)[0]
    for bad in ([0,0,17,4], [39,0,39,1], [39.1,0,46,4], [120,0,129,1]):
        assert "error" in run(surface, dict(plain, detail=bad))[0]
    dense, = run(surface, dict(plain, detail=[32,0,48,16]))
    assert len(placements(dense)) == min(4096,dense["detail"]["admitted"])
