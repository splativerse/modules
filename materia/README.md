# Materia pilot

Run `cargo test --offline --locked -p materia` from the workspace root.
The wetting and flotation queries return their inputs, rule revision and
reason. All queries run without assets or a renderer.

## World-space material sampling

[`tiling::patch_samples`](src/tiling.rs) ports the CPU [`patchSamples` function](https://github.com/splativerse/studies/blob/aa54ea858917a7b3492bd630490ffb7f2a86b202/materials/tiling.js#L1-L41).
Supply X and Z in metres, a positive tile width in metres, a `u32` seed and
a world-blend flag. Keep the origin, width and seed fixed across patches.
Grid mode gives one coordinate. World mode translates the same tile at
three lattice vertices and normalizes the fourth powers of their weights.

Use `blend` with a function returning all linear channels at once. UVs
have a top-left origin. The caller wraps them on both axes and handles
color conversion and normal normalization. For a discrete classification,
`dominant` takes the first strongest coordinate as in [`worldAt`](https://github.com/splativerse/studies/blob/aa54ea858917a7b3492bd630490ffb7f2a86b202/materials/ground.js#L74-L79).
The module omits the ground mask, map generation and shader effects.

[Tests](tests/tiling.rs) compare both triangle orientations with JavaScript
output and repeat the [study's seam and transect checks](https://github.com/splativerse/studies/blob/aa54ea858917a7b3492bd630490ffb7f2a86b202/materials/tiling.test.js).
Over 1,024 m with seed 1729, the synthetic signal's similarity at a
one-tile offset drops from 1.000 on the grid to 0.031678 with world blending.
Visual repetition on real surfaces remains untested.

## Surface evidence

The [earlier study](https://github.com/splativerse/studies/tree/6e16e25)
and [expanded study](https://github.com/splativerse/studies/tree/aa54ea8)
share the same non-ice [ground recipe](https://github.com/splativerse/studies/blob/aa54ea8/plantae/src/surfaces.js#L8-L24).
The reference values below come from running the isolated `ground`
function with `soil: 'Rock'` at each revision.

| Probe | Expected roughness | Status |
| --- | --- | --- |
| Ground with wetness 0, 50, 100 | 0.94, 0.75, 0.56 | Matched both revisions to absolute tolerance 1e-12 |
| Locked lens with moisture 1 | Original 0.02 | Pilot control, exact |
| Stone with moisture missing | Original 0.79 and a skipped rule | Pilot control, exact |

`resolve` takes wetness divided by 100. It applies the same slope to any
unlocked source, using its own dry roughness. This extends the study to
stone and other sources. The caller selects eligible finishes and must
exclude ice from this rule. The result precedes [surface detail](https://github.com/splativerse/studies/blob/aa54ea8/materials/surface.js#L185-L188)
and the [map export floor](https://github.com/splativerse/studies/blob/aa54ea8/materials/bake.js#L74).
Layer coverage, map generation, stochastic detail and rendering remain open.

## Flotation evidence

`buoyancy` compares body mass with displaced liquid mass. The caller
supplies a still liquid of known density and a rigid body's effective
displacement. A sealed cavity counts toward displacement. A flooded cavity
does not. Unknown flooding requires passing `None` for volume.

The compact ice control holds 917 kg, 1 m³ and 9.81 m/s² fixed. It floats
91.7% submerged in the water fixture (1000 kg/m³) and sinks in the methane
fixture (422 kg/m³). These are prescribed densities. Phase, pressure and
temperature checks belong to the medium provider. The prediction omits
surface tension, air buoyancy, drag, contacts and time integration.

## Select a sampler from a Studies export

Pass the exported tile seed, width and the recipe's `worldSampler` as
`world_sampler` to the [development command](../provider-dev/README.md).
Revision 2 of `materia.tiles` accepts both algorithms. Omit the field or
use 1 to replay the original translation. Use 2 for the bent lattice and
rotations in [Studies 572616e](https://github.com/splativerse/studies/blob/572616e/materials/tiling.js).
Both versions return the same grid when `world` is false.

```sh
cargo run -q --locked -p materia --example materia -- sample materia.tiles 263056 \
  '{"x_m":-0.3,"z_m":0.2,"tile_m":1,"world":true,"world_sampler":2}'
```

In Rust use `tiling::rotated_samples` for version 2. Iterate over
`taps()` for directional channels. Each tap gives a rotation in radians
from world X/Z to image X/Y, omitted from JSON at zero. For a top-left
image and tangent +Y normals, flip the vertical component into the
image frame, undo the rotation and transform back before accumulating.
The scalar `blend` helper has no normal conversion. A renderer that
only translates tiles can use the source maps with different placement.
