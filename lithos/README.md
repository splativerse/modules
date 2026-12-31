# Lithos

Run `cargo test --offline --locked -p lithos` from the workspace. The
original `scatter` sample reports every candidate on a local one-metre square.
An admitted disk occupies π × `radius_m²` square metres. Burial measures
depth from the bottom to the ground plane and leaves the conservative
footprint intact.

## Granite surface offer

`lithos.granite` revision 1 describes a one-metre tile from a body key,
linear ground reflectance and a stated wear exposure in [0, 1]. Its
roughness and relief come from the wear model for a 100 mm granite clast.
These coefficients are estimates. The source is a reference material
for exposed mineral ground. It does not classify a body's mineralogy.

The `pbr-tile/1` offer is independent of pixel resolution and wetting.
Only `Offer::bake` allocates planes. Four periodic bands share the
same coordinates and seed. Albedo is sRGB. The remaining channels are
linear. Normals use tangent +Y, opposite increasing image rows.
Height is a fraction of the declared relief in metres. The roughness
map carries the effective value plus `0.12 * (0.5 - height)` before
clamping and quantization, so the receiver uses a multiplier of one.
Occlusion modulates ambient light. Each pixel uses nine bytes across
the five planes, at 64, 128 or 256 pixels per side.

See the [worker and sampler check](../patch/README.md#mineral-finish)
for the optional Materia interaction and a headless invocation.

## Sample a mixed river bed

The standalone `lithos.river-bed` provider, revision 1, takes a square,
a mineral area allowance and a recipe for granite with optional basalt.
Use a stable owner key to replay the same trial IDs.

```rust
use lithos::field::{Habitat, RiverBed};
use splat_provider::Provider;

let site = Habitat {
    side_m: 1.0, available_m2: 1.0, wet_share: 0.0,
    source_mm: 200.0, counts: [2, 1, 2],
    sorting: 0.55, form: 0.32, basalt_share: 0.42,
    exposure: 0.93, transport: 0.98,
};
let bed = RiverBed::generate(1729, site).unwrap();
assert_eq!(bed.sediment.len(), 2);
```

Use fractions from 0 to 1 for all proportions. The source diameter ranges
from 0.0625 to 64,000 mm and must fit the square. Large, medium and small
trial limits are 24, 96 and 360. Each band draws separately, so increasing
small debris leaves earlier trials intact. Exposure and transport describe
past wear. Present moisture controls eligibility for the small band.

`available_m2` limits total admitted disk area. Each trial gets one position
in the square and records admission, an earlier blocker ID or insufficient
area. At moisture ≥ 0.95 or when even the smallest fine disk would exceed
the allowance, `skipped_fines` reports the reason and remaining count.
Those trials consume no random draws. The allowance cannot describe the
locations of exclusions or detect every gap too narrow to fit a disk.

`occupied_m2` counts admitted disks only. Each material contributes fines
and gravel in proportion to its occupied area. These four weights sum to
one for a mixed bed. Empty beds return an empty sediment list. The
weights describe the study's sediment recipe at zero extra fill. They
do not add physical area to the admitted disks.

The [river tests](tests/river_bed.rs) use the expanded study's
[`field`](https://github.com/splativerse/studies/blob/aa54ea8/lithos/src/field.js)
with the River boulder bar preset and the size and counts above. Removing
the centre before [`bedSurfaces`](https://github.com/splativerse/studies/blob/aa54ea8/lithos/src/surfaces.js)
gives three granite and two basalt members. The tests compare their
diameter, form, yaw, material and all four sediment weights. Seeds 7 and
42 check the grain floor, the 5.6 m cap on the small band's reference
and wear on a large basalt block. Rust uses disk contacts and illustrative
burial. Mesh silhouettes, placement retries, cross-square contacts and
other environments remain outside this provider.

## Study controls

The [earlier study](https://github.com/splativerse/studies/tree/6e16e25/lithos/src)
and [expanded study](https://github.com/splativerse/studies/tree/aa54ea8/lithos/src)
share identical `model.js` and `fields.js` files. The test `study_controls`
uses JavaScript values captured from these files. Absolute tolerance is
10⁻¹² in the units shown.

| Control | Expected | Coverage |
| --- | --- | --- |
| `derive` at 200 mm, Earth river granite, default settings except exposure 0%, 48%, 100% | Rounding 0.1382, 0.601555…, 1. Relief 0.113547…, 0.058837…, 0.008443… | Both scalars match at all three exposures |
| `field` seed 1729, 200 mm source, sorting 0 | First diameter by band 112.171773…, 67.397194…, 11.010148… mm | Study band seeds, stream and log sampling match these picks |

## Patch rules in 0.1.0

The large, medium and small bands get 4, 8 and 12 slots. Each slot draws
a local seed and diameter. The next three study draws now choose exposure,
burial and mineral supply. The upper 32 seed bits contribute to placement.
Each slot proposes one in-bounds disk. Local IDs depend on seed, band and
slot. Saturation at moisture ≥ 0.95 excludes the small band first. The
mineral fraction gives the probability of available substrate. An earlier
admitted disk wins a conflict. These illustrative rules leave a record of
each refusal and do not simulate settling or transport.

For one admitted fragment, `mesh::wavefront` returns a 440-triangle OBJ
and diffuse MTL. Add the material library reference and translate the
origin to the terrain at the disk centre, with Y up. The mesh clips radial
samples against joint and fracture planes, blends toward a rounded form
and varies surface relief. Axis ratios and granite flecks are illustrative.

The pilot omits the field's centre specimen, clustering, repeated placement
attempts, secondary materials, study form, joint orientations, bedding,
silhouette parity, fine cover and contacts beyond the square. The ice check
uses a separate compact sphere at supplied bulk density. Displacement is
at full immersion. Fluid choice and buoyancy belong to the caller.
