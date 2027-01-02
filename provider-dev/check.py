"""Replay each advertised native example in fresh processes after cargo build --examples."""
import json
from pathlib import Path
import subprocess
import sys
from stand import check_stand


def call(binary, *args, data=None, error=False):
    proc = subprocess.run([binary, *args], input=data or "", capture_output=True,
                          text=True, timeout=20)
    if error:
        assert proc.returncode == 2 and not proc.stdout and json.loads(proc.stderr)["error"]
        return
    assert proc.returncode == 0 and not proc.stderr, (args, proc.stderr)
    return json.loads(proc.stdout)


def check(directory):
    names = set()
    for module in ["life", "plantae", "botanist", "lithos", "materia"]:
        binary = directory / module
        listings = call(binary, "list")
        assert listings
        for spec in listings:
            name = spec["name"]
            assert name.startswith(module + ".") and name not in names
            names.add(name)
            args = ("sample", name, "263056")
            result = call(binary, *args)
            assert result["name"] == name and result["revision"] == spec["revision"]
            assert result["input"] == spec["example"] and result["seed"] == args[-1]
            assert result["output"] is not None
            saved = json.dumps(result["input"])
            assert result == call(binary, *args, saved)
            assert result == call(binary, *args, "-", data=saved)
            call(binary, *args, json.dumps({**spec["example"], "typo": 0}), error=True)
            if name == "materia.tiles":
                site = result["input"].copy()
                assert site.pop("world_sampler") == 2
                v1 = call(binary, *args, json.dumps(site))["output"]
                assert v1 != result["output"]
                assert v1 == call(binary, *args, json.dumps(dict(site, world_sampler=1)))["output"]
                call(binary, *args, json.dumps(dict(site, world_sampler=3)), error=True)
            if name == "botanist.grass_repeats":
                site = result["input"]
                site["founders"][0]["id"] = 2**64 - 1
                wide = call(binary, *args, json.dumps(site))
                assert wide["output"] and all(r["source_id"] == str(2**64 - 1)
                                              for r in wide["output"])
                assert wide == call(binary, *args, "-", data=json.dumps(wide["input"]))
    tall = call(directory / "plantae", "sample", "plantae.tallgrass", "42")["output"]
    assert 1 <= tall["tuft_height_m"] <= 2 and tall["flower_height_m"] > tall["tuft_height_m"]
    short = call(directory / "botanist", "sample", "botanist.understory", "42")["output"]
    assert short and all(not row["flower"] and row["radius_m"] == .02 for row in short)
    call(directory / "materia", "sample", "materia.tiles", str(2**32), error=True)
    # Pass only the traits Botanist uses. A locally absent lineage keeps
    # its identity in the pool even when no member of it establishes here.
    pool = call(directory / "botanist", "sample", "botanist.pool", "42")["output"]
    assert pool["id"] == "life-1-14862763889736697544"
    cover = next(x["example"] for x in call(directory / "botanist", "list")
                 if x["name"] == "botanist.cover")
    keys = cover["species"][0].keys()
    cover["species"] = [{k: str(row[k]) if k == "spatial_key" else row[k] for k in keys}
                        for row in pool["lineages"]]
    answer = call(directory / "botanist", "sample", "botanist.cover", "42",
                  "-", data=json.dumps(cover))["output"]
    assert abs(answer["ground"] - 0.6808346862359432) < 1e-14
    assert abs(answer["canopy"] - 0.3959475760855745) < 1e-14
    check_stand(directory / "plantae")
    print("Replayed", len(names), "providers:", ", ".join(sorted(names)))


if __name__ == "__main__":
    check(Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/examples"))
