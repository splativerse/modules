# Inspect one square metre

This headless comparison uses system 5158, four metres east of the
[Structures survey marker](../structures/examples/marker/attachment.json)
on p3. The site is a repeatable fixture. The sampler has no special case
for its seed, coordinates or asset.

## Mineral finish

For a build with `BODIES_NATIVE_PATCH=ON`, point `bin` at the Bodies
binary directory. This example uses the kept catalogue from the modules
checkout and requires neither Life nor a graphics device.

```sh
bin=build/bare-patch/bodies/bin
"$bin/sample" --with=mineral-finish --schema
"$bin/system" - --with climate < bodies/system/kept-190.jsonl |
  SPLATIVERSE_MINERAL_FINISH='{"wetting":true,"moisture":0.6}' \
  "$bin/sample" --with=mineral-finish p5 0 0 0 0 0 p5 |
  jq '.targets[0]["lithos.granite"]'
```

Read `value` for effective roughness, `patch.offer` for the
[dry source](../lithos/README.md#granite-surface-offer) and `patch.finish`
for Materia's decision. No images are generated here. An empty JSON
object selects dry granite. Exposure defaults to 0.3. Moisture is a
stated input. With wetting selected, an omitted measurement skips the
rule, zero applies it without change and `"locked":true` preserves the
authored finish.

For a live view, export the same JSON in `SPLATIVERSE_MINERAL_FINISH`
before starting the streaming worker. Use `SPLATIVERSE_MINERAL_SIDE`
to choose 64, 128 (default) or 256. Looks requests the tile once at
scene publication on an eligible mineral stream when Ray advertises
`ground-finish-v1`. The material and five text image files travel
separately from the placement manifest. No texture cache persists
between publications. The Looks response records `groundFinish` with
the observation, size, digest and production time or a fallback reason.
Set `RAY_LOG_FINISH=1` to check the consumer's bindings.

Leave the profile unset for the unchanged default. The explicit
`off` setting requests a fallback receipt in Looks. Run the
`sampled-mineral-finish` and `looks-mineral-finish` tests in the
Bodies build for the graph and delivery checks.

## Run the comparison

From the modules checkout, use the [build prerequisites](../README.md).
The integrated example also needs [the application](https://github.com/splativerse/splativerse)
on `main` and the Ray CPU terrain probe. The subshell keeps installation changes local.

```sh
python3 build.py --latentverse ../latentverse --with-life --with-patch
cargo build --release --locked -p scene-attach --target-dir target
cargo test --locked --workspace
ctest --test-dir build/live-patch/bodies -R '^sampled-patch$' --output-on-failure
python3 patch/review.py --splat ../splativerse/splat --terrain ../ray/build/wind_fetch
(
  export SPLATIVERSE_INSTALLATIONS="$PWD/build/live-patch/graphs.json"
  export SPLATIVERSE_TERRAIN_PROBE="$PWD/../ray/build/wind_fetch"
  ../splativerse/splat module verify --all --profile patch/profile.json
)
```

Use `--json` on the review script for every decision. It attaches the
marker through the Rust adapter, pins a temporary profile and world, samples
the site, disables Materia, rolls back and checks the complete replay.
Other observations must survive the change exactly. To inspect another
site use the same environment, [profile](profile.json) and an anchored world
with `splat graph --profile patch/profile.json --world FILE --sample FRAME X Y Z SECONDS 0.5 PLANET`.

## Read a result

Selectors retain the Bodies sampler prefix. The graph identifies each
provider independently. Omitting every new selector keeps the existing
schema. The Rust libraries have no dependencies on each other. The patch
adapter links them into the sampler through a private C interface. Rebuild
with `build.py` after Rust changes to refresh the static library and sampler.

| Selector | Graph observation | Input and result |
| --- | --- | --- |
| `bodies.lithos` | `lithos.fragments` | [Lithos](../lithos/README.md) uses the potential mineral area divided by the survey disk area to gate 24 candidates. Admitted disks reserve ground. Requires a terrain probe. |
| `bodies.plantae` | `plantae.flower-height` | [Plantae](../plantae/README.md) estimates two growth envelopes where regional cover and viability allow them. Requires the biosphere profile. |
| `bodies.botanist` | `botanist.established` | [Botanist](../botanist/README.md) uses the Plantae radii, ground cover and soil moisture. Lithos adds obstacles when selected. Check the probability, draw, blocker and reason. |
| `bodies.materia` | `materia.ground-roughness` | [Materia](../materia/README.md) estimates wet ground roughness using the biosphere profile's seasonal soil moisture. The separate contact tests cover locked finishes and buoyancy. |

### Trace substrate into the ground window

Select `bodies.planet` alongside `bodies.lithos` for a plate survey.
The sampler declares `planet.surface` form `dry-materials`. Compare
`planet.surface.patch.dryMaterials` with `lithos.fragments.patch.inputs.materials`
at the same point. The four linear byte weights describe volcanic rock,
basement, sediment and ice and sum to 255. This dry observation leaves
ice at zero. Dated snow, lakes and additional volcanic processes remain
separate work. The weights cannot identify a particular mineral species.

Lithos multiplies the surveyed mineral share by the exposed fraction
`(volcanic + basement) / 255`. This is a placement estimate. The
`rockShare` result gates the same trial IDs and draws. Botanist receives
only admitted obstacles. Without Planet the surveyed share stands alone.
A selected but unavailable surface propagates its status.

On a streamed Planet surface the worker pins the height recipe and checks
its digest before sampling. Inspect `ground.layers.patch.surveys[].inputs`
for each cell's `materials` and original `stone` inputs. Cells share their
observations across proposal plots. The window resolves stone contacts
before plant claims and clips by centre last. Regional rock meshes and
the ground finish have separate material paths.

The sample radius selects a 0.5 m disk centred in the square. Positions
are metres east and north from its southwest corner. The seed combines
the host key, latitude and longitude rounded to 10⁻⁸ degrees and the
provider ID. In the JSON, IDs and seeds are decimal strings. The input
list names the graph observations to inspect for provenance. Regional
filters can be much broader than the generated detail.

In the first live sample one 17.4 mm stone, a 0.325 m tuft and a 0.449 m
flower passed. The flower drew 0.098 against probability 0.116. The ground
roughness changed from 0.94 to 0.9134. In a separate build without Life,
the same stone and rejected candidates were recovered with only Lithos
selected. A frozen sea falls outside this dry shore model. The sterile
control has measured zero living cover, so the meadow recipe is inapplicable.

## Limits

The granite and meadow recipes are controlled examples. The supported
shore input is dry, so the saturation rejection is checked in isolation.
Soil storage is a proxy for surface moisture. The locked finishes come
from [an authored sidecar](../structures/examples/marker/finishes.json)
for the existing ochre and chalk materials. The contact test checks the
names against the MTL file. Renderer consumption, glass and metal, layered
materials and live liquid state remain open. The square has edge clearance
but no neighbour halo. Moving the centre requests a new square. Persistent
page ownership, shade, full geometry and a viewer comparison are still needed.

## Inspect the admitted objects in Ray

The [scene exporter](examples/scene.rs) takes the verified JSON on stdin
and writes a new directory of local scenes, meshes and a decision trace.
Run from the modules checkout. Use a display for the final command.

```sh
review=$(mktemp -d)
python3 patch/review.py --splat ../splativerse/splat --terrain ../ray/build/wind_fetch --json > "$review/sample.json"
cargo run --locked -p patch --example scene -- "$review/scenes" < "$review/sample.json"
../ray/build/scenecheck "$review/scenes/patch.scene" --dump
../ray/build/ray --view --scene "$review/scenes/patch.scene"
```

For a recorded comparison use the following command in place of the
interactive viewer. The close views exist when the corresponding form
was admitted.

```sh
for name in patch source ground grazing repeat flower stone
do
  ../ray/build/ray --scene "$review/scenes/$name.scene" --frames 12 --screenshot "$review/$name.png"
done
```

The exporter checks the growth and stone parameters and uses the admitted
IDs to name the instances. The scene projects onto a flat tangent plane.
The marker identifies the frame and stays outside this local export.
Flower and grass geometry illustrate the envelopes. The stone uses Ray's
granite pattern so grain size stays independent of triangle size. Wind,
page streaming and camera-dependent decomposition remain outside this check.

Compare `patch` with `ground` to isolate the meshes. Compare `source`
with `patch` to change only the requested ground roughness, and `repeat`
to measure run-to-run variation. Ray's noise finish is diffuse. The first
captures showed no distinguishable wetting response. Keep this as an
unsupported channel until a material consumer demonstrates that response.

## Query a ground window

The optional [window profile](window.json) adds `ground.occupied`.
Use the same Life-enabled patch build and terrain probe as above.
Run from the modules repository. Supply a generated world with a planet
and an attached scene as in the comparison, or generate a temporary one.

```sh
(
  export SPLATIVERSE_INSTALLATIONS="$PWD/build/live-patch/graphs.json"
  export SPLATIVERSE_TERRAIN_PROBE="$PWD/../ray/build/wind_fetch"
  world=$(mktemp)
  build/live-patch/bodies/bin/system 5158 --with climate --with biosphere > "$world"
  printf '\n%s\n' '{"id":"site","kind":"scene","parent":"p3","asset":"survey/reference","latitude":-1.7747275,"longitude":-169.9358368,"height":0}' >> "$world"
  ../splativerse/splat graph --profile patch/window.json --world "$world" --sample site 0 0 0 0 1 p3
)
```

Use a disk of radius greater than zero and at most two metres. Read
`targets[0]["ground.occupied"].patch`. The scalar counts admitted centres.
Each decision includes its owner, ID, footprint radius, rule, draw,
admission and any blocking ID. The position in `body_m` is on the plates
reference sphere before terrain displacement. The survey reports which
native generator revisions ran. A mineral-only window needs just the
Lithos and ground-window selectors and works with Life omitted.

The query divides each Bodies cell into 16 × 16 tangent-cube plots.
Owner coordinates are face, column and row. The local UV axes run east
and south within that face. Habitat inputs use a fixed 0.5 metre survey
at the parent cell centre. This is a coarse approximation near changes
in terrain. An unavailable required survey propagates its status.
The original centre-seeded square remains unchanged.

Candidates may cross plot edges. A larger eligible disk wins priority
within its layer, with ID breaking ties. A losing proposal can still
reserve priority over a smaller neighbour in that layer. Only accepted
stones exclude roots. Three contact steps of at most 20 cm cover all
dependencies. The resolver compares distances in the common Cartesian
frame, then clips centres to the query. This rule trades some packing
density for a fixed bound on neighbour work.

Run `ctest --test-dir build/live-patch/bodies -R 'ground-window|sampled-patch' --output-on-failure`
to compare overlapping requests, rotated faces, a three-face vertex,
restarted samplers, a sterile site and the original pilot. These are
headless provider checks. The live worker still uses its original population.

## Inspect shared ground

In the command above, use [layers.json](layers.json) for all three layers
or [founders.json](founders.json) to omit short grass. Read
`targets[0]["ground.layers"].patch`. Select one of the two profiles.
Both use the same owner IDs as the window. The scalar still counts
admitted centres. The stone-only variant selects `bodies.lithos` and
`bodies.ground-layers` and runs without Life.

- [Structures](../structures/README.md) can reserve a ground disk around a
  geographic scene. A fully covered plot skips its trials. Partial contact
  sets `excluded_by` to the scene ID. Overlapping reservations use the first
  matching ID in lexical order.
- Lithos supplies fragment radius and burial depth. Accepted stones
  protect their footprint. Tall tufts and flowers compete for the rest.
  Botanist reduces establishment from `open_probability` using the
  background canopy fraction. Frozen ground with zero liquid retains
  mineral trials and skips plants.
- Short grass uses an independent trial sequence. It respects stones
  and established roots. The strongest taller tuft within its crown
  (up to 45 cm) can further reduce establishment. Compare `draw` with
  `probability`, then inspect `reason`, `blocked_by` and `shaded_by`.
  A neighbour ID can lie outside the returned window.

The extra 45 cm for local shade and 20 cm for short-root competition
bring the maximum dependency distance to 1.25 m. The counters
`examined`, `skipped`, `neighbour_visits` and `cleared` include the
surrounding plots used for resolution. Visits count candidate comparisons,
including pairs rejected by layer or eligibility. The sum `occupied_m2`
uses whole contact disks of admitted centres in the requested window.
It measures ground contact, so a broad crown with a small root may add
very little. This query reports local decisions before rendering budgets.

## Inspect a ground disk through the surface worker

Build with Life and the native patch providers. Run the [worker comparison](../bodies/looks/ground_window_test.py) with `ctest --test-dir build/live-patch/bodies -R '^looks-ground-window$' --output-on-failure`. It checks a shared page edge, reverse requests, worker restart, matching graph measurements, a missing halo, a shifted observation, a scene exclusion and the founders profile.

For a diagnostic copy of a living surface resource, set `groundProfile` to the JSON object from [layers.json](layers.json) or [founders.json](founders.json). Send an ordinary level-zero page with `facts` enabled, 64 cells and 36 halo samples to `looks --surface-worker`. Include this additional field in the request.

```json
{"groundWindow":{"x":64,"z":64,"radius":2}}
```

The two offsets lie in the half-open interval [0,128) in the nominal page chart. Radius is in physical metres up to 2. The worker uses the radius bound to the signed height source. Original plates use 6,371,000 m. The reply contains `home` and `groundWindow`. Check status before reading the patch. The worker resolves the same graph observations and Rust decisions as the sampler, using the supplied terrain. It rejects mismatched owner centres and does not launch a terrain probe. The 16-unit spacing between survey centres differs from the 2-unit terrain grid that supplies centre height and normal. The five wet taps span a survey cell. A point probe can give a different slope or wet fraction and consequently different decisions. Compare the inputs in `surveys` first.

On a signed survey the count of proposal plots per habitat cell axis
scales with the reference radius, rounded from 16 at Earth radius and
bounded to 1–32. The inspection reports the proposal grid width in
`patch.sides`. Use the proposal owner and UV with that width for position.
A draw converts those coordinates back to Ray's fixed chart after contact
resolution. Root radii, exclusions and the inspection disk stay in metres.
Even for identical occupancy, integer plot counts, cube distortion and
the draw budget can change visible density.

The worker requires the one-cell halo to cover the disk plus competition
support. A larger disk reports unsupported. If even the 1.25 m support
for a draw exceeds the halo, Looks reports `standFallback` and retains
regional placement. Cells with positive wet share receive no extra dry
detail in a draw. Inspection retains the reason dry exposure is unresolved.

This inspection returns the full disk including overlapping owner plots. Ordinary page replies keep their existing draw records and budgets. The optional draw path below clips ownership after contact resolution.

## Draw a bounded part of a page

A native build with Life, a registered region worker and Ray's
`scatter-detail-v1` form can add the [sward profile](sward.json) to
a living plates stream. The scene carries eight additional shared
prototypes, two each for short grass, taller grass with seed heads,
flowers and fragments. These are reusable samples of the Rust
generators. The existing scene mesh loader and Ray's splat builder
handle the geometry. Studies Vulkan kernels are independent references.

The sward profile adds [Botanist’s mature grass response](../botanist/README.md#mature-grass-cover)
to the original layers. Use the same profile with the sampler to see
`ground.layers.patch.surveys[].inputs.sward` for viable cells. The
observation preserves the original cover and moisture inputs, the
response revision and the vigour used for growth. Existing resources
with `layers.json` or `founders.json` retain the earlier response.

Request a full page with facts, halo and an additional field like this.

```json
{"detail":[56,56,72,72]}
```

The four integer bounds are left, top, right and bottom in nominal
page units. East and south ends are exclusive. Each extent must be
positive and at most 16. Each graph decision uses the same canonical
survey and neighbourhood as `groundWindow`. The worker clips by centre
in the page chart and ranks admitted IDs before emitting at most 4,096 additional
secondary records. Yaw and model variant derive from the ID. Inspect
`detail.admitted` and `detail.supplied` separately from the accepted
groups in Ray's `surfaceStream`. Only frame-matched selection data
shows which instances were submitted as meshes and splats.

The original regional census and wider cover remain active. These layers
still compete for page capacity, and the original population does not
yet participate in the new graph's per-root occupancy. This is an
intermediate comparison for near detail. Continuous cover through
the horizon and visual parity with the dense stand are still open.

## Try Botanist as the population provider

The [community profile](community.json) is optional. From the Modules
checkout with adjacent application, Latentverse and Ray checkouts, build
the native patch installation as above. Check the registration, then
visit the installed prairie route.

```sh
export SPLATIVERSE_INSTALLATIONS="$PWD/build/live-patch/graphs.json"
export SPLATIVERSE_TERRAIN_PROBE="$PWD/../ray/build/wind_fetch"
../splativerse/splat module verify --all --profile patch/community.json
SPLATIVERSE_SURFACE_PROFILE=community-v1 ../splativerse/splat 5158 --with biosphere --run prairie
```

For the [compute build](../shaders/README.md), select
`build/live-patch-shaders/graphs.json` and add
`SPLATIVERSE_SURFACE_SHADERS=1`. Shader registration is independent of
the placement choice. Check `terrain.surfaceStream.detail.populationProvider`
for `botanist.population` on a settled detail page. New living plates
resources with detail support use this selection. Other resources keep
their existing paths. Drop the profile variable and start a new visit
to return to the previous selection.

[Botanist](../botanist/README.md#regional-competition) owns regional
placement. Read `ground.layers.patch.surveys[].inputs.community` to see
local inputs and cover. The physical survey skips the historical pool, cover
and growth queries. Plantae supplies the grass and flower meshes. The
adapter binds the Plantae canopy palette by lineage and
uses the existing population container for indexing. It omits the old
tuft prototypes. Authored geographic exclusions run before delivery.
[Replay](../shaders/README.md#distinguish-a-changed-answer-from-an-intentional-clearing)
can also identify scene-local clear boxes applied by Ray.

### Group regional grass for drawing

For the default sward census, set `SPLATIVERSE_SURFACE_PROFILE=sward-stands`.
Switch back to `sward` to compare the same trees, roots and ground survey.
The grouped version keeps primary tufts in place and batches only secondary
tuft shoots after contact checks. It uses the same bins, exclusions and
near taper described below. Two additional shared prototypes must fit the
72-model budget. Otherwise the worker reports `standFallback=sward`.

For these shoots the worker estimates combined area by summing squared
heights. The square root gives a draw height, capped at the survey grass
height and floored at the tallest member. This is an approximation.
Inspect `standGroups` in a placement audit for individual shoot IDs.
A stand may have several parents. With `scatter-pieces-v1`, Plantae also
identifies blade bundles and seed heads so Ray can fit splats to each
piece while keeping the close mesh intact.

The opt-in `SPLATIVERSE_SURFACE_PROFILE=sward-brush` uses stand revision 3.
Two shared Plantae prototypes carry taller grass, seed heads and a small
Botanist sample of blooms. Where a stand exists, the worker suppresses
separate close tuft and flower draws in its bin. The blooms approximate
cover and have no individual placement IDs. Uncovered bins still use the
moving window, as do short grass and stone. Return to `sward-stands` for
the original grouped shoots or `sward` for the default.

Inspect `detail.forms` on a streamed page to reconcile the counts. Each
form has a `decisions` histogram over the clipped owner window. Its admitted
count equals `representedByStand + tapered + budgetOmitted + supplied`.
The older top-level `detail.tapered` includes roots represented by a stand.
`clearedPlots` counts whole plots skipped before trials. The wider
`examined` and `generators` include neighbours needed for collision tests.
Ray applies its own terrain and budget tests after the worker sends draws.

Set `SPLATIVERSE_SURFACE_PROFILE=community-v2` in the same launch command
to keep the community census and change the presentation. The worker
serializes `standRevision=1` and adds two shared Plantae models. Set
`community-v1` for individual regional tufts again. No change to the
renderer or to the default profile is required.

After occupancy and mineral contact checks, the community adapter bins admitted
regional tufts in 4 by 4 nominal chart units. Each group uses the mean
root position and the tallest member's height. Groups of two or three
share the lighter stand, four or more the fuller stand. Each prototype
samples a founder's blade endpoints and seed heads. Its silhouette
approximates the local population. Individual blade positions inside the
prototype do not identify graph entities. Singletons, steep cells, cells
with water, low shoreline cells and groups close to declared ground disks
keep individual contacts. Scene-local clear boxes still test draw origins
in Ray. Use geographic reservations to protect a footprint before grouping.

The 16-unit fine window retains individual close models. The worker
ranks eligible records after a deterministic radial taper from radius
4 to 8. In dense windows, the share of fine grass scales with the ratio
of 16 placements per nominal square unit to the admitted density.
Flowers use the square root of that share and stones use the full radial
weight. The existing 4,096 secondary limit still applies. These decisions
affect delivery only. The focus moves in steps and the outermost terrain
survey still requests only canopy.

For an inspected page, `placementAudit` adds `standGroups` keyed by
draw ID, with original root IDs as members. The placement log resolves
`--id` on either a member or its group. Group status describes the shared
submission. Count each draw once. Fine rows omitted by the taper appear
as `worker-taper`. Budget omissions appear as `worker-budget`. Normal
requests omit the member and omission lists.

### Tall prairie

Select `SPLATIVERSE_SURFACE_PROFILE=community-v3` on a worker with
ground detail, or use `tallgrass.json` for the corresponding graph query.
This keeps the v2 regional grouping and replaces the tall founder with
Plantae's big bluestem. Vigour controls stalk height. Regional stalks
stop at 2 m and flowers grow longer stems without enlarging their blooms.
Grama remains the short layer. Site conditions and exclusions still
decide whether anything grows.

When the renderer offers `scatter-pieces-v1`, the adapter supplies
contiguous triangle ranges for organs and regional bundles. This gives
the renderer the original botanical boundaries for its finest Gaussian
level. The placement records, triangles and materials are identical with
or without the capability. Test with `looks-ground-window`.
