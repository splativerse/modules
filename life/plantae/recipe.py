"""Reconstruct a Plantae v1 specimen or sweep from the recorded catalog."""
import argparse
import hashlib
import json
import math
from pathlib import Path

HERE = Path(__file__).parent
CATALOG = json.loads((HERE / "catalog.json").read_text(encoding="utf8"))


def validate(parameters):
    fields = CATALOG["fields"]
    if set(parameters) != set(fields):
        raise ValueError(f"unexpected or missing inputs {set(parameters) ^ set(fields)}")
    for key, field in fields.items():
        value = parameters[key]
        if "items" in field:
            valid = value in field["items"]
        else:
            valid = type(value) in (float, int) and field["min"] <= value <= field["max"]
        if not valid:
            raise ValueError(f"invalid {key} value {value!r}")


def specimen(study, seed, patch):
    if type(seed) is not int or not 0 <= seed < 2**32:
        raise ValueError("seed must be an unsigned 32-bit integer")
    if not isinstance(patch, dict):
        raise ValueError("edits must be a JSON object")
    params = CATALOG["defaults"] | CATALOG["studies"][study]["overrides"] | patch
    validate(params)
    return dict(version=1, seed=seed, parameters=params)


def sample(key, i, n):
    field = CATALOG["fields"][key]
    if key == "orbit":
        return math.floor(360 * i / n + 0.5)
    t = i / (n - 1)
    if "items" in field:
        return field["items"][math.floor(t * (len(field["items"]) - 1) + 0.5)]
    lo, hi = field["min"], field["max"]
    v = lo * (hi / lo)**t if field["logarithmic"] else lo + (hi - lo) * t
    if key == "stature":
        v = float(format(v, ".3g"))
        return int(v) if v.is_integer() else v
    return math.floor(v + 0.5)


def sweep(plant, axes, n):
    d = len(axes)
    if d not in (2, 3, 6, 8) or len(set(axes)) != d or set(axes) - CATALOG["fields"].keys():
        raise ValueError("choose 2, 3, 6 or 8 different field names")
    sizes = {2: (2, 3, 4, 6, 8), 3: (2, 3, 4, 5, 6), 6: (2, 3), 8: (2,)}[d]
    if d <= 3 and any("items" in CATALOG["fields"][k] for k in axes):
        sizes = (2, 3, 4)
    if n not in sizes:
        raise ValueError(f"valid resolutions for these axes are {sizes}")
    across = math.ceil(math.sqrt(n)) if d == 3 else n ** (d // 2 - 1)
    tiles = n if d == 3 else across**2
    rows = [[None] * (n * across) for _ in range(n * math.ceil(tiles / across))]
    samples = []
    for tile in range(tiles):
        top, left = divmod(tile, across)
        for y in range(n):
            for x in range(n):
                row, col = top * n + y, left * n + x
                digits = [x, y]
                if d == 3:
                    digits.append(tile)
                else:
                    for power in range(1, d // 2):
                        digits.extend((k // n**power) % n for k in (col, row))
                edits = {key: sample(key, i, n) for key, i in zip(axes, digits)}
                rows[row][col] = plant["parameters"] | edits
                samples.append([row, col, *edits.values()])
    return dict(version=1, seed=plant["seed"], base=plant["parameters"], axes=axes,
                n=n, rows=rows), samples


def check():
    count = 0
    for line in (HERE / "arrays.jsonl").read_text(encoding="utf8").splitlines():
        case = json.loads(line)
        base = specimen(case["study"], CATALOG["seed"], {})
        array, samples = sweep(base, case["axes"], case["n"])
        packed = json.dumps(samples, separators=(",", ":"), ensure_ascii=False).encode()
        if (hashlib.sha256(packed).hexdigest() != case["sha256"]
                or len(samples) != case["count"] or len(array["rows"]) != case["height"]
                or len(array["rows"][0]) != case["width"]):
            raise ValueError(f"layout mismatch for {case['study']} {case['axes']}")
        for row in array["rows"]:
            for cell in row:
                if cell is not None:
                    validate(cell)
                    count += 1
    print(f"Matched all reference layouts with {count} populated cells")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("study", nargs="?", choices=CATALOG["studies"])
    cli.add_argument("--seed", type=int, default=CATALOG["seed"])
    cli.add_argument("--patch", default="{}", help="JSON object of parameter overrides")
    cli.add_argument("--axes", nargs="+", help="override the study axes for an array")
    cli.add_argument("-n", type=int, help="export an array at this resolution")
    cli.add_argument("--check", action="store_true", help="compare with the Three.js sweep fixtures")
    args = cli.parse_args()
    if args.check:
        return check()
    if args.study is None:
        cli.error("supply a study or --check")
    if args.axes and args.n is None:
        cli.error("--axes requires -n")
    try:
        output = specimen(args.study, args.seed, json.loads(args.patch))
        if args.n is not None:
            axes = args.axes or CATALOG["studies"][args.study]["axes"]
            output, _ = sweep(output, axes, args.n)
    except ValueError as error:
        cli.error(str(error))
    print(json.dumps(output, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
