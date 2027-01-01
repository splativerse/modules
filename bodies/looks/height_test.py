"""The headless inspector, scene address and terrain resource refer to one immutable survey."""
import hashlib
import json
import os
import subprocess
import sys

system, looks, sample, scenes = sys.argv[1:]
world = b"""{"id":"star","kind":"star","seed":17305}
{"id":"p2","kind":"planet","parent":"star","orbit":1.08157,"radius":1,"sea":0.61,"mass":1,"rock":0.610851}
"""
recipe = dict(landSeed=12,featureSeed=0,radiusKm=6371,peakKm=4,coverage=61,
              upliftPct=28,superUpliftPct=46,basinPct=38,marginPct=50,gorgePct=65,detailPct=0)
rows = subprocess.check_output([system, "-", "--with", "climate"],input=world)
caps = "planet bare ice ground landforms sea height-source-v1\nsun toward"
env = dict(os.environ, SPLATIVERSE_PLANET_PROFILE=json.dumps(dict(body="p2",recipe=recipe)))
for key in ("SPLATIVERSE_REGION_WORKER","SPLATIVERSE_PLANET_RELIEF"):
    env.pop(key,None)


def render(config, forms=caps, error=None):
    result = subprocess.run([looks,"p2","--scenes",scenes,"--at","7.7,45","--ray-forms",forms],
                            env=config, input=rows, capture_output=True, timeout=15)
    if error:
        assert result.returncode and error in result.stderr, result.stderr
        return
    assert result.returncode==0, result.stderr
    output = json.loads(result.stdout)
    assert "refused" not in output,output.get("refused")
    return output


control = render(dict(env,SPLATIVERSE_PLANET_PROFILE=""))
assert "(landforms plates)" in control["scene"] and "planet.height" not in control["files"]
other = render(dict(env,SPLATIVERSE_PLANET_PROFILE=json.dumps(dict(body="p1",recipe=recipe))))
assert control == other
render(env,caps.replace("height-source-v1",""),b"height-source-v1")
render(dict(env,SPLATIVERSE_PLANET_PROFILE=json.dumps(dict(body="p2",recipe=dict(recipe,coverage=60)))),
       error=b"sea coverage")
render(dict(env,SPLATIVERSE_PLANET_PROFILE=json.dumps(dict(body="p2",recipe=dict(recipe,radiusKm=5000)))),
       error=b"radius")
doc = render(env)
snapshot = doc["files"]["planet.height"].encode()
revision = hashlib.sha256(snapshot).hexdigest()
assert doc["heightSource"]==json.loads(snapshot)
assert doc["terrain"]==dict(referenceRadiusM=6371000,radiusExplicit=False,heightSource=revision)
assert doc["ground"]==doc["stand"]["planet"]=="1-height-"+revision
assert f'(height-source "planet.height" "{revision}")' in doc["scene"]
assert "(landforms plates)" not in doc["scene"]
result = subprocess.check_output([sample,"--with=planet","p2","0","0","1","0","0","p2"],input=world,env=env)
query = json.loads(result)["targets"][0]["planet.surface"]["patch"]
assert doc["heightSource"] == {k:query[k] for k in ("owner","revision","recipe","terrain")}
