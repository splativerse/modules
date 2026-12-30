# Lithos

Run `cargo test --offline --locked -p lithos` from the workspace. The
headless sample reports every candidate on a local one-metre square.
An admitted disk occupies π × `radius_m²` square metres. Burial measures
depth from the bottom to the ground plane and leaves the conservative
footprint intact.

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

The field's centre specimen, clustering, repeated placement attempts,
secondary materials, study form, joint orientations, bedding, silhouette parity,
fine cover and contacts beyond this square remain open. The ice check
uses a separate compact sphere at supplied bulk density. Displacement is
at full immersion. Fluid choice and buoyancy belong to the caller.
