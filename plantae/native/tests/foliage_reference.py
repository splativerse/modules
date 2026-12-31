"""Compare foliage descriptors to the current Studies implementation without a viewer."""
import argparse
import json
import math
from pathlib import Path
import subprocess

def compare(executable, params, env, expected):
    query = {k:params[k] for k in ("foliage","extension","stature","support","blade","habit")}
    query.update({k:env[k] for k in ("reach","submerged","water")})
    answer = json.loads(subprocess.check_output([executable, "sample", "plantae.foliage", "42",
                                                json.dumps(query)]))["output"]
    if expected is None:
        assert answer is None, (query, answer)
        return
    assert answer.keys() == expected.keys()
    for k, value in expected.items():
        if isinstance(value, str):
            assert answer[k] == value, (query,k,value,answer[k])
        else:
            assert math.isclose(answer[k], value, rel_tol=1e-12, abs_tol=1e-12), (query,k,value,answer[k])

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('studies',type=Path)
    parser.add_argument('executable',type=Path)
    args=parser.parse_args()
    cases=json.loads(subprocess.check_output(["node","--input-type=module","-e", """
        import { foliage, foliageModel } from './plantae/src/foliage.js'
        const p = {support:80, blade:55, stature:24, habit:87, extension:'Upright', foliage:'Automatic'}
        const env = {reach:12, water:0.63, submerged:0}
        const checks = []
        function add(overrides, site={}) {
            const q={...p,...overrides}, e={...env,...site}
            checks.push([q,e,foliageModel(q,e)])
        }
        for (const name of Object.keys(foliage)) add({foliage:name})
        add({blade:15}); add({blade:15,habit:68}); add({support:40}); add({blade:0})
        add({foliage:'Oak'},{submerged:0.51}); add({foliage:'Oak',extension:'Kelp'})
        add({foliage:'Fan palm',extension:'Runner'})
        console.log(JSON.stringify(checks))
    """], cwd=args.studies))
    for case in cases:
        compare(args.executable,*case)
    print(f"{len(cases)} matched foliage descriptors and controls")

if __name__=="__main__":
    main()
