"""Drive the native test from the independent v1 catalog and reference observations."""
import json
import math
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "reference"))
from recipe import CATALOG, HERE, check, specimen, sweep


def row(plant):
    def code(key):
        value = plant["parameters"][key]
        items = CATALOG["fields"][key].get("items")
        return items.index(value) if items else value
    return " ".join(map(str, [plant["seed"], *map(code, CATALOG["defaults"])]))


def records(name):
    return [json.loads(line) for line in (HERE / name).read_text(encoding="utf8").splitlines()]


def replay(executable, rows):
    run = subprocess.run([executable, "--replay"], input="\n".join(rows), text=True,
                         stdout=subprocess.PIPE, check=True)
    lines = run.stdout.splitlines()
    if len(lines) != len(rows):
        raise ValueError("incomplete replay")
    return lines


def landmarks(case):
    condition = case["condition"]
    return [*case["orders"], condition["attached"], condition["dropped"], condition["leafFall"],
            case["blades"], case["organs"], *case["lastTip"], *(case["firstBlade"] or []),
            *(case["firstBud"] or [])]


def main(expression, growth, geometry):
    cases = records("specimens.jsonl")
    rows = [row(specimen(r["study"], r["seed"], r["patch"])) for r in cases]
    groups = ("Shoots", "Standing dead wood", "Clonal stems", "Spines", "Blades", "Reproductive organs")
    for i, line in enumerate(replay(geometry, rows)):
        counts = list(map(int, line.split()))
        expected = [cases[i]["full"].get(key, 0) for key in groups]
        if counts != expected:
            raise ValueError(f"case {i+1} full mesh groups: {counts} vs {expected}")
    print(f"Matched full mesh triangle counts by group for {len(cases)} specimens.")
    check()
    for layout in records("arrays.jsonl"):
        base = specimen(layout["study"], CATALOG["seed"], {})
        grid, _ = sweep(base, layout["axes"], layout["n"])
        rows.extend(row(dict(seed=grid["seed"], parameters=p))
                    for cells in grid["rows"] for p in cells if p is not None)
    if len(cases) != 87 or len(rows) - len(cases) != 2582:
        raise ValueError("incomplete fixture set")
    absolute = relative = 0
    structures = replay(growth, rows)
    for i, line in enumerate(replay(expression, rows)):
        reach, energy, daylight, state = line.split(maxsplit=3)
        values = float(reach), float(energy), float(daylight)
        if not (0 < values[0] <= 100 and 0 <= values[1] <= 1 and 0 <= values[2] <= 24):
            raise ValueError(f"invalid response for {rows[i]}")
        if i >= len(cases):
            continue
        case = cases[i]
        if state != case["condition"]["state"]:
            raise ValueError(f"case {i+1}: {state} vs {case['condition']['state']}")
        measured = list(map(float, structures[i].split()))
        expected = landmarks(case)
        if len(measured) != len(expected) or measured[:9] != expected[:9]:
            raise ValueError(f"case {i+1}: {measured} vs {expected}")
        if case["firstBlade"] and measured[12:14] != expected[12:14]:
            raise ValueError(f"case {i+1}: mismatched blade attachment")
        for value, reference in zip([*values, *measured],
                                    [case["reach"], case["energy"], case["daylight"], *expected]):
            diff = abs(value - reference)
            absolute = max(absolute, diff)
            if reference:
                relative = max(relative, diff / abs(reference))
            if not math.isclose(value, reference, abs_tol=1e-12, rel_tol=1e-12):
                raise ValueError(f"case {i+1}: {value} vs {reference}")
    print(f"Matched {len(cases)} expressions and attachment samples, max absolute error {absolute:g}, "
          f"max relative error (nonzero references) {relative:g}. "
          f"Checked {len(rows)-len(cases)} sweep responses for valid ranges and attachment trees.")


if __name__ == "__main__":
    main(*sys.argv[1:])
