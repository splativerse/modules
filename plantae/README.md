# Plantae

## Streamed vegetation

Botanist supplies an established root, lineage and height. The Rust
[prototype provider](src/prototype.rs) chooses a seeded recipe within a
tuft, spire, rounded or spreading habit. The [native growth compiler](native/reference/README.md)
grows it once per shared model. Field meshes use a bounded tessellation.
Ray selects representations from that same palette. Check `plantaeRevision`
in the surface manifest for the field geometry version.

Field revision 2 uses [18 named foliage profiles](src/foliage.rs) from
Studies dbd6db7. A lineage retains its profile across stature variants.
The surface manifest maps woody lineage IDs to names in `foliage`.
Botanist selects the habit by climate. Individual profiles within that
habit currently share the same climate preferences. Shared meshes group
leaves and needles into sprays and palm leaves into frond segments. A
tree over 4,000 triangles is regrown with fewer forks. The same resulting
mesh supplies the renderer with its coarse shape and optional detail bands.

Run from the modules repository root. The optional comparison uses the
[standalone build](../README.md#exercise-partial-configurations) and a
separate Studies checkout with its CLI dependencies installed.

```sh
cargo run --locked --example plantae -p plantae -- sample plantae.prototype 42
cargo run --locked --example plantae -p plantae -- sample plantae.foliage 42
python3 -B plantae/native/tests/foliage_reference.py ../studies target/debug/examples/plantae
python3 -B plantae/native/tests/current_studies.py ../studies build/plant-providers --sdk target/debug/examples/plantae --gallery build/study-reference
```

Use the actual Cargo target directory if overridden. The first comparison
checks all named descriptors, automatic choices and disabled cases.
The CLI check compares foliage and structural reach on Prairie grass, Open pine and
Rainforest canopy at seed 42. The previews show the Studies output.
The pinned [reference cases](native/reference/README.md#acceptance-data)
cover an earlier set of 23 recipes. Full seasonal growth and exact silhouettes remain outside these checks.

## Meadow sample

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

## Export a seed-head stand

From the modules workspace, compare the mature upright Prairie grass
preset with [Studies a02a0b8](https://github.com/splativerse/studies/tree/a02a0b8/plantae).
The example calls Plantae for each crown, Botanist for water, light and
repeat placement, and Plantae again for the resolved shoots and organs.
Only the development example depends on both crates. The nine-root
layout is a comparison fixture. World roots come from the placement query.

```sh
cargo run --locked --release -p plantae --example plantae -- stand \
  --preset "Prairie grass" --seed 42 --set mode=Stand \
  --set "reproduction=Seed heads" --set grassDensity=70 \
  --preview heads.png --export glb=heads.glb --json heads.json \
  --export blades=blades.bin --export poses=poses.bin
```

Each output is optional. The seed is an unsigned 32-bit integer. Density
ranges from 0 to 150 and defaults to 100. Set it to zero to see only the
founders. Other presets, organs and settings are outside this comparison.
Use the seed and density in the native JSON to repeat the command.

The PNG is a CPU inspection view with simple lighting and a flat soil
swatch. Only the plants go into the GLB. Use a viewer with
`EXT_mesh_gpu_instancing` support. One detailed focal plant and eight
lighter neighbours supply the shapes for 98 additional poses at seed
42 and density 70. Repeats use fewer stem segments. The expanded
scene has 220,805 vertices and 223,394 triangles.

### Inspect blade records

The raw buffers are headerless, little endian and Y up in metres. The
JSON gives each plant's zero-based `first_blade` and its array of blades.
The 64-byte shape matches the four vectors of the Studies Vulkan
`BLADE` record for upright grass, in founder-local coordinates.

| Offset | Three floats | Fourth float |
| --- | --- | --- |
| 0 | Root of blade | Length |
| 16 | Direction | Half width |
| 32 | Side vector | Bend |
| 48 | Linear RGB | Twist (style zero) |

Each 16-byte pose contains a zero-based founder index (u32), x, z and
turn in radians (three f32). The first nine poses are the founders.
Rotate the three vectors about Y and translate the origin by (x, 0, z)
once. Keep colour unchanged. Stems and seed heads are in the JSON and
GLB. These buffers are for comparison with a shader experiment. They
do not add a Ray scene format.

For local CPU timings use
`cargo test --locked --release -p plantae --example plantae -- --ignored --nocapture`.
The three measurements exclude file output, graphics transfers and drawing.
