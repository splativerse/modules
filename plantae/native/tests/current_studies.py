"""Optional sparse comparison against the local Studies CLI, outside the build."""
import argparse
import json
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from plantae_reference import row
from foliage_reference import compare

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("studies", type=Path)
parser.add_argument("build", type=Path)
parser.add_argument("--sdk", type=Path, help="also compare Rust foliage descriptors")
parser.add_argument("--seed", type=int, default=42)
parser.add_argument("--gallery", type=Path, help="also save unmodified Studies previews")
args = parser.parse_args()
if args.gallery:
    args.gallery.mkdir(parents=True, exist_ok=True)

# Explicitly compare shared measurements only. A named foliage model or
# change in lifecycle can affect the final silhouette independently.
for preset in ("Prairie grass", "Open pine", "Rainforest canopy"):
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "plant.json"
        command = ["./study", "plantae", "--preset", preset, "--seed", str(args.seed),
                   "--json", path]
        if args.gallery:
            name = preset.lower().replace(" ", "-")
            command.extend(["--preview", args.gallery.resolve() / f"{name}-{args.seed}.png"])
        subprocess.run(command, cwd=args.studies, check=True)
        specimen = json.loads(path.read_text())
    if specimen["seed"] != args.seed:
        raise ValueError("unexpected seed")
    reference = specimen["scale"]["earthReachM"]
    native = subprocess.check_output([args.build / "plantae_test", "--replay"],
                                     input=row(specimen)+"\n", text=True).split()
    value = float(native[0])
    print(f"{preset}   structural reach    Studies {reference:.9f} m    Plantae {value:.9f} m")
    if not math.isclose(value, reference, abs_tol=1e-9, rel_tol=1e-9):
        raise ValueError(f"{preset} structural reach differs at seed {args.seed}")

    if args.sdk:
        params = specimen["parameters"]
        env = json.loads(subprocess.check_output(["node", "--input-type=module", "-e", """
            import { express } from './plantae/src/model.js'
            const {water, reach, submerged} = express(JSON.parse(process.argv[1]))
            console.log(JSON.stringify({water, reach, submerged}))
        """, json.dumps(params)], cwd=args.studies))
        compare(args.sdk, params, env, specimen.get("foliage"))
        print(f"{preset}   foliage matched")
