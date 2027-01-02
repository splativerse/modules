# Planet terrain

The Rust `planet` provider resolves a per-body plate survey, erosion and
gorge cuts. It samples the resulting field twice. The weather boundary
uses the broad surface. Terrain pages add local relief.
Elevations are signed metres above the liquid datum.
Coordinates use +Y north, +Z at longitude zero and +X east.

This version supports mixed land and water on solid plate worlds. It
implements the controls in [Recipe](src/lib.rs). Other geology is separate work.

## Generated relief

Body-derived recipes select `reliefModel: "geologic-v1"` and `detailPct: 0`.
Inspect `observation.landforms` for the continuous Geologist layers
(`upliftM`, `orogenM`, `subsidenceM`, `fillM`, `marginM`, `looseM`), depth
below the drainage spill, and three dimensionless weights. The [weights](src/landforms.rs)
are procedural estimates. The sediment weight reduces the amplitude,
the ridge weight folds the noise toward sharp crests and the smooth floor
weight suppresses displacement entirely at one. Filled floors can stay
level at high elevation. These quantities describe landforms and cannot
identify evaporites or prove that a surface is salt.

Eight rotated, warped bands in body coordinates span pitches of 480 m
down to about 1.9 m. A footprint filters the observation. Shared mesh
vertices always use the same full field. The new model preserves the
surveyed land/water sign at each sample and leaves submerged ground alone.
Its suffix in the terrain ID separates cached heights from older offers.

Recipes without `reliefModel` retain the earlier elevation-scaled detail
at low `detailPct`. Positive `detailPct` selects the optional sampled
relief, which can shift the shore. Combining it with `geologic-v1` is invalid.

## Inspect potential drainage

### Screen a generated world for a wet catchment

From Modules, use a Bodies build with the native patch providers. Supply
one generated target at an explicit epoch in seconds.

```sh
bin=build/live-patch/bodies/bin
"$bin/system" 9354 --with climate |
  "$bin/sample" --with=planet p6 0 0 1 43200 0 p6 |
  python3 -c 'import json,sys; json.dump(json.load(sys.stdin)["targets"][0],sys.stdout)' |
  cargo run --release --locked -p planet --example catchment
```

The diagnostic checks the graph terrain and weather revisions. It walks
`Terrain::watersheds()` in stable cell order and tests positive rain,
flow through two to six strictly descending links to sea, upwind open
water, cloud and a drier site beyond a crest. It keeps up to twelve
different outlets ranked by rainfall contrast times the square root of
crest-to-lee relief. The heading uses one local wind sample along a great
circle. Test the actual atmospheric history before inferring a rain shadow.
Inspect the finer bed and bank profiles before interpreting a regional
discharge as a locally contained stream. The selection is diagnostic and
does not change terrain or weather.

### Inspect a generated main stem

On a body-driven geological survey use the same sample query with
`"course":true` in the diagnostic profile. This enables regional drainage
and selects the main stem draining to the point’s outlet. An ordinary
targeted Looks visit can select it directly with the height source,
surface stream and weather currents installed. Selection is local to that
scene. Untargeted observations, explicit channel studies, prepared surveys
and known inhabited hosts retain their own selection.

The [course solver](src/drainage/course.rs) follows the largest open donor
at each junction for up to six links. Equal areas use cell order. Incoming
water includes contributors outside this corridor. Secondary channels
remain regional. Crossings that cannot be resolved report unavailable
rather than joining a later stretch of sea. The search uses a bounded
960-interval budget plus shoreline samples. Nominal width in metres is
0.22 times the square root of contributing area in km², bounded to 3–60 m.
A nominal cut of 2 m plus 14% of width leaves room for water. These are
model assumptions. A descending envelope lowers the bed where the actual
axis or banks dip. Dry ground stays above datum, submerged heights stay
unchanged. The event recomputes impoundment on the fitted bed before
testing stage, bank clearance and the final opening to the sea.
`bank.coverage` reports maximum probe spacing and unsupported intervals.
A failed bank withholds the detailed current along the stem. The signed
cut persists during dry weather. Check both the unresolved list and the
number of delivered wet links. Only flowing intervals contribute to
overlapping bank support. The final low shelf (bed ≤ 10 cm, up to 1 km
from the sea) tapers toward the receiving water at an estimated 0.5 m/km
with 2 cm allowance at the shoreline and a final knot at zero. The last
two intervals can open laterally onto the sea with a maximum stage of
15 cm. `openingStageM` reports that level separately. The mixing zone
retains the bulk transport velocity. Its thin visible film does not
resolve the cross-section of an estuary or simulate tides.

### Trace inherited material

A generated bank also carries [mobile material](src/drainage/strip/sediment.rs).
Each segment estimates one 8 mm spall episode at 2,650 kg/m³ over its
two exposed walls. Breakage, apron retention and grade-dependent settling
transfer stock downstream. The tracked mass is mobile supply only.
`bank.sediment` gives released, apron, bed and exported stocks in kg,
estimated basalt kg, summed mass times travel in kg m and a residual.
The limited surface dressing approximates the local shape of the stock.
Weather changes wetness independently of this inherited history.

The `deposits` example reads the same graph target. It samples nine points
on a one-metre square at each of four independently ranked locations.
Read the contributing cell, interval, source and incoming material at
`contact.deposit`. The abrasion estimate increases with mean travel.
The two rock end members are estimates inferred from geological fields.
`bank.grains` describes the query point. The signed native interface
offers height, linear RGB and roughness together with `regolith-v1`.
Workers sample the same dry mixture for clast properties and check
contact with current water separately. The `outlets` example reports
regional distances to the sea over all draining cells and donor-free
head cells before the local detail pass.

Pass a single graph target to the `river` example to see the water budget
and the `transect` example to sample along the lower wind direction.
The latter follows a snapshot with half-degree steps. It does not track
air parcels across epochs. The `sea` example compares unfrozen stations
within 5,000 km by fetch and surface wind speed. The sheltered station
must be fetch-limited over one weather interval. Wave height is measured
after site selection.

At a weather site `parcel.upperWindMs` and `windMs` are vectors in body
axes. `orographicRiseKm` and the dimensionless `humidFetch` enter the
local air calculation. `rainKgM2Day` and `snowKgM2Day` interpolate the
same delivery grid used by runoff. At wet sites `water.fetchM` is
directional ocean fetch, separate from moisture supply, and
`evaporationKgM2` is the reservoir transfer estimate.

### Inspect a cell

The Rust Patch `planet` request accepts an optional `"watershed": true`.
The first request on a terrain revision builds a whole-body receiver
network. Other samples, including Navigator portraits, skip that work.
`Terrain::watershed(up)` returns the same record in Rust.

The mesh has 192 cells along each cube edge. Cell IDs run by face,
row and column within a body. The record gives the cell centre, the
next receiver (null at a sink), the terminal outlet cell, signed bed
and spill heights in metres, and upstream land area in square metres.
Use the enclosing terrain ID to distinguish revisions of the same cell.
The sample is at the **cell centre** at a fixed 90 m filter footprint.
The cell itself can span kilometres. Use `observation` for point height.

Erosion still routes the original plate bed. This second D8 flood reads
the signed surface after regional relief and shelf protection. Equal
spill levels favour the lower bed, then the lower ID. Like Planet Lab
basins, it treats every nonpositive cell as a potential outlet. On a
wholly positive mesh the lowest cell holds water without a sea exit.
The plate recipe still requires a mixed world. A path describes potential overflow.
It does not establish which channels carry water or resolve local lakes.

From the Modules root, compare the full mesh against Planet Lab by
setting `PLANET_STUDIES` to the Studies checkout and running
`cargo test --release -p planet compare_final_surface -- --ignored --nocapture`.
The check supplies only the sampled bed to the reference solver, then
compares every receiver, outlet, spill height and contributing area.

### Keep a catchment fixed during travel

To register `planet.watershed` in Bodies, add `"watershed": true` to
`SPLATIVERSE_PLANET_PROFILE` for an explicit body. Query a point through
`splat graph` with a `bodies.sample` profile containing `bodies.planet`.
The value is upstream land area in m². The patch reports the terrain
and drainage revisions separately. With the switch alone, the map
covers exactly the selected revision. Changing the selection can then
move a divide outside the view and change a tributary inside it.

For a crossing, set `watershed` to the union of the non-null
`{index, digest}` records in the participating `mosaic-v1` recipes.
Deduplicate by index and verify equal digests before submitting.
Patch sorts that list and keeps one map. Each active survey must
belong to the list. Planet checks the owner, recipe, model, common
cube, shelf setting and chart location. Extra charts load one at a
time. Only their contributions to the mesh survive. Outside the
declared area the shared six-face guide supplies the ground.
The current diagnostic accepts up to 64 charts. It never discovers
membership by scanning a mutable cache. A missing chart prevents a
fresh build. Save the list and protect all its digests separately
if you need to replay it after the live lease ends. Ordinary camera
checkpoints pin the view and do not yet store the catchment list.

For a land crossing on 704/p2, warm the five chart centres below.
Use `PLANET_STUDIES` as above and `SPLATIVERSE_TERRAIN_CACHE` set
to the populated generation directory for the Rust test.

| Latitude | Longitude |
| ---: | ---: |
| 35.0978128492 | −134.6484375 |
| 35.5965257625 | −135 |
| 35.0978128492 | −135.3515625 |
| 35.4212185330 | −133.9453125 |
| 35.9259770304 | −134.2967161 |

With the Splat installation pointing at the same Bodies build,
run from Modules with the launcher and Bodies bin directory supplied.

```sh
cargo test --release -p planet cached_land_outlets -- --ignored --nocapture
python3 planet/tests/watershed.py --splat "$SPLAT" --bin "$BIN" --cache "$SPLATIVERSE_TERRAIN_CACHE"
```

Looks selects three camera footprints. The check uses fresh graph
processes on a temporary copy, protects the five surveys under
pressure, releases them, evicts and restores in reverse order, and
checks a damaged offscreen input followed by repair. It runs no model.

### Inspect a potential channel

Add `"channel":true` beside `watershed` to sample the next potential
link. The `planet.watershed` patch includes `channel` with ordered unit
directions, bed heights in metres and link endpoints. A sink has no
outgoing link. The route is independent of weather and may be dry.

Planet samples the fixed catchment in a strip one half of the direct
link length wide, targeting 90 m spacing with at most 384 intervals
along the link. It minimizes cumulative uphill travel with distance
as the tie breaker. `riseM` is the largest rise from a preceding low
point. Compare it with `directRiseM` along the straight path. Positive
rise flags a local barrier that the regional budget cannot resolve.
The profile is a diagnostic. It neither cuts terrain nor promises
that an event will fill all intervening depressions.

### Inspect runoff

With the same watershed profile, add `"forcing": "body"` on a planet
that supports water weather. An explicit [climate](#explicit-control)
also works. The graph registers `planet.runoff` when both inputs are
requested. Missing upstream data leaves the answer unavailable. A
clear event on a dry catchment returns zero. The graph reports an
estimated discharge in m³/s and a patch with the following fields.

- `reach` gives the cell, actual receiver, outlet, contributing area,
  local runoff and upstream volume. Cell numbers are scoped to the
  body and D8 resolution. Air temperature alone cannot establish ice.
- `upstream` lists immediate donors. `path` follows receivers downstream
  for at most 128 cells. Check `truncated` and `outletCenter`. A path can
  be dry. Flow into a terminal lake is retained there.
- `basin` describes storage at the local depression, when present.
  `balance` totals the land event across the entire mesh. `residualM3`
  measures rain plus snowfall less remaining snow, infiltration,
  evaporation, lake and channel storage and discharge to sea. The tolerance is
  1e−10 times the greater of input volume and 1 m³.
- `terrain`, `drainage`, `weather`, `tick` and `revision` identify the
  inputs and result. The worker holds one event and one catchment.
  The same terrain can be used for a different weather tick.

This is an uncalibrated, three-hour event starting with empty
reservoirs. Atmos samples Planet Lab's water delivery proxy at each
weather grid point. Hydros limits degree-day melt to available snow
and sends 32% of liquid delivery to the channel. The rest is counted
as infiltration. Evaporation uses the study temperature proxy at
reference illumination. Planet groups receiver subtrees sharing
a sill, then Hydros integrates wetted area from the floor upward.
Only excess crosses the sill. Closed basins drain to their lowest
cell. Routing assumes instantaneous transfer within the interval.
The study's annual equilibrium model and this event have different
storage and timing assumptions. This diagnostic does not persist
snow or lake levels between ticks or draw channels in Ray.

### Charge surveyed channel storage

Add `"channelWidthsM":{"73728":1.0,"36864":1.0}` to the profile to
test two one-metre rectangular beds. These are scenario widths in
metres, supplied for up to 64 open land links. The keys are upstream
cell numbers. The sorted list and widths identify the event. Links
outside the list retain the regional model. Keep the list fixed while
travelling, including links outside the current view.

Hydros walks each sampled bed back from its receiver, integrating
the submerged part of each linear segment up to the downstream sill.
All local runoff enters at the head. No water escapes sideways.
`channelStorage` reports the capacity and amount retained. A full
section passes only the excess. An unfilled section ends the path and
the next cell keeps its own local rain. This is a storage estimate.
It does not predict bank width, the shape of a partially filled pool
or travel time.

### Inspect moving sections

The `water-event-v2` result resamples each selected link on the
final signed ground. It targets 2 m intervals, with a limit of 65536
samples per bed. The ordered drainage mesh and the search for a path
still use the 90 m footprint. Inspect `samples` and `riseM` under
`channelStorage` for the finer check. The drainage map keeps the
selected bed summaries across weather ticks. It drops unrequested
links on the next event and retains no fine sample grids.

For a selected, spilling, downhill link, `current` contains `from`,
`to`, `widthM`, `dischargeM3S` and parallel arrays in flow order.
`directions` are unit points in body axes. `bedM` and `levelM`
are absolute heights in metres. Multiply their difference by width
and `speedMS` to recover discharge. `iceFraction` estimates cover
from the Hydros freshwater temperature band. Water may move under ice.
Dry, unfilled, flat and unselected links have no current.

Hydros estimates steady depth from gravity, mean grade and rectangular
bed drag with a fixed coefficient of 0.01. Planet raises the reference
surface to clear sampled intervening relief, shares the highest required
level at a junction, then propagates downstream constraints upstream.
This describes the cross section required to convey the flux. It does
not check actual lateral banks or model water travelling during the
interval. Narrow test slots can imply very deep water. Use
`"channelWidthsM":{"37250":5,"37443":9}` for a pair of downstream
sections on the 704/p2 crossing fixture.

### Check bank contact

With a width for the sampled cell, add
`"bankSection":{"station":170,"cutM":3}` to inspect a potential
incision on that link. Count stations from zero in downstream order.
`planet.runoff` reports `bank.revision` for the static cut and
`bank.section` for the selected cross section. The section contains
33 body-fixed points with offsets, original and proposed ground and
water depth in metres. The maximum cut is independent of weather. It
tapers to zero at the outer ends of the selected network. The shortest
vertical distance to any end limits the cut on both sides of a junction.
The sorted width set and cut limit are part of the bank revision. A
reverse pass keeps the proposed water level from climbing downstream.

`bank.contained` counts stations with a wet centre and two dry
shoulders. Check it against `bank.stations` before using the result.
For a wet reach `section.span` checks the centre and both shoulders
from this station to the next. `minBankM` measures shoulder clearance
above water and `minDepthM` measures water above the centre bed.
`maxSpacingM` reports the largest interval used over the reach. The
target is 2 m, bounded by 65536 height queries including the stations.
Inspect `containedSpans` against `checkedSpans`. Dry reaches and the
last station have no outgoing span.

A dry event leaves the same ground in place. This test leaves
`planet.surface` unchanged. It does not prove containment between
probes or update the regional budget for a changed channel shape.

### Export the bed to the height provider

For the two-link test use the explicit recipe, fixed watershed and
weather profile with the following properties.

```json
{
  "channelWidthsM": {"37250": 5, "37443": 9},
  "bankSection": {"cell": 37250, "station": 170, "cutM": 3, "export": true}
}
```

The cell selects the cross section to inspect. The export includes
both beds. `planet.runoff` returns `bank.heightSource`, which Looks
passes to Ray as `planet.height` for the selected body. The signed
height provider evaluates the same cuts on demand. Strips overlap
by maximum removal and leave the coast sign unchanged. Each compiled
revision binds the base terrain, directions, width and incision. The
loader rejects modified geometry with a stale revision. The height
source allows up to 128 KiB for a surveyed junction. Each sample
batch remains limited to 65536 points.

For each wet link, `bank.currents` contains the consecutive runs of
contained spans. Open intervals split a run. Each knot gives the body
direction XYZ, incised water level in metres, downstream speed in m/s
and ice fraction. The half width reaches the outer shoulders. Terrain
depth clips the water against the banks. At most 1024 intervals can
be exported. Dry events return an empty list.

Only a direct sea receiver permits one final span with open shoulders
(`seaContact`). It must start inside the banks, retain positive centre
depth and end at sea level in the connected submerged tail. On that
link the visual depth tapers toward the shore using a cap of 15% of
the original positive bed height before enforcing downstream stage
order. This approximation leaves the event discharge unchanged.

Looks sends the runs in `planet.conditions` to a renderer advertising
`planet weather-currents-v1`. The layer binds the exact SHA-256 of
`planet.height`. Weather changes leave the bed unchanged. The regional
surface used by the graph and the atmosphere stays unchanged too.
The graph refuses
export if the active survey does not reproduce the centre and shoulder
heights at the stations.

### Inspect the final surface in the placement worker

With body forcing, an exported bank profile and the
`community-v4` surface profile, Looks also passes the signed bed and
the current knots to placement. The worker binds one immutable contact
field per scene. It checks the height digest, the current digest and
the association of each run with its channel. Fine pages and their
halos test for wet ground inside the habitat footprint. A wet footprint
suppresses dry proposals for the cell, so this is conservative on narrow
banks. Far canopy estimates retain their regional sampling.

The graph reports `planet.runoff.bank.contact` at the sample direction.
In a worker, `groundWindow.surface` exposes the final elevation, dry
material weights, local relief and wet state even if wet neighbours
prevent a dry mineral estimate. Its `base` identifies the regional
surface used for runoff and Atmos. Its `terrain` identifies the bed
and `contact` combines the height and current digests. A change in
the current mask leaves the bed and regional routes intact.

The [crossing test](#keep-a-catchment-fixed-during-travel) checks
the water budget, traces a tributary across a rotated edge into
a closed lake and repeats with clear weather. For synthetic spill,
freeze, thaw and ocean-free controls, run
`cargo test --release -p planet -p hydros runoff`.

### Check placement across survey changes

Survey streams with `populationRevision: 1` use the body generation
for plant and mineral candidate IDs. The height digest still gates every
page request. Placement can change when the inputs (for example grade,
moisture or exposed material) change. Archived manifests without this
field retain their original digest-based seeds.

From the workspace use the same installation, bin and cache arguments as
the watershed replay with `modules/planet/tests/consumers.py`. Warm the
fir, wash and sterile coast pairs first. The test reads the height ABI,
holds grade fixed at 0.03, and compares a joined survey with a private
copy of its local field and a fresh joined worker. It checks Atmos,
drainage and runoff identity via `splat graph`, compares the dry material
weights at a common footprint, compares complete placement records,
and expects no placements on the submerged sterile control.

## Prepare terrain during an approach

On Linux, select the Planet height provider and run the application with
`--online-terrain "$STUDIES"`. Use the same Planet Lab installation as
the offline recipe below. The producer runs at reduced CPU priority on
at most six logical CPUs. For GPU inference add `--terrain-gpu "$PYTHON"`
with a compatible ROCm or CUDA Torch environment and the Studies runners
that accept a device argument. The Q8_0 file expands to float32 for
inference. GPU jobs share the device with Ray.

The first ordinary body survey queues a six-face guide. An explicit
latitude and longitude also request a fixed 92.16 km prediction and
then one neighbour across the closest edge. Within 3/8 of a cell on both
axes of a corner, request the remaining incident charts too. Three
charts meet at a cube vertex and four at other junctions.
Selection uses the graph
owner, Planet revision, body recipe and cube coordinates. The cube
resolution scales with body radius to target 48 km cells. Subdivision
for rendering and the weather tick leave those keys unchanged.
A new destination supersedes speculative work. Closing the session
stops the producer. This path currently serves eligible partial-sea
bodies through Looks. When the worker reports ready, its `bindings` object
lists the required survey keys, selected representation and digests.
Consumers must match the visit ID and every binding before adopting a
replacement. A retarget invalidates the previous receipt.

The launcher reports the producer log. Set `SPLATIVERSE_TERRAIN_CACHE`
to choose the parent directory. The default is `splativerse/planet`
under the XDG cache directory. CPU and GPU have separate directories.
Changing the installed scripts, model or interpreter can invalidate
the index. Choose a fresh cache after an in-place driver or package
upgrade. Cache generations share the storage limits below.

On a new approach the provider tries the available group, the nearest
pair, the local survey alone, the six-face guide and
finally ordinary geological ground. A scene pins the selected surveys
across height, placement and weather. Use
`tool terrain-status` to see what the last approach selected and which
fields are ready. Navigator can request a new footprint at a high flight
hold and transfer the camera to a completely prepared scene. Re-enter the
location to retry a failed request. Reading status never starts generation.

The producer checks the packed digest, body recipe, shelf setting and
guide. The guide uses Planet Lab’s snapped 8 × 6 review window. At exact
page ties either adjacent rounding is valid. A bad index falls back even
when it points to a valid survey of another cell on the same planet.
Packing checks raw fields against their manifests and regenerates damaged
inputs. Each visit has a separate request ID outside the scene recipe.
Failed jobs stay stopped until a fresh approach.
A missing or damaged pinned field fails explicit recipe replay.

The `mosaic-v1` recipe sorts contributors by cell index. Each index has
a signed survey digest and a checked window centre. Charts must share
the recipe, model, shelf setting and global guide. Each edge of a cell
defines an inward plane through the body centre. A smooth transition
extends 14% of the nominal cell arc to either side. Multiply the four
edge weights and normalize across contributors. Blend signed beds before
limiting fine detail to preserve their sign. The outer edge of an
incomplete group returns to the shared guide. Older `joined-v1` saves
retain their original taper. Changing an incomplete group can change
heights and live replacement remains a separate gate.

To compare warm fir, wash and coast pairs from both directions, point
`SPLATIVERSE_TERRAIN_CACHE` directly at the producer's populated
`gpu-…` or `cpu-…` subdirectory for the test process alone. Run
`cargo test --release -p planet cached_boundary_replay -- --ignored --nocapture`.
For the five charts along the +X/+Y edge starting at +Z on 704/p2,
use `cached_corner_replay` instead. Both tests read existing surveys
without starting the producer.

Online local surveys use `fine-v2` over the same cached predictions.
Five deterministic relief bands cover 60 m down to 2.56 m. The finer
terms include slope-aligned grooves, elevation-dependent ledges on exposed
beds, 72 cm grain or joints and 28 cm chips. The orientation and phase
use the body coordinates and the local gradient of the signed field.
The [controlled terrain patterns paper](https://doi.org/10.1111/cgf.14992)
motivated the orientation test. The implementation uses a short directional
filter on the existing noise field. The local grade and fan weight modulate the Geologist
ridge, sediment and settled-floor response. Grade at or below 0.5%,
settled floors, fan weights of at least 0.5 and signed heights at or
below 2 m skip the bands. Those are conservative terrain heuristics.
A mapped floodplain would need a hydrology mask. The independent
`diffusion-v1` path below remains the unmodified reference.

For prepared terrain, `planet.surface` queries up to 2 m across can
also return `patch.siteRelief` on dry land. At the centre and eight
directions each at 18 and 90 m, use the same full-detail ground sampler
as the height binding. Opposite rises across a relatively open axis
raise `shelter`. Steep local grades raise `bank` and reduce shelter.
Both values are dimensionless in [0, 1]. This is a shape heuristic.
A real drainage model must still establish catchment area, discharge
and flooding. Vertex sampling never calls the placement stencil.

The layered ground survey shares those observations across a fixed
habitat cell. Lithos exposes 65–100% of its mineral-limited clast supply
depending on bank slope. Botanist can establish a shrub on viable
ground without an overstory. One stable root draw takes the stronger
of terrain and crown shelter. Tree contact, other roots, debris,
wet ground and authored clearings still constrain placement. Only
actual crowns shed litter and deadwood. Plantae supplies the shrub
height, stem contact and fruit variant. Inspect `wash_shelter` on
terrain-backed shrub trials and `sheltered_by` on crown-backed trials.
The detailed window carries these shrubs. The wider regional population
still needs a representation of their cover.

Run `python3 planet/tests/online.py` for publication, reuse, repair
and priority tests. Run `node planet/tests/raw-cache.mjs` for raw field
validation. The Bodies `looks-body-weather` test also checks
the height, placement and weather bindings through both cache levels.

## Manage the online terrain cache

Splat and the background worker share one budget per cache root across
all bodies, CPU and GPU runs and previous generator versions.
`cache config` reports current values and sources. Use `get cache.limit`,
`set cache.limit 16GiB` and `unset cache.limit` for one property.
They also work with `cache.reserve`, `cache.target`, `cache.ram` and `cache.vram`. From a shell,
try `./splat cache get limit --json`. For a group of changes, try
`cache set limit 16GiB reserve 24GiB target 75` or change one pair at
a time. Whole sizes default to MiB. `cache reset limit` clears one
setting and `cache reset` clears all saved limits. Use `./splat cache config
--json` from a shell for effective byte counts and saved MiB values.

Each update atomically replaces `.limits.json` at the cache root.
Workers read it at storage checks, including while deferred for space.
Changes leave active jobs running. Use `cache prune` for immediate
cleanup when idle. These integer environment overrides win over saved
values in the process where they are set.

| Variable | Default | Meaning |
| --- | ---: | --- |
| `SPLATIVERSE_TERRAIN_CACHE_MIB` | 8192 | Maximum managed storage in MiB |
| `SPLATIVERSE_TERRAIN_FREE_MIB` | 20480 | Reserve free filesystem space in MiB |
| `SPLATIVERSE_TERRAIN_LOW_PERCENT` | 80 | Cleanup target as a percentage of the maximum, 1–99 |
| `SPLATIVERSE_TERRAIN_RAM_MIB` | 6144 | Sampled generation process tree RSS threshold in MiB |
| `SPLATIVERSE_TERRAIN_VRAM_MIB` | 4608 | Torch allocator ceiling for one prediction in MiB |

The producer checks immutable cache hits before applying memory limits.
For a missing survey, the initial admission estimates in MiB are

| Work | Host | Device for GPU mode |
| --- | ---: | ---: |
| Global guide | 2304 | 768 |
| Local survey or neighbour | 4096 | 4096 |

These estimates include headroom over measured Q8 peaks on the test
machine. The worker also leaves 512 MiB of available space on each
resource for requested work, or 2048 MiB for speculative work. It
uses Linux MemAvailable and readable cgroup v2 limits for RAM. The
inference process checks its own visible GPU before loading the model.
Torch caps its caching allocator. Driver and other process allocations
remain outside that cap. The worker samples the summed RSS of Node
and its children every 250 ms and cancels the process group on excess.
Shared pages may be counted twice and shorter peaks can escape sampling.

A refusal leaves the selected survey intact. Check `tool terrain-status`.
A new visit or a change to the effective budgets retries deferred work.
An ordinary generator error needs a new visit. These settings do not
control Ray's own tile retention or scene allocations.

Run `cache status`, `cache verify` or `cache prune` in a session. The
shell equivalents start with `./splat cache` and also accept `--json`.
Use the same cache root and limits in both shells. Verification reads
packed surveys and raw field pairs. The next request repairs bad data.
Geographic identity is checked when binding a requested cell. The
persistent counters count detections, so repeated checks of an unchanged
bad entry can increment damage again. The last 64 maintenance events
are available in JSON. Pruning removes eligible data down to the target
and can go lower to restore the free space reserve.

Before a cold job the worker allows 12 MiB for a global prediction or
32 MiB for a region, including temporary work. It checks again after
publication. Temporary files and other applications can change free
space during a job, so the limit can be exceeded briefly. Files
within generator directories count toward usage. Only recognized cache
artifacts can be evicted. Priority goes to speculative surveys, obsolete
generations, then least recently used data. A speculative job can only
displace other speculative surveys. If the job cannot fit, the worker
reports `deferred` and leaves coarser or procedural terrain available.

Surveys loaded in an online session stay protected until exit. New
observer checkpoints protect their terrain across restarts. Replacing a
checkpoint in that cache updates its pin. For an older save or an
independently exported scene, run `./splat cache pin DIGEST` before
pruning. Use the full 64 hexadecimal characters of each digest at the end
of the `planet.height` terrain ID. For a mosaic, skip the comma-separated
cell indices after `mosaic-v1/` and pin each digest separately. Pin both
digests of a legacy `joined-v1` pair. `./splat cache unpin DIGEST` releases only
the manual pin. Protection preserves the bytes. Replay still requires
a compatible generator namespace, installation and scene revision.

## Generate a Q8 survey

The opt-in `diffusion-v1` path prepares a body-specific field before
launch. It uses the independent [Planet Lab runner](https://github.com/splativerse/studies/tree/e282acb/planet/scripts/diffusion)
and the [Q8_0 checkpoint conversion](https://github.com/splativerse/studies/blob/e282acb/planet/scripts/diffusion/MODELS.md).
Supply a trusted Studies checkout with its local Python environment,
terrain-diffusion fork and weights installed. The default model is
`out/diffusion/terrain-q8.gguf` under that checkout. Override with
`--model` and `--python` as needed. The loader reconstructs float32
weights. No model, Node or Python runs inside a viewer tile job.

From the modules checkout, set `BIN` to the installed Bodies bin directory
and `STUDIES` to the reference checkout. Use a fresh output filename.
The example reads an ordinary sterile planet with an atmosphere and a
partial sea. The renderer and provider have no site-specific branches.

```sh
unset SPLATIVERSE_PLANET_PROFILE SPLATIVERSE_PLANET_DIFFUSION
"$BIN/system" 9354 --with climate --with biosphere |
  "$BIN/sample" --with=planet p6 0 0 1 0 0 p6 |
  python3 -c 'import json,sys
s=json.load(sys.stdin)["targets"][0]["planet.surface"]["patch"]
print(json.dumps({k:s[k] for k in ("owner","recipe","revision","terrain")}))' > planet.height
node planet/tools/diffusion.mjs --studies "$STUDIES" --height planet.height \
  --site=-5.7,67.5 --shelf 20 --cache "$PWD/cache" --out coast.survey
export SPLATIVERSE_PLANET_DIFFUSION="$PWD/coast.survey"
export SPLATIVERSE_PLANET_PROFILE='{"body":"p6","forcing":"body","reliefModel":"diffusion-v1"}'
```

Launch the same system with the same installation and environment.
Omit `--site` for six overlapping global faces alone. The full local
prediction uses the centre of the Geologist review window nearest the
requested latitude and longitude. One 1024 × 1024 field spans 92.16 km
at 90 m spacing. Keep it fixed for all levels and views. A fresh crop can
change a shared height. The host opens one immutable survey per profile.
The terrain identity includes the guide frame, model digest, baked
planes and shelf choice via the survey checksum. An incompatible recipe,
missing file or damaged survey fails the binding.

The global guide blends two predicted planes from six faces and adds
procedural relief. The local prediction stores signed heights and
protected fan weights. Studies routes drainage over the whole raw field.
Planet reconstructs the residual and samples the same shore adjustment
as the interactive lab. Zero selects the raw signed branch. The default
20% permits up to 6 m of adjustment inside the patch, 100% up to 30 m.
A 32-cell strip inside the field returns to the procedural reference.
An additional 32-cell strip outside joins that reference to the global
guide. The exterior join is an integration choice. The model's 90 m
output has no additional subpixel landforms inside the patch.

Changing the shelf percentage reuses both predictions. Keep the model,
runtime, terrain and prediction footprint fixed for comparisons. The
cache stores the inputs and output digest next to each float field.
The predictions condition on plate elevations and the runner's fixed
climate inputs. Live weather uses body forcing and the broad terrain
boundary. Time and cloud settings cannot move the signed ground. This
version handles one local area. Independent neighbouring predictions,
regional hydrology reconciliation and physical sediment transport
remain open.

To compare against the independent algorithms, keep the two environment
variables above and run the following from the modules checkout.

```sh
node planet/tests/diffusion.mjs "$STUDIES" planet.height coast.survey reference.json
PLANET_DIFFUSION_REFERENCE="$PWD/reference.json" \
  cargo test --locked --release -p planet compare_diffusion -- --ignored --nocapture
```

## Compare an excavated deposit

A separate procedural control uses a prescribed ancient abrasion axis in
body coordinates. For example, select
`{"body":"p6","forcing":"body","reliefModel":{"excavated-v1":[168,29,-458]}}`
in `SPLATIVERSE_PLANET_PROFILE`. The terrain ID includes the vector.
Supply, uplift, erosion, closure and footprint gate a differential cut
through existing fill. Inspect `landforms.excavation` for removed metres,
locally retained talus metres and exposed fraction. This approximates a
scarp and apron. Gravity, cohesion and friction still need to govern
transfer and deposition between cells.

## Reproduce the Mixed coast comparison

Use Node.js with the [Studies checkout](https://github.com/splativerse/studies/tree/e282acb91f6776d5a86b5d99fc41ed8848dd174c)
at revision `e282acb` and its Planet dependencies installed. Set
`STUDIES` to that checkout. From the modules root run

```sh
root=$(mktemp -d)
export PLANET_REFERENCE="$root/reference"
node planet/tests/reference.mjs "$STUDIES" "$PLANET_REFERENCE"
export PLANET_FIELDS="$root/fields" ATMOS_REFERENCE="$root/air"
node planet/tests/fields.mjs "$STUDIES" "$PLANET_REFERENCE" "$PLANET_FIELDS"
node atmos/tests/flow.mjs "$STUDIES" "$ATMOS_REFERENCE"
cargo test --release --locked -p planet -p atmos -- --include-ignored --nocapture
```

The comparison generator checks the revision and reads the interactive
`labPreset` recipe. It writes reference observations, drainage arrays,
the dry and wet mask and eight independent signed-height pages. It also
extracts a 1024 × 1024 signed little-endian height sample at 5 cm per unit
from the published prediction. Only the latter is an input to the Rust
generator. The provider removes the broad relief, blends the edges and
uses three residual textures across four physical scales. No neural
weights or JavaScript runtime are needed by the provider. A zero-detail
recipe runs without this sample. Missing detail data for a nonzero
request raises an error.

Regenerate older reference data to include the six Geologist layers and
dry substrate weights. The comparison calls the Studies surface sampler
at each unfiltered plate site with water overlays disabled. Material
weights use the sampled height after relief. The broad classification
still governs the relief itself. See the [ground window](../patch/README.md#trace-substrate-into-the-ground-window).
The tests compare every drainage receiver on six 192 × 192 faces and
every broad boundary sample on a 128 × 65 grid. Point and tile heights
allow 0.1 mm error against Studies. Neighbouring Rust edges and
regenerated pages must agree exactly. The test drops the survey and
requests the pages in reverse order.

## Inspect the graph observation

Use a Bodies build with the optional patch providers. Life is optional.
Run from the modules root with the same reference directory.

```sh
python3 build.py --latentverse ../latentverse --with-patch
bin=build/bare-patch/bodies/bin
python3 bodies/sample/planet_test.py "$bin/sample" "$PLANET_REFERENCE"
```

[The sampler check](../bodies/sample/planet_test.py) supplies a stated
one-Earth-radius body. It selects `sample --with=planet`, passing
`SPLATIVERSE_PLANET_PROFILE` as JSON containing a body ID and a typed
recipe. `SPLATIVERSE_PLANET_RELIEF` selects the local sample file. Keep
the asset immutable for the life of a worker. Each process caches one
survey. The terrain ID includes the graph owner, provider revision,
physical recipe and digest of the selected relief input.

Query `planet.surface` for signed elevation. Its `patch` record carries
the plate, bedrock, erosion, gorge incision, local wet state and terrain
ID. The sample diameter filters the geologic relief bands. Fixed diffusion surveys use the same signed point at every footprint. The sampler reports
an incompatible radius separately from a different host or an
unresolved radial direction. The standalone provider can return a 65 × 65
page for levels 0 through 16. Observing the field in the sampler does
not yet establish that a renderer consumed those pages.

## Deliver signed heights to Ray

The native Patch build installs the height library alongside Looks.
For a standalone library use `cargo build --locked --release -p planet-height`.
Use Looks built with the patch providers and a Ray advertising
`planet height-source-v1`. In the same environment as the sampling
check set `SPLATIVERSE_HEIGHT_PROVIDER` to the absolute path of the
trusted library (on Linux, `target/release/libplanet_height.so` for the
standalone build). The application launcher reads `bodyTools.heightProvider`
from the trusted installation unless the environment sets the path.
Use a host whose radius and sea fraction match the recipe. Leave
`SPLATIVERSE_PLANET_PROFILE` unset for ordinary sessions.

Looks asks the graph for the selected body's `planet.surface` record and
publishes the owner, revision, recipe and terrain identity as `planet.height`.
The camera address binds the SHA-256 of those bytes. The native sampler
reconstructs and checks the identity, including the relief digest, before
sharing a read-only survey across Ray's tile jobs. There is no per-vertex
process launch or JSON decoding. The executable path comes from the host.

Ray requests unit directions for its own tile layouts. The sampler gives
the same final elevation at each coincident point, independent of LOD.
For the procedural control, the finished surface preserves negative bed heights and
applies the Studies 1 cm minimum on dry ground. Compare point probes with
`probes.json` from the reference generator. Use `reference.json` for raw
plate observations and the original footprint filters.

The Looks binding supports partial water coasts. An explicit radius
requires layered weather and Ray's `height-source-radius-v1`. A regional
worker can place vegetation and minerals on that sphere when Ray also
advertises `height-source-stream-v1`. Both the scatter manifest and worker
input carry the SHA-256 of `planet.height`. The worker verifies it and
the radius on each exact page and canopy survey before using Ray's
sampled ground. Streams from the original plate survey cannot be reused.
An explicit recipe without forcing leaves weather and waves to Ray. The hash in
`whereami` identifies the loaded snapshot. With `RAY_LOG_LAND=1`,
`terrain.heightPages` reports resident grids beneath the observer,
their selection state and their surface hashes after inundation.

## Planet-driven weather

### Generated bodies

From the Modules checkout, build the native providers and select the
installation. No individual body, land seed or weather seed is required
in the environment.

```sh
python3 build.py --latentverse ../latentverse --with-patch
export SPLATIVERSE_INSTALLATIONS="$PWD/build/bare-patch/graphs.json"
unset SPLATIVERSE_PLANET_PROFILE SPLATIVERSE_PLANET_RELIEF SPLATIVERSE_HEIGHT_PROVIDER
bin=build/bare-patch/bodies/bin
"$bin/system" 704 --with climate | "$bin/sample" --with=planet p2 0 0 1 0 0 p2
../splativerse/splat 704 --no-session --browse
```

In the session use `clock set 0; at p2; go p2 7.7 45`. Check
`whereami` for the physical radius, signed terrain and weather grid.
The inspector resolves each requested body. Looks uses this route for
partial liquid water coasts with the library and a compatible renderer.
Repeat in a new session with `state p2.cloud 0` before visiting.
The body forcing carries `clear: true`. Both layers and the local inset
lose their optical weight. The weather revision gains `/clear-v1`.
Terrain, winds, water energy and ice retain the original values. An
unknown cloud fraction does not assert zero.

If the native observation is unavailable, check `weatherFallback` and
the scene notices. A capable renderer shows a clear preview for
unsupported air or water and preserves a vacuum when air is absent.
An older renderer or missing installation can still select legacy weather.
Build with `--with-life --with-patch` and select `build/live-patch/graphs.json`
to test the regional population with `--with biosphere`. For close-up
detail set `SPLATIVERSE_SURFACE_PROFILE=community-v3` and use a Ray with
`height-source-detail-v1` and `scatter-detail-v1`. The [ground window](../patch/README.md)
uses the radius and digest of the same survey as weather. Leave the variable
unset for the regional population alone. A placement build without a matching
worker or renderer capability reports a weather fallback.
To request a survey explicitly without placement, set
`SPLATIVERSE_PLANET_PROFILE='{"body":"p2","forcing":"body"}'` in
the launcher environment. An unavailable explicit selection fails.

Repeat with seed 17305. Use the same installation for both commands.
Inspect `planet.conditions.patch.bodyClimate`, `forcing`, `reads` and
`revision`. The host supplies the target ID. Planet derives independent
terrain seeds from its graph identity, rounds the radius to metres and
sea coverage to a whole percent and generates plates without a learned
relief file. The host can still specify a matching recipe. Ray accepts
radii of 100,000 to 20,000,000 m. A missing capability or mismatched
snapshot fails the binding.

The coupled model currently applies to settled liquid water coasts
with air. Atmos converts pressure from bar to hPa and warmth from K to
°C. Gravity must be 1–30 m/s², pressure 300–2,000 hPa and temperature
−5 to 38 °C. Humidity starts at an assumed 80 percent. The square root
of equatorial speed relative to Earth sets bounded band and vortex
scales. Tilt above 90° reverses jet and spin signs. These are model
assumptions. The epoch starts at tick zero and each step is three hours.
No separate reference fixture supplies winds or geography.

For a generated body the resolved forcing carries
`"reservoir":"airTemperature"`. Atmos integrates up to 24 hours of
near-surface temperature from six-hour history samples and the requested
instant. At tick zero it uses the instantaneous value. Hydros estimates
open water above +1 °C and complete cover below −1 °C with a smooth
transition. It interpolates the prescribed cold and warm water transfer
values by temperature. Ice reduces evaporation and moisture supply and
limits currents, local wind sea and incoming swell. This is a bounded
approximation with no stored ice mass, salinity or seasonal heat budget.

Read `observation.water.iceFraction`, `temperatureK`, `supply` and
`hsM` on a wet sample. Supply is a unitless moisture contribution.
Atmos uses upwind moisture in the cloud calculation. Looks requires
`weather-sea-ice-v1` and supplies the same diffuse reflectance as its
solid water scenes. Ray receives the ice area and the wet area separately.
At seed 704 on p2, sample longitude 84.375° E at latitudes 22.5°,
28.125° and 33.75° N at tick zero to see open, partial and complete
cover. The entire sea on p4 is solid. It stays outside this water and air
model.

The inspector distinguishes unsupported dry surfaces, frozen seas and
other condensates from inapplicable gas envelopes and lost atmospheres.
Missing observations retain their reason. Run the `looks-body-weather`
CTest to compare both generated worlds, seek forward 1,000,001 ticks
and return, and exercise the unavailable cases.

### Explicit control

Add this example `forcing` field to the selected body's profile. These
values reproduce Mixed coast side B in the regression comparison.

```json
{
  "forcing": {
    "epochTick": 64,
    "probeId": 152,
    "climate": {
      "seed": 1729, "gravity": 9.81, "pressureHpa": 1000,
      "temperatureC": 21, "humidity": 74, "eddies": 14,
      "projectionPct": 7, "jet": 1, "bands": 1, "spin": 1
    }
  }
}
```

The observation uses `epochTick + floor(seconds / 10800)`. Use nonnegative
ticks through 2147483647 for the current Ray reader. The provider accepts
the full unsigned 32-bit range. The optional probe ID defaults to zero and
labels a sample independently of the camera and weather identity. Omit
`forcing` for a terrain-only profile. The retired string selection and
missing climate fields are rejected.

The signed terrain supplies radius, elevation and wet fraction.
[Atmos](../atmos/src/flow.rs) takes the seed, gravity in m/s², launch
pressure in hPa, air temperature in °C, relative humidity in percent,
storm count, projection percentage, signed jet and spin multipliers and
band frequency. It solves broad currents with overlapping time windows
and a spherical spectral projection. [Hydros](../hydros/src/lib.rs)
uses wind history to supply currents, surface moisture, swell and local
waves. [Atmos columns](../atmos/src/column.rs) then resolve cloud type,
altitude and optical depth. Both crates consume the same
[spherical field contract](../weather-grid/src/lib.rs).

`planet.conditions` identifies the terrain, climate and absolute tick.
Looks delivers the same observation via `planet weather-grid-v2`, with a
finer inset at the requested site. Its unsigned 32-bit `seed` is the
climate seed reported by the inspector. It stays fixed across locations
and ticks so Ray can reproduce local cloud and wave variations.
The worker caches one snapshot.
Reconstruction is independent of playback history. No wind input files or
Studies installation are used during playback.

The explicit control defaults to `"reservoir":"prescribed"` for the
Studies thermal bands. Select `"reservoir":"airTemperature"` to use
the temperature model instead. The selection is part of the cache key
and weather revision. The terrain does not depend on this choice.
Alternate condensates and gas giants still need separate validation.
The lower water column includes fractional cover, base, depth, optical
depth, relative condensate centroid, free rise and outflow spread. The
centroid is the first vertical moment of the same condensate path used
for extinction. The Studies controls check spread against each cloudy
site's outflow recipe. Clear columns carry no lower layer.

The upper field independently supplies coverage and wind. Studies
provides no optical path or physical bounds for the veil. Atmos models
it as wind-aligned ice with an estimated base above the inversion and
near the −38 °C level, capped at 18 km. Loft interpolates thickness
from 450 to 1,550 m and ice path from 5 to 17 g/m². Extinction assumes
30 µm effective ice radius. These are water-world model choices.
Ray projects both layers into Gaussians, selects detail and lights
them. The graph never supplies a baked shadow or a camera-dependent
choice of model.
