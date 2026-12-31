#!/usr/bin/env python3
import json, math, os, sys, time
mode = os.environ["PROBE_RESULT"]
if sys.argv[1:] == ["--forms"]:
    if mode == "timeout": time.sleep(15)
    if mode == "no-forms": sys.exit(1)
    if mode == "oversize": print(" " * 30000)
    if mode.startswith("forms:"):
        print(mode[6:])
    else:
        print(json.dumps({"ray.terrain": {"point": ["1"], "footprint": ["1"]}}))
    sys.exit()
_, flag, terrain, lat, lon, *radius, cell = sys.argv
assert flag == ("--footprint" if radius else "--point")
if radius and mode.startswith("forms:"):
    open(sys.argv[0] + ".unexpected", "w").close()
if mode == "hang":
    time.sleep(15)
if mode == "flood":
    print(" " * 30000)
base = dict(provider="ray.terrain", revision=1, terrain=terrain,
            latitudeDeg=float(lat), longitudeDeg=float(lon), radiusM=0, cellM=float(cell),
            referenceRadiusM=6371000, seaFraction=.71 if terrain=="1-plates" else float(terrain.split("-sea")[1]))
result = dict(base, groundM=-15, seaLevelM=-3, depthM=12, seaCovered=True)
if radius:
    if mode == "old": sys.exit(1)
    assert float(lat) == 0 or mode == "plain"
    arc = math.degrees(float(radius[0])/6371000)
    center = dict(result, name="center")
    if mode in ("dry","exposed","plain"): center.update(groundM=4, depthM=0, seaCovered=False)
    if mode == "plain":
        center["groundM"] = float(os.environ.get("PLAIN_HEIGHT_M", 4))
        grade = float(os.environ.get("PLAIN_GRADE", 0))
    points = [center]
    for name, east, north in [("east",1,0),("west",-1,0),("north",0,1),("south",0,-1)]:
        covered = mode not in ("exposed","plain") and east + north > 0
        if mode == "plain":
            # Great-circle cardinal offsets for tests at arbitrary cube seams.
            a, d = math.radians(float(lat)), math.radians(arc)
            y = math.sin(a)*math.cos(d) + north*math.cos(a)*math.sin(d)
            z = math.cos(a)*math.cos(d) - north*math.sin(a)*math.sin(d)
            x = east*math.sin(d)
            points.append(dict(center, name=name, groundM=center["groundM"] + east*float(radius[0])*grade,
                               latitudeDeg=math.degrees(math.atan2(y, math.hypot(x,z))),
                               longitudeDeg=math.remainder(float(lon)+math.degrees(math.atan2(x,z)),360)))
            continue
        points.append(dict(result, name=name, latitudeDeg=arc*north,
                           longitudeDeg=math.remainder(float(lon)+arc*east,360), groundM=-15 if covered else 1,
                           depthM=12 if covered else 0, seaCovered=covered))
    result = dict(base, radiusM=float(radius[0]), points=points)
    if mode == "short": points.pop()
    elif mode == "reordered": points.reverse()
    elif mode == "extra": points.append(points[0])
    elif mode.startswith("point:"): points[-1].update(json.loads(mode[6:]))
    elif mode == "level": points[-1]["seaLevelM"] = -4
    elif mode.startswith("{"): result.update(json.loads(mode))
elif mode.startswith("{"): result.update(json.loads(mode))
print(json.dumps(result))
