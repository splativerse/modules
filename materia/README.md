# Materia pilot

Run `cargo test --offline --locked -p materia` from the workspace root.
Both queries return their inputs, rule revision and reason. Neither query
loads an asset or needs a renderer.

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
Layer coverage, aligned maps, stochastic detail and rendering remain open.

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
