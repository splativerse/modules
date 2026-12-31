# Plantae meadow sample

Run `cargo test --locked -p plantae` from the workspace. The pilot
reports local shoot tips and the ground reserved at each root.
The flower tip uses horizontal x and y followed by height in metres.

## Choose a grass form

Use `grass::GrassEnvelope` through `splat_provider::Provider` with an owner
seed and `grass::Site { form, moisture }`. The form selects a base recipe
from [Botanist](https://github.com/splativerse/studies/blob/aa54ea8/botanist/src/model.js).
The resolved water index ranges from 0 to 1. Keep these measurements
separate when planning a stand.

| Output in metres | Use |
| --- | --- |
| `reach_m` | Founder reach for grass repeat density |
| `radius_m` | Protected base at the root |
| `height_m` | Highest shoot tip, as in the pilot |
| `crown_height_m`, `crown_radius_m` | Potential crown including leaf tips, following [applyCondition](https://github.com/splativerse/studies/blob/aa54ea8/plantae/src/season.js) |

For the Node comparison at seed 1729, merge the Prairie grass preset
with each form's overrides, set loam wetness to 27.5 and call `grow`.
The Rust test checks all nine shoot and leaf counts and compares the
highest shoot endpoint and both crown dimensions within 1e-12 m.
Buffalograss reaches a 0.1004 m crown and big bluestem reaches 1.2761 m.
The clonal forms include offsets along the runner or rhizome. Shoot
counts exclude that connecting axis. The comparison uses mature base
traits without climate selection or the survey's lineage perturbations.

A wider comparison used seeds 0, 1, 1729, 65432 and 4294967295 and
water indices 0, 0.1, 0.5, 0.875 and 1. Across all 225 combinations
with the nine forms, shoot and leaf counts matched. The largest absolute
difference among reach, base radius, shoot height and the two crown
dimensions was below 4.45e-16 m.

## Reproduce the pilot growth check

The [earlier study](https://github.com/splativerse/studies/tree/6e16e25/plantae)
and [expanded study](https://github.com/splativerse/studies/tree/aa54ea8/plantae)
returned the same primary shoot heights and bloom size in the following
Node runs with Three.js 0.180.0.

- In `src/model.js`, merge `defaults` with the first recipe in each of
  `Prairie grass` and `Meadow blooms`. To isolate a tall single stem set
  the flower's stature to 1.5 m, habit to 86, forks to 0 and temp to 23 °C.
- Call `src/grow.js`'s `grow` at seed 1729 with wetness 0, 27.5 and 55.
  Loam yields water indices 0, 0.5 and 1. Compare the highest primary
  axis endpoint and the flower's terminal organ size within 1e-12 m.
  At full water the respective grass and flower tips reach 0.9931 and
  1.3851 m. The test also checks the horizontal flower tip coordinates.
- Compare the expanded study's `botanist/src/space.js` basal radii from
  `footprint` at a 0.25 m step. The sample supplies these with the growth
  envelope so a placement provider can consume them independently.

Call `grow_flower` for the single stem alone. The pilot combines that
stem with `Grass::Perennial`. The port preserves the 32-bit growth and
reproductive streams. Folding the upper seed word extends the input
range but allows collisions. Water is the sole environmental control.
Other climates, growth stages, branching, motion and study comparisons
for blade and petal geometry and colour remain open.

## Inspect a mesh

`mesh::wavefront(placement_id, &growth, flower)` returns OBJ and MTL
text for a static illustration. Supply the material library path in the
OBJ header. The root sits at the local origin with X east, Y up and
negative Z north. Coordinates are in metres. The stem reaches the
recorded flower tip and the tallest folded blade reaches the tuft height.
The gold disk and petals extend beyond the stem tip. These thin surfaces
are intended for viewing, without enclosed volumes or collision hulls.
