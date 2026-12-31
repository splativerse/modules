# Life

Life models vegetation for [Splativerse](https://github.com/splativerse/splativerse). Give it the temperature, moisture, light, and rooting conditions at a site to estimate ground and canopy cover. You can run the model on a single habitat without generating a planet or opening a graphics window.

## Native providers

The [Rust crate](src/lib.rs) owns the world occurrence draw, scenario
decision and lineage pool. [Botanist](../botanist/src/cover.rs) selects
local cover from supplied lineage traits. The Latentverse adapters retain
the public names `life.pool`, `life.cover` and the dominant lineage queries.
They validate graph types, unavailable evidence and footprint metadata.
The [native bridge](../native/src/habitat.rs) borrows data for one call.
Both adapters link the same Rust archive when the patch is enabled.

From the modules root, inspect a world without a viewer.

```sh
cargo run --locked -q -p life --example life -- list
cargo run --locked -q -p life --example life -- sample life.occurrence 42
cargo run --locked -q -p life --example life -- sample life.pool 42
```

The host decides what climate eligibility means. The scenario gives
the minimum age and fraction of eligible worlds. The sampler passes
the original opaque generator key and identity bytes. A missing observation
stays unavailable. Sterility produces a measured zero for both strata.

The older C++ growth tests, root placement, morphology and surface
representations still serve the regional worker. Their migration needs
separate checks of viable stages, root IDs and representation.

To study one plant through the seasons, use [Plantae](plantae/README.md#grow-a-native-specimen).
Its C++20 library builds shoots, blades and flower sites from an explicit
recipe. On [generated coasts](#visit-a-generated-coast), Life uses one
Plantae form for a share of established ground plants. The full set of
23 studies remains available for experiments.

## Try a site

Check out [Latentverse](https://github.com/splativerse/latentverse) beside Life, or pass its checkout with `-DLATENTVERSE=...`. Use CMake, a C++20 compiler and stable Rust with Cargo. Build from the life directory inside the modules workspace.

```sh
cmake -S . -B build
cmake --build build
ctest --test-dir build --output-on-failure
build/life_probe --schema
build/life_probe garden 1 42 0 0 0 0 4 2 established 294 .65 180 .8
```

The example samples a site with a four-metre radius and a two-metre filter. Expect about 68% ground cover and 40% canopy cover. The percentages can add up to more than 100% because the layers overlap.

Change `garden` to `second` to compare two species pools under the same conditions. Try `sterile` or `unknown` instead of `established`, or quote `'?'` to omit a measurement.

The probe accepts these arguments in order.

```text
WORLD REVISION SEED X_M Y_M Z_M SECONDS RADIUS_M RESOLUTION_M OCCUPANCY TEMP_K MOISTURE LIGHT_WM2 ROOTING
```

These are explicit habitat inputs. The example supplies occupancy. The separate world module below can supply scenario occupancy for a generated world.

## Visit a generated coast

The habitat probe above needs only Life and Latentverse. To visit
5158/p3, follow [Explore a seasonal sky and a living coast](https://github.com/splativerse/splativerse/blob/main/docs/tutorials/sky-and-coast.md).
Life is optional in Bodies. In an existing setup with the sibling
checkouts configured, run these commands from their common parent.

```sh
cmake -S bodies -B bodies/build -DLIFE="$PWD/life"
cmake --build bodies/build --target system sample looks --parallel 8
cmake --build ray/build --target ray planet_models wind_fetch --parallel 8
cd splativerse
./splat 5158 --terminal --with biosphere --no-session
```

The `biosphere` scenario supplies world occupancy. Ray's `wind_fetch`
provides independent terrain samples. Enter these commands one at a
time. Wait for the orbit to load and for each landing to settle.

```text
go p3 orbit
ray lens 44 2 0
ray fly-to 1-plates-sea0.5@22.7011208,-151.4149915,0,0,-89 surface
survey
ray fly-to 1-plates-sea0.5@22.7011581123,-151.4146900177,0,0,-89 surface
survey
```

Look for `flowering-herb` at the first landing and an empty disk of
2.5 nominal metres around the second. The [flower and nearby gap](https://github.com/splativerse/splativerse/blob/main/programs/README.md#check-a-flower-and-a-nearby-gap)
route checks both after orbital travel and the plant again after restart.
Compare accepted centres with the image. A distant view can hide a small
plant while its root remains in the [population](#inspect-an-established-population).

## Choose a world occurrence scenario

Link the independent `life_occurrence` target and include [life/occurrence.h](include/life/occurrence.h) to add searchable world properties. The community target works without it. Linking alone activates no graph rules.

For example, a host with a `collection` → `world` edge and these four properties on `world` can register the scenario before constructing its graphs.

```cpp
life::registerOccurrence(module,
    {"collection", "world", "world-id", "key", "eligible", "age", "life"},
    {.fraction = 0.5, .minimumAgeGyr = 1.0});
```

The last binding field, `life`, is an optional Latentverse part for the table and search. Registration checks the kinds, edge, properties, units and both explicit scenario parameters. The world ID and generator key are opaque nonempty text. Include the reality and generation revision in the host's canonical keys. Preserve all integer digits when encoding keys. Keep display names, local terrain, site suitability and the camera out of both keys. Climate eligibility is a global 0 or 1 supplied by the host. Age is a nonnegative number in Gyr.

Occurrence revision 1 uses a deterministic stream keyed by the revision, `life.occurrence`, the generator key and world ID, in that order. The draw is the resulting integer modulo one million divided by one million. This keeps the draw in [0, 1) at graph serialization precision. The minimum age and fraction are **scenario choices**. There is no calibrated estimate of life's frequency or onset here.

| World property | Meaning |
| --- | --- |
| `biosphere` | `established` if climate permits, age reaches the minimum and the draw falls below the fraction. Otherwise `sterile` for valid inputs. Missing or invalid inputs leave the value unknown. |
| `biosphere-reason` | Explanation of the result, including unknown values and direct host overrides |
| `biosphere-draw` | Stable draw for this world, unchanged across climate or scenario parameter changes |
| `biosphere-fraction`, `biosphere-min-age` | Host-selected occurrence fraction and minimum age in Gyr |
| `biosphere-revision` | Version of the occurrence algorithm, independent of the lineage pool version |

Use `biosphere=established` or `biosphere=sterile` in a bounded graph query. A fraction of zero provides a sterile control under the same climate and identity. Pass an unresolved value to a site as `Occupancy::Unknown`. Even on an established world, local cover may be zero. Retain the host's canonical bindings, scenario settings and occurrence revision with a discovery.

The [headless fixture](tests/occurrence.cpp) queries 128 equally eligible worlds, compares the two endpoint controls, renames the graph entries and repeats the query. Run `build/occurrence_test` to see the resulting count.

## Bind a site

Link the CMake target `life_community` and include [life/community.h](include/life/community.h). Generate a pool once per canonical world key, generation revision and seed. A stable key includes the reality and the world's identity within it. Avoid display labels, local ordinals reused between systems, map coordinates and sample order. A habitat can instead supply its own named pool with stable, distinct lineage IDs.

```cpp
const auto pool = life::Pool::generate(worldKey, revision, seed);
const auto result = life::sample(pool, point, site);
```

For graph queries call `life::registerCommunity(providers, kinds, poolAt, siteAt)` with the applicable kind mask and two callbacks on a Latentverse sample and target. Both callbacks are required. A missing pool at an individual site is allowed. Repeated lineage IDs in a supplied pool make a composition query unsupported.

The host resolves each ground contact into one stable frame shared by all queries for that surface. On a rotating body, use the body-fixed Cartesian position in metres at the actual terrain elevation. In a habitat, use the habitat-local contact position. A change in camera altitude, map projection, tile origin or viewing direction must leave the coordinates for the same contact unchanged. Life uses all three coordinates to sample patch variation.

The sample retains the reality, revision, frame, local metres, epoch seconds, radius and requested spatial resolution. The callbacks share one immutable query and the results are cached only within it. Direct calls to `sample` and `screenGrowth` reject malformed points with `std::invalid_argument`.

| Graph provider | Output |
| --- | --- |
| `life.pool` | Candidate pool identity, independent of whether the site is occupied |
| `life.cover` | Projected fractions [ground, canopy] in [0, 1] |
| `life.ground-dominant`, `life.canopy-dominant` | Lineage with the largest fraction in that stratum, inapplicable for an empty layer |

The [probe](probe.cpp) shows registration and extraction of the full `Community` from the successful cover observation. This includes sorted subordinate members, exclusions, the original site observations and their validity. Leave Life unregistered and the graph reports a missing provider. Explicit sterility gives zero cover even without a pool. Unknown occupancy stays unknown. A site on an inhabited world can still be bare. A missing condition propagates its status, and an out-of-range measurement is unsupported.

### What to supply

Provide the source and the following fields on the same physical footprint. Use growing-season means applicable at the query epoch. A passing shadow or sunset has no immediate effect on abundance.

| Site field | Meaning |
| --- | --- |
| `temperatureK` | Mean near-surface growing temperature in kelvin |
| `moisture` | Mean accessible liquid water as a fraction of local capacity, 0 dry to 1 full |
| `lightWm2` | Mean incident surface irradiance in W/m², including night |
| `rooting` | Fraction of the footprint with substrate that roots can penetrate |
| `resolutionM` | Physical width of the supplied environmental filter in metres, if known |

Supply measured or modeled environmental fields directly. Display colors and climate class names cannot establish any of these values. Supply the physical support and uncertainty of each input when known. The community retains those observations. `cover.resolutionM` reports the coarsest known filter width across the request and its inputs. Cover uncertainty remains unspecified because the model is uncalibrated.

Cover and dominance revision 2 filter the population fields independently. `Community::patchWidthM()` uses the larger of the requested filter width and footprint diameter. For example, two 8 m patches can have different modeled cover within one 1,100 km temperature band. Both report the coarse environmental support and assume uniform conditions below it. Increasing the requested width smooths the patches. The pool and occurrence revisions stay unchanged.

## Check a vascular growth stage

Use [growth.h](include/life/growth.h) to test a proposed plant independently of occupancy. `life::screenGrowth(point, lineage, site, plant)` evaluates one geometry at one height. Its `GrowthSite` supplies effective gravity, gas density, steady relative wind speed, design gust speed and the positive water potential difference available for transport. This last quantity excludes gravitational head. The host supplies it in pascals, separately from the fractional moisture used to estimate cover.

For each proposed stage, supply its liquid density, flow demand, hydraulic path resistance, safety reserve, stem and anchorage limits, and projected load areas. The [worked cases](tests/growth.cpp) compare a pole and a crown. Each area has a drag coefficient and a height above the root. The screen evaluates the [transport and bending equations](SURFACE-LIFE.md#a-first-hydraulic-and-mechanical-envelope), using the larger moment under steady wind or gusts.

An available result includes the remaining hydraulic budget in Pa, stem and anchorage margins in N·m and inherited height margin in metres. A negative margin or zero available water potential fails the screen. Missing or invalid measurements leave the budget absent. This is a static screen, with no simulation of branch flex, development or evolutionary history. The community provider reports potential heights independently.

## Resolve sizes for a local community

The optional [stages API](include/life/stages.h) in `life_community` screens
the lineages present at a contact. Pass the resolved community and loading
conditions at that same footprint and epoch. For example, try this
hypothetical design case with a known `community`.

```cpp
#include <life/stages.h>

life::GrowthSite loads{"Illustrative loads", 800000., 9.81, 1.2, 5., 15.};
auto assumptions = life::exampleGrowthScenario();
auto report = life::resolveGrowth(community, loads, assumptions);
```

The inputs above are available water potential difference in Pa, gravity in
m/s², gas density in kg/m³ and steady and gust speeds in m/s. Soil fill
alone cannot supply the water potential difference. Leave missing
measurements absent. The [example assumptions](stages.cpp) are uncalibrated
and require explicit selection.

- `report.viable` counts lineages with at least one supported size. A sterile
  or empty community has a known count of zero even without loading data.
  Missing community evidence propagates its status. An unresolved stage
  leaves the count unavailable and the shape list empty.
- `report.shapes` gives the tallest passing **tested** height and crown
  radius in metres per viable lineage. The form, stratum, community order
  and original cover fraction are preserved. A rejected lineage leaves
  its area unassigned. The two strata can overlap.
- `report.trials` retains each plant proposal, its check, the hydraulic and
  mechanical budgets when known, and the reasons for exclusion. Evaluation
  stops at the first unavailable check. The original community still
  records exclusions due to habitat or regional absence.

The example tries 5%, 10%, 25%, 50%, 75% and 100% of inherited height.
For each of four forms it scales the stem and crown radii with height.
Demand scales with crown plan area. Hydraulic resistance is the coefficient
in Pa·s/m² times height divided by stem area. The two projected loads are
the stem silhouette acting at half height and a fraction of the crown plan
area acting at the form's specified height ratio. The stem moment limit is
`strengthPa × π × stemRadiusM³ / 4`. Anchorage scales with crown plan area.
Every proposal passes through `screenGrowth`. These simplified assumptions
omit age, buckling, growth history and competition for rooting volume.

In the [controlled example](tests/stages.cpp), a branching lineage with a
60 m inherited limit reaches a tested 30 m at 9.81 m/s² and 60 m at
1 m/s². Both cases use the same windless atmosphere and water budget.
Run `ctest --test-dir build -R stages --output-on-failure` to check the
gravity and gust controls and unavailable evidence.

### Select a size for one woody root

Pass the original report, the root's shape and its stable ID to
`life::woodyHeight(report, shape, root.id)`. Revision 1 draws a uniform
`u` from the root ID and scales the tallest viable height by `1 − 0.7u³`.
The shortest passing trial sets a floor. A lineage with one passing
trial keeps that height. The distribution favours mature crowns and
includes shorter individuals down to 30% of the local limit. For an
unclipped distribution, the mean height is 82.5% of the limit and the
mean projected area is 72% of the mature area.

Apply the same scale to the stem, branches and crown. With the current
trial geometry, hydraulic demand in Pa decreases linearly with height.
Wind moment and stem capacity both vary with height cubed. Anchorage
capacity varies with height squared, so a smaller plant has at least
the same safety factor. The stages test repeats the full growth screen
at the chosen heights. If those proportions change, revisit this check.
The distribution models size variation only. Individual age and changes
in relative trunk taper during growth remain open.

## Place roots in a metric cell

Use the [placement API](include/life/placement.h) with a resolved growth
report for one square in a fixed grid. This example limits a 16 m cell to
six canopy plants and thirteen ground clumps.

```cpp
#include <life/placement.h>

auto roots = life::place(report, "garden/grid-16m/4/-5", 16., 6, 13);
```

For a habitat-dependent bound, pass `habitatPlacementRevision` (4)
after the two limits and optionally a pointer to `CanopyDemand`. The
report separates canopy cover, expected stem count from crown sizes,
the local limit and admitted roots. Cross-cell competition still follows.
The example capacity is twelve stems per 256 m² at full cover. The cell
key rounds fractional capacity consistently across visits. A lower
caller limit can only shorten the prefix. Revision 3 remains the default.

Use `basalRadiusM(form, heightM)` for the local disk that an established
plant reserves against other occupants. Basal contact revision 1 reserves
4 cm for each tuft or shoot and 1.42 times the example growth scenario's
stem radius for woody forms. Use resolved height in metres before visual
scaling. These are illustrative clearances. Crown cover, competition
between roots and the dimensions of individual mesh variants are separate.

Each root refers to `report.shapes[root.shape]`. The index is valid for
that report only. `eastM` and `northM` are offsets along the two local
patch axes in metres from the cell centre. Each lies in [−8, 8) here.
`turnDeg` gives rotation in the patch basis in [0, 360). The host defines
the axes and maps roots onto its surface.

- Pass a stable cell ID including world, grid revision and cell coordinates.
  Placement revision 3 retains the revision 1 keys by cell, stratum, lineage and
  slot. Reordering a report preserves IDs and transforms. Reducing either
  limit keeps the first accepted roots in that layer. Both layers share
  the same spacing check even when one layer is hidden.
- The expected number of trials per lineage is its projected cover times
  cell area divided by mean circular crown area. For woody plants,
  `GrowthShape::meanAreaRatio` accounts for the size draw above and the
  shortest supported trial. A stand with a full range of sizes budgets
  72% of mature area per root. A single passing size uses 100%. The
  measured height limit and crown radius stay unchanged. Pass revision
  2 as the last argument of `place` to replay mature-area placement.
  A fractional trial gets a deterministic draw. Tufts use at least
  0.25 m radius to represent clumps.
- Canopy candidates that pass their density draw compete for the limited
  slots in proportion to projected cover. For example, a broad tree and
  a hundred narrow trees can have equal cover. Ordering by stem count
  previously let narrow trees claim all six slots. The
  [placement test](tests/placement.cpp) reproduces this case. Ground
  candidates retain their density order. A changed canopy neighbour can
  affect a ground collision or a nearby shoot. Surviving roots retain
  their IDs, bearings and positions.
- The sampler tries at most 256 candidates per layer.
  It rejects centres within 0.10 m of an earlier
  accepted root in the same cell. These are illustrative budgets and
  spacing rules. Crowns can overlap. Counts may fall short of the
  requested limits. Resolve contact between cells separately below.
- A known zero yields an empty list. Check `report.viable` before calling.
  An unresolved or inconsistent count raises `std::invalid_argument`.
  The host still needs to check ground contact and local inundation.

When a local substrate sample is available, call
`life::establishTuft(fineFraction, candidateId)` on each primary tuft
before including it in the spreading population. Repeat for each new
shoot using its own ID and a fresh sample at its own root. The fraction
is the share of the local surface occupied by penetrable fine soil.
Keep unavailable observations distinct from a known zero. The function
requires a nonempty ID and a finite fraction in [0, 1].

Tuft establishment revision 1 rejects candidates at or below 18% and
accepts all at or above 50%. Between those illustrative bounds the
probability rises linearly. A stable draw per ID lets a candidate keep
its place when the substrate improves. This optional screen leaves the
pool, candidate IDs and transforms unchanged.

### Resolve root contact across cells

After establishment and before spreading shoots, gather primary roots
from both sides of each boundary, including corners. Transform their
positions into a common metric frame. Include every potential neighbour
within `life::stemGapM` (10 cm) of each root you want to resolve. Apply
display limits after this step.

```cpp
std::vector<life::RootContact> roots{
    {"oak", life::Stratum::Canopy, -.04, 0.},
    {"sedge", life::Stratum::Ground, .04, 0.}
};
auto excluded = life::excludedRoots(roots); // {false, true}
```

Each flag refers to the corresponding input. Keep the ID strings alive
through the call. Empty IDs and nonfinite coordinates raise
`std::invalid_argument`. Copies of the same ID ignore each other.

In contact revision 1, two distinct roots compete only when their centres
are strictly less than 10 cm apart. Canopy takes priority over ground.
Within a layer the lower stable draw from the ID wins, with the ID itself
breaking ties. Each root competes against its original neighbours. If A
beats B and B beats C, both B and C are excluded, even when A cannot
reach C. This keeps the required search radius at 10 cm. Surviving roots
retain their positions and IDs.

### Spread shoots

To fill some of the gaps between clumps, pass all the primary stems of
one square patch to `life::spread(stems, widthM, limit)`. Give each tuft
its chosen height and local lineage fraction. Give other stems zero
fraction so they reserve space. Use the same metric origin for every cell.

Each eligible stem has eight deterministic trials within 0.65–1.65 m
of its centre. Local cover controls density. The probability and height
fall towards the edge. One priority order resolves the 18 cm spacing
check across cell boundaries, then the budget takes a prefix. Each shoot
carries a stable ID and an index into the input stems for its lineage.
This illustrative model stops after one generation. The host checks
surface support at the shoot's own location.

When a neighbouring cell uses a rotated basis, first transform the
stem position into the request axes. Set `Stem::quarterTurns` to the
number of positive right angles from the stem's own axes to those of
the request. One turn maps `(x,y)` to `(-y,x)`. This preserves the
shoot ID and rotates its offset and bearing. Ordinary cells use zero.
Resolve all contributing stems before taking the requested footprint.

For a denser stand, call `life::stand(shoot, patchId, viableHeightM,
groundCover)` with the sum of supported tuft fractions at the source and
the tallest passing stage of this lineage. Use the same patch key and
metric origin for all its cells. Revision 1 of the stand pattern leaves
the shoot ID, position and turn intact. The host can still use the open
shoot directly.

Two rotated bands of smooth value noise (5 m and 1.25 m) vary maturity
and the probability of a dense group. The analytic gradient of the
broad band damps the fine band near transitions. These are illustrative
spatial scales, inspired by Inigo Quilez's *Value noise derivatives* and
*fBM*. The gradient describes the stand pattern. Terrain slope and
site climate require their own observations. Raising cover can promote
a sparse group without shortening it. Raising the viable height changes
stature independently. Heights between a shoot and its passing ceiling
are interpolated estimates. The growth solver tests discrete stages.

The [placement checks](tests/placement.cpp) cover density, reordering,
tuft establishment, contact across rotated cells, crowding and
independent limits on the two layers.

## Replay two plant decisions

Call `life::tuftDecision(fineFraction, candidateId)` from
[placement.h](include/life/placement.h) for the fine-soil test. It returns
a probability in [0,1] and a stable draw in [0,1). The current linear
ramp begins at 0.18 and saturates at 0.50. `passes()` is the same strict
comparison used by `establishTuft`. A passing draw can still lose space
to a neighbouring stem.

For a surviving root, `life::surface::floweringDecision(entity, revision)`
in [surface.h](include/life/surface.h) returns a draw and threshold in
64 bins. Revision 3 considers primary ground tufts 0.15 to 1.6 metres
tall inclusive. Ineligible forms, shoots and the revision 2 palette
have no such decision. The lineage sets the threshold. The root ID
selects the draw within that lineage. The decision concerns morphology
only. It makes no claim about flowering season.

Both queries use the same rules as generation and leave the population
unchanged. Run `ctest --test-dir build -R 'placement|surface'` to check
the threshold boundaries and the seeded 5158/p3 flower.

## Inspect an established population

Use [entity.h](include/life/entity.h) in `life_community` after determining
which primary roots and shoots survived establishment. Build one immutable
snapshot per resolved patch. For example, this patch holds a primary and
one nearby shoot of the same lineage.

```cpp
#include <life/entity.h>

std::vector<life::Entity> roots{
    {"a","sedge","",life::Form::Tuft,life::Stratum::Ground,1.,2.,30.,.34,false},
    {"b","sedge","a",life::Form::Tuft,life::Stratum::Ground,1.3,2.,65.,.22,true}
};
auto patch = std::make_shared<const life::Population>(point,"garden",std::move(roots));
life::registerPopulation(providers,kinds,patch);
graph::Sample query(graphInstance,providers,point);
const auto& count = query.inspect(point.frame,"life.population");
if (count.status == graph::Status::Available) {
    auto population = std::static_pointer_cast<const life::Population>(count.value.whole);
    const auto* shoot = population->find("b");
    const auto* parent = shoot ? population->find(shoot->parentId) : nullptr;
}
```

Use the original stable IDs and the local patch axes. The numeric fields
are east and north offsets in metres, turn in degrees in [0, 360) and
positive height in metres. The final flag records density. Primary roots
have an empty parent ID. A shoot must name a primary with the same
lineage, form and stratum. Input order is preserved by
`entities()`. `find(id)` returns a pointer valid for the snapshot's
lifetime, or null for an absent ID. The host supplies the pool ID and
ensures the lineage belongs to it.

When a shoot crosses a patch boundary, pass an optional fourth argument
of type `life::ExternalParents` to the receiving population. Map the
primary ID to its owning patch key, lineage ID, form and stratum observed
at the source. The owner key is opaque to Life. Look up a missing local
parent in `population->externalParents`, then query the owning patch for
its placement. Life checks the supplied traits and rejects a primary
claimed both locally and externally. An undeclared parent still fails.
Each patch counts and indexes only the roots and shoots it owns.
The index borrows immutable IDs and expires with the snapshot.

Register the provider only for a resolved patch. A known empty patch
returns zero. Omitting the provider gives `Missing`. The query must
target the original host and match its frame, metres, epoch, radius,
resolution, reality and revision exactly. A mismatch on an applicable
kind gives `Unsupported`. A new sample needs its own resolved snapshot
and registry. The [population checks](tests/entity.cpp) exercise these
cases with two rooms in an authored habitat.

## Generate a rooted plant

The [morphology API](include/life/morphology.h) in `life_community`
selects a reusable mesh from an entity's attributes. For example,
inspect a prototype from the patch above without a renderer.

```cpp
#include <life/morphology.h>

if (auto p = life::prototypeOf(patch->entities().front())) {
    auto mesh = p->generate(p->lineageId,p->variant);
    auto firstColor = mesh.colors.at(mesh.materials.at(0));
}
```

Cache by lineage ID, variant and `life::morphologyRevision`. Enumerate the
available shapes with `life::prototypesOf(lineage)` when preparing a shared
library. Reserve `prototypeOf(entity)` for deciding which shape to use
after placement. Revision 2 keeps the original tuft geometry and adds
three woody forms. The generated pool has 24 tuft and 18 woody prototypes.

### Streamed vegetation

Surface revision `surface::habitatMorphologyRevision` (4) keeps the
same palette size as revision 3. Each lineage inherits its choice of
arch or upright grass, ordinary or layered branching crowns, and rounded,
rayed or cupped petals. The plant's existing supported height and habit
draw still determine whether it can flower. Use the same surface revision
for `palette` and `select`. The model key carries the selected style.
The underlying species and population keys are independent of that choice.

Link `life_surface` and include [life/surface.h](include/life/surface.h)
for the extended palette. A consumer can enumerate
`life::surface::palette(lineage, revision)` once, then call
`life::surface::select(entity, revision)` after establishment.
Cache by `modelKey()`, variant and revision. Pass the **original**
lineage ID to the generator. This preserves the biological identity when
two shapes share a lineage. Revision 2 replays the base forms above.

Surface revision 3 adds a [flowering herb](plantae/README.md#share-a-flowering-form-across-a-lineage)
to each ground tuft lineage. The generated pool now has 48 plant models,
including six herb prototypes. Only established primary roots from 0.15 through 1.60 m
can use it. Each lineage has a stable share from 2 to 8 in 64. A draw
from the root ID picks the individuals. A shoot keeps its own ordinary
tuft form even if its parent flowers. No roots, heights, soil cover or
parent links change. The fixed patch API retains its base shapes.

Pass `life::surface::Pieces::Include` as the third argument to
`palette` or `select` to request optional groups of faces. Include
this choice in the cache key for generated mesh resources. Each
`Geometry::pieces` entry gives a zero-based first triangle and a count.
Groups use one material each, occur in face order and never overlap.
Keep the usual representation for ungrouped faces. The default omits
groups. Both modes yield identical model keys, vertices, faces,
materials and bounds. When Ray advertises `planet scatter-pieces-v1`,
Bodies includes [blade and petal intervals](plantae/README.md#inspect-the-optical-summary-of-an-herb)
in the mesh. Ray can group them for distant views and shadows while
retaining the triangles for close inspection.

The height window and shares are illustrative. The shape depicts a
flowering stage without predicting whether a plant flowers at this
time of year. The host still decides which plants can establish and
how tall each grows. The geometry uses no assumed atmospheric mixture.

### Tufts

To inspect a tuft directly, call
`life::tuftGeometry(lineageId, dense, tall)`. An empty ID raises
`std::invalid_argument`. At revision 1 each lineage
has its own blade width, curvature, colour mix and flowering frequency.
An open group has 14 fans of five blades. A dense group keeps those 70
blades and adds 36 fans, bringing the total to 250. Both sizes have one
dominant flowering stem. These are illustrative shapes with no seasonal
flowering model.

The root is at the origin in metres, with +Y up and a 15 mm embed.
The short and tall prototypes reach 0.34 m and 0.80 m above the root.
Scale about the root by the chosen site's supported height divided by
`mesh.heightM`. The measured `radiusM` bounds the mesh in the XZ plane.
Treat ribbons as two-sided. Each triangle uses zero-based vertex indices
and its material indexes the linear RGB palette. The [mesh checks](tests/morphology.cpp)
cover repeatability, density, bounds, face area and palette indexing.

### Woody forms

For a supported stage, scale the whole mesh around its root by
`entity.heightM / mesh.heightM`. The root ID selects a repeatable branch
pattern from the lineage's three variants. One has a 12 m reference
height and the other two have 26 m reference heights. These are units
for scaling. The site's hydraulic and mechanical checks determine the
height of the actual plant. Scaling preserves the form ratios from
`exampleGrowthScenario()`.

| Form | Stem radius / height | Crown radius / height | Architecture |
| --- | ---: | ---: | --- |
| Pole | 0.010 | 0.055 | High crown with whorls of short limbs and sparse lower sprays |
| Compact | 0.018 | 0.25 | Broad, rounded crown with spreading branches |
| Branching | 0.012 | 0.16 | Forks that rise from a central leader |

The lower stem stays axial for contact. Its base flares below the
surface. The upper leader leans with its attached branches. Each
lineage varies the crown taper, spread, leaf proportions and pigment.
The geometry carries per-material `translucency` alongside linear RGB.
Use the prototype default when the vector is empty. Bark is opaque.

The [woody generator](woody.cpp) uses the crown lever ratio to distribute
branches and an illustrative plan-area budget for leaf sprays. A pair
of triangles represents a small spray. The growth screen uses a bulk
load estimate. It does not integrate drag over the realized triangles
or solve branch junctions and motion. A custom growth scenario with
different proportions would need corresponding geometry.

## Model limits

Pool revision 1 uses twelve potential lineages with inherited environmental preferences, growth form and potential height. A continuous 25 km field approximates regional prevalence and dispersal limits. Finer patches at 8 m for herbs and 64 m for trees modulate abundance. Large footprints attenuate these variations toward their mean using the larger of the footprint diameter and filter width. This is an approximation, with no explicit dispersal history or integration over heterogeneous terrain. Fitness combines temperature and moisture tolerance with saturating light response. Relative weights divide available rooting area within each layer, leaving some bare ground.

A placed root is a candidate for a screened growth stage. Life supplies the rooted geometry. The host maps it onto the surface and the renderer handles lighting. Compare a new stand against the previous distribution, silhouettes, shadows, local lighting and tracing cost at the same seed, time and location.

[Life at a sampled site](SURFACE-LIFE.md) describes the wider design. Keep later modules independent. A [Structures](https://github.com/splativerse/structures) generator requiring builders needs evidence of builders, even at a densely forested site.
