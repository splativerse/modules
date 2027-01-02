# What reaches the graph and the viewer

The original [f75310d audit](https://github.com/splativerse/studies/tree/f75310d)
was rechecked for catalogue membership, registration and standalone
dispatch at [e282acb](https://github.com/splativerse/studies/tree/e282acb).
There are 14 catalogue entries, 12 direct CLI commands and 11 optional
compute providers in Modules. The providers share 18 compiled stages.
The [SDK](../provider-dev/README.md) separately exercises 17 native
generators. The counts describe different interfaces.

The optional [graph adapter](../bodies/sample/patch.cpp) advertises
`<id>.compute` with the kernel, output and stage hashes. A fresh surface
worker lists those registrations in `detail.registeredCompute`. The
[standalone check](README.md) dispatches the exported programs on a
Vulkan device. **Ray does not dispatch this pack when a surface page
loads.** Its current inputs include scene resources, mesh prototypes,
optical pieces, placements and material maps. Graph decisions remain
with providers. Studies is a reference for testing individual capabilities.

## M7.6 field work

Start with Planet Lab's [Geologist tile data](https://github.com/splativerse/studies/blob/e282acb/planet/TILES.md).
Carry the four material weights, settled height, moisture and occupied
area through Lithos and Botanist to the living plant or deadwood.
Compare the same lineage, development stage and finish at the sampler,
worker and consumer. Keep recipe evaluation, baked PBR maps and hybrids
available for comparison. See the [field acceptance case](https://github.com/splativerse/splativerse/blob/main/docs/reference/module-delivery.md#first-field-case).

If a field discrepancy reproduces with a standalone input, return that
case to Studies and verify its own tools before rebuilding this pack.
Keep graph selectors, installation and consumer tests here.

## Coverage by catalogue entry

The kernel column gives the packaged family. Each named family below
ran with one fixture per owner. The last column describes the separate
production path and the missing connection.

| ID | Reference capability | Kernel | Native provider, worker and viewer |
| --- | --- | --- | --- |
| plantae | Growth, stands, reproductive organs, damage and life stages | plantae | [Plantae](../plantae/README.md) supplies foliage, prototypes, meadow, tallgrass and grass. [Looks](../bodies/looks/stream.cpp) supplies shared meshes and optical groups to Ray. The stand test checks growth and expansion counts. Fallen material and fruit still need their own placement decisions. |
| botanist | Communities, climate gradients, ground competition | claims | [Botanist](../botanist/README.md) provides the lineage pool, cover, community, sward, trials, short understory grass and grass repeats. The [patch](../patch/README.md) resolves competing claims. The sampled detail forms lack a shrub proposal. |
| lithos | Rock and ice formation, fractures, weathering, surface moments | surface | [Lithos](../lithos/README.md) supplies stone trials and a standalone river bed sample. Bodies supplies substrate and fragment surveys. Looks delivers mineral shapes. The river bed recipe and the full material library have no demonstrated live page handoff. |
| atmos | Gas columns, cloud systems, precipitation and extinction | volume | [Weather](../bodies/modules/weather/README.md) provides column and ice observations. M7.5 delivered provider weather to Ray. The parcel test below verifies standalone extinction before lighting. Check consumption of the packaged kernel separately. |
| planet | Coupled weather, currents, ice, jet bands, terrain and cloud parcels | planet | `planet.compute` exposes upper moisture transfer and advected veil only. M7.5 tested coupled native weather through Mixed coast. Trace geology into local material decisions next. |
| geologist | Nested Planet Lab view, geology, strata, fractures, volcanoes and tile refinement | via planet UI | [Bodies](../bodies/modules/README.md) has landform, substrate, regolith, drainage and soil. Compare a common height and material field across a parent and child before using the study's tiles. No separate kernel. |
| hydros | Swell, shelves, freezing and liquid properties | hydros | Bodies supplies liquid and bed observations. Existing water rendering does not establish agreement with the height, foam and ice buffer. Compare one shelf and one frozen boundary. |
| sonus | Propagation, thunder, reflections and headphone cues | acoustics | The Martian wind fixture checks direct stereo at 24 kHz. The optional headphone echo feed, monitoring and live listener connection remain unverified. |
| animalia | Bioacoustics | excluded | A direct Studies command shares the acoustics adapter. No animal provider, selector, generation or execution in this audit. |
| orbis | Planet histories, evolution and classes | field | [System](../bodies/system/README.md) generates physical bodies. A growth path buffer does not supply the live planet's history. |
| small | Small Bodies, rings, gaps, aggregates, comets and distant reservoirs | none | The measurement script and UI have no direct study command. [Debris](../bodies/modules/debris/README.md) samples belts. Ring and visitor exports lack a verified worker and Ray path. |
| astra | Stellar interiors, spectra, winds and stellar evolution | field | System supplies stellar properties and Looks supplies illumination. The O3V field has no measured live mapping from stellar evolution to its emission channels. |
| nebulae | Dust, extinction, nursery curves and embedded stars | field | The stellar nursery fixture exercises field rows. A provider still needs to attach the field to a frame and deliver the distinct extinction and light records. |
| cosmos | Stellar populations, galaxy groups and large structures | field | The [Bodies atlas](../bodies/atlas/README.md) exposes frames and relationships. Its addresses alone do not deliver galaxy group fields to Ray. |

### Shared models and boundaries

- **Life** owns biosphere occurrence. Local populations belong to Botanist and shapes to Plantae. The [native SDK](../life/README.md) exposes the occurrence draw independently.
- **Materials** combines Lithos mineral surfaces with plant litter, ground mixes, tiling, octaves and wavelets. [Materia](../materia/README.md) supplies wetting and tile weights. The existing five-map path can carry surface appearance. A litter texture cannot answer a query for a fallen limb with its own ID.
- **Ventus and Planet Lab** combine atmosphere flow, surface history, Hydros inputs and Atmos parcels. The [tile contract](https://github.com/splativerse/studies/blob/f75310d/planet/TILES.md) and [seeded diffusion runs](https://github.com/splativerse/studies/blob/f75310d/planet/scripts/diffusion/README.md) are separate from the upper weather kernel. No GGUF inference or live runoff is required by the shader build.
- **Atlas** supplies common curves, splats, spectra and field packing for the four space studies. They share one binary. Each needs its own units, frame, identity and material or light binding. The comparison checks the last 12 channels of every 22-float row exactly and tolerates small numeric differences in the first ten.
- **Acoustics** shares recipes, propagation, head cues and a monitor. The direct stereo comparison covers a single Sonus case. It says nothing about spatial audio in the viewer.

## Reproduce the measurements

Use a clean, trusted reference checkout. Follow [Studies engine setup](https://github.com/splativerse/studies/blob/f75310d/vulkan/ENGINE.md)
and its [CLI dependencies](https://github.com/splativerse/studies/blob/f75310d/cli/README.md).
Build the [optional pack](README.md) and [standalone plant tools](../README.md#exercise-partial-configurations)
first. From Modules run the following.

```sh
ref=../studies
bin=build/live-patch-shaders/bodies/bin
cargo build --locked --workspace --examples
python3 provider-dev/check.py
python3 plantae/native/tests/current_studies.py "$ref" build/plant-providers --sdk target/debug/examples/plantae
python3 plantae/native/tests/foliage_reference.py "$ref" target/debug/examples/plantae
(
  cd "$ref" || exit 1
  make -C vulkan engine && node vulkan/engine.mjs
  ./study planet --preset "Mixed coast" --set site=152 --export splats=out/parcel.zip
)
python3 shaders/check.py "$bin/sample" "$bin/splat-shaders" --studies "$ref"
python3 shaders/check.py "$bin/sample" "$bin/splat-shaders" --dispatch "$ref" --parcel "$ref/out/parcel.zip"
```

The first shader check reads the public IDs, direct commands, Vulkan
adapters, default fixture index and compiled stages. Revisit the table and
the explicit policy in `check.py` when those change. Changes inside a
preset or an unlisted shared library require further comparison. A pack
built without Studies stays empty. A pre-rename checkout can still run
the registration check without a reference.

At seed 42, structural reach agreed to nine decimal places for Prairie
grass (0.797187856 m), Open pine (30.592760882 m) and Rainforest canopy
(32.901531273 m). The three foliage samples and 26 descriptor controls
matched. Full mesh and
image comparisons remain separate.

The shared grass stand had 1,856 blade records, 53 heads and 107 poses.
Ground claims matched exactly. The largest absolute difference across the
numeric samples came from Mixed coast, 0.0000325 over 16,640 floats.
The 128 × 65 Planet Lab input contains five header floats and nine per
direction. Each output pair contains transfer and veil. Use the current
`planet` ID and regenerate fixtures after a rename.

A separate CLI export used the preset's weather seed 1729 at site 152.
The unlit parcel contained 3,470 Gaussians. Atmos accumulated them on a
96³ grid. Summing extinction per metre times voxel volume recovered the
input integrated extinction in square metres within 3 × 10⁻⁸ relative
error. This measures conservation after the Gaussian fit. The manifest
reported 0.00598 mean absolute transmission error for the fit itself.

## Live controls and next work

Start a fresh session with the shader build, the [selection diagnostics](README.md#inspect-a-running-worker)
and `SPLATIVERSE_SURFACE_PROFILE=sward-brush`. Wait for each landing to
settle before reading `graph walk here`. This replay explicitly disables
clouds for the two ground comparisons.

```text
at p3
graph walk p3 cloud
state p3.cloud 0
go p3 22.753 -151.474
graph walk here
graph walk here flower
graph walk here shrub
ray goto 1-plates-sea0.5@-1.7747275,-169.9358368,0,85,-6 surface
graph walk here
```

On system 5158 the generated cloud fraction was 0.430011. Both workers
reported 11 registrations and five detail generators. The wooded window
admitted 506 of 1,263 flower proposals. All 506 shared stands. There was
no shrub proposal in that window. One nearby group was omitted from the
bounded report. The prairie admitted 872 of 1,215 flowers, grouped 181,
tapered 426 and supplied 265 individually. Neither window cut flowers for
budget. These are local decisions. Page acceptance and visible pixels
are separate measurements.

1. Add a shrub trial under partial canopy and explicit litter and windfall decisions. Carry parent lineage, shade, substrate, footprint and clearing reasons through the graph. Verify the woodland, prairie and an authored clearing before tuning budgets.
2. Retain the M7.5 Mixed coast weather checks. Compare the same parcel over dry land and mixed coast under changing light when evaluating a replacement kernel.
3. Compare seeded geology, tile boundaries, mineral cover and wetness across levels. Preserve regional placement and separate material coverage from selectable objects.
4. Test direct field and audio consumers independently. Require a named frame, units, a bounded cost and an observable result before promoting any capability to the default profile.
