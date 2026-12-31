"""Inspect the same material with and without the optional interaction, even without Life."""
import json
import math
import os
import subprocess
import sys

sample, system = sys.argv[1:]
world = subprocess.check_output([system, "17305", "--with", "climate"])
name = "lithos.granite"


def inspect(profile, enabled=True):
    args = ["--with=mineral-finish"] if enabled else []
    env = dict(os.environ, SPLATIVERSE_MINERAL_FINISH=json.dumps(profile))
    answer = subprocess.check_output([sample, *args, "p2", "0", "0", "0", "0", "0", "p2"],
                                     input=world, env=env, timeout=10)
    return json.loads(answer)["targets"][0]


schema = json.loads(subprocess.check_output([sample, "--with=mineral-finish", "--schema"]))
assert any(c["provider"] == name and c["forms"] == [dict(name="pbr-tile", fields=["1", "metres", "unorm8"])]
           for c in schema["capabilities"])
base = inspect({}, False)
assert name not in base
selected = inspect({})
assert selected["bodies.column-gravity"] == base["bodies.column-gravity"]
dry = selected[name]
offer = dry["patch"]["offer"]
assert dry["patch"]["finish"] is None and dry["value"] == offer["dry_roughness"]
assert offer["owner"] == name and offer["form"] == "pbr-tile/1"
assert offer["max_raw_bytes"] == 9 * max(offer["sides"]) ** 2
missing, zero, wet, locked = [
    inspect(dict(wetting=True, **p))[name]
    for p in ({}, dict(moisture=0), dict(moisture=0.6), dict(moisture=0.6, locked=True))
]
for observation in (dry, missing, zero, wet, locked):
    assert observation["status"] == "available" and "maps" not in observation["patch"]
    assert observation["patch"]["offer"] == offer
assert missing["value"] == zero["value"] == locked["value"] == dry["value"]
assert missing["patch"]["finish"]["moisture"] is None
assert zero["patch"]["finish"]["moisture"] == 0
assert missing["patch"]["finish"]["reason"] != zero["patch"]["finish"]["reason"]
assert locked["patch"]["finish"]["locked"]
assert math.isclose(wet["value"], dry["value"] - 0.38 * 0.6)
