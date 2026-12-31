# Botanist populations

The native graph adapters own site composition, growth limits and root placement.
The Rust `botanist.pool` provider owns lineage traits. Existing graph names
such as `life.cover` and the original ID prefix remain for saved queries.
[Plantae](../../plantae/README.md) builds meshes after a root establishes.

## Try a site

From the modules repository root, build the [plant providers](../../README.md#exercise-partial-configurations), then run

```sh
build/plant-providers/botanist/botanist_probe --schema
build/plant-providers/botanist/botanist_probe garden 1 42 0 0 0 0 4 2 established 294 .65 180 .8
```

## Bind a site

Link the CMake target `botanist_population` and include [botanist/community.h](include/botanist/community.h). Generate a pool once per canonical world key, generation revision and seed. A stable key includes the reality and the world's identity within it. Avoid display labels, local ordinals reused between systems, map coordinates and sample order. A habitat can instead supply its own named pool with stable, distinct lineage IDs.

```cpp
const auto pool = botanist::Pool::generate(worldKey, revision, seed);
const auto result = botanist::sample(pool, point, site);
```

For graph queries call `botanist::registerCommunity(providers, kinds, poolAt, siteAt)` with the applicable kind mask and two callbacks on a Latentverse sample and target. Both callbacks are required. A missing pool at an individual site is allowed. Repeated lineage IDs in a supplied pool make a composition query unsupported.

The host resolves each ground contact into one stable frame shared by all queries for that surface. On a rotating body, use the body-fixed Cartesian position in metres at the actual terrain elevation. In a habitat, use the habitat-local contact position. A change in camera altitude, map projection, tile origin or viewing direction must leave the coordinates for the same contact unchanged. Botanist uses all three coordinates to sample patch variation.

The sample retains the reality, revision, frame, local metres, epoch seconds, radius and requested spatial resolution. The callbacks share one immutable query and the results are cached only within it. Direct calls to `sample` and `screenGrowth` reject malformed points with `std::invalid_argument`.

| Graph provider | Output |
| --- | --- |
| `life.pool` | Candidate pool identity, independent of whether the site is occupied |
| `life.cover` | Projected fractions [ground, canopy] in [0, 1] |
| `life.ground-dominant`, `life.canopy-dominant` | Lineage with the largest fraction in that stratum, inapplicable for an empty layer |

The [probe](probe.cpp) shows registration and extraction of the full `Community` from the successful cover observation. This includes sorted subordinate members, exclusions, the original site observations and their validity. Leave Botanist unregistered and the graph reports a missing provider. Explicit sterility gives zero cover even without a pool. Unknown occupancy stays unknown. A site on an inhabited world can still be bare. A missing condition propagates its status, and an out-of-range measurement is unsupported.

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

Use [growth.h](include/botanist/growth.h) to test a proposed plant independently of occupancy. `botanist::screenGrowth(point, lineage, site, plant)` evaluates one geometry at one height. Its `GrowthSite` supplies effective gravity, gas density, steady relative wind speed, design gust speed and the positive water potential difference available for transport. This last quantity excludes gravitational head. The host supplies it in pascals, separately from the fractional moisture used to estimate cover.

For each proposed stage, supply its liquid density, flow demand, hydraulic path resistance, safety reserve, stem and anchorage limits, and projected load areas. The [worked cases](tests/growth.cpp) compare a pole and a crown. Each area has a drag coefficient and a height above the root. The screen evaluates the [transport and bending equations](SURFACE-LIFE.md#a-first-hydraulic-and-mechanical-envelope), using the larger moment under steady wind or gusts.

An available result includes the remaining hydraulic budget in Pa, stem and anchorage margins in N·m and inherited height margin in metres. A negative margin or zero available water potential fails the screen. Missing or invalid measurements leave the budget absent. This is a static screen, with no simulation of branch flex, development or evolutionary history. The community provider reports potential heights independently.

## Resolve sizes for a local community

The optional [stages API](include/botanist/stages.h) in `botanist_population` screens
the lineages present at a contact. Pass the resolved community and loading
conditions at that same footprint and epoch. For example, try this
hypothetical design case with a known `community`.

```cpp
#include <botanist/stages.h>

botanist::GrowthSite loads{"Illustrative loads", 800000., 9.81, 1.2, 5., 15.};
auto assumptions = botanist::exampleGrowthScenario();
auto report = botanist::resolveGrowth(community, loads, assumptions);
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
Run `ctest --test-dir build/plant-providers -R stages --output-on-failure` to check the
gravity and gust controls and unavailable evidence.

### Select a size for one woody root

Pass the original report, the root's shape and its stable ID to
`botanist::woodyHeight(report, shape, root.id)`. Revision 1 draws a uniform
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

Use the [placement API](include/botanist/placement.h) with a resolved growth
report for one square in a fixed grid. This example limits a 16 m cell to
six canopy plants and thirteen ground clumps.

```cpp
#include <botanist/placement.h>

auto roots = botanist::place(report, "garden/grid-16m/4/-5", 16., 6, 13);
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
`botanist::establishTuft(fineFraction, candidateId)` on each primary tuft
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
within `botanist::stemGapM` (10 cm) of each root you want to resolve. Apply
display limits after this step.

```cpp
std::vector<botanist::RootContact> roots{
    {"oak", botanist::Stratum::Canopy, -.04, 0.},
    {"sedge", botanist::Stratum::Ground, .04, 0.}
};
auto excluded = botanist::excludedRoots(roots); // {false, true}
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
one square patch to `botanist::spread(stems, widthM, limit)`. Give each tuft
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

For a denser stand, call `botanist::stand(shoot, patchId, viableHeightM,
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

Call `botanist::tuftDecision(fineFraction, candidateId)` from
[placement.h](include/botanist/placement.h) for the fine-soil test. It returns
a probability in [0,1] and a stable draw in [0,1). The current linear
ramp begins at 0.18 and saturates at 0.50. `passes()` is the same strict
comparison used by `establishTuft`. A passing draw can still lose space
to a neighbouring stem.

For a surviving root, `plantae::surface::floweringDecision(entity, revision)`
in [surface.h](../../plantae/native/include/plantae/surface.h) returns a draw and threshold in
64 bins. Revision 3 considers primary ground tufts 0.15 to 1.6 metres
tall inclusive. Ineligible forms, shoots and the revision 2 palette
have no such decision. The lineage sets the threshold. The root ID
selects the draw within that lineage. The decision concerns morphology
only. It makes no claim about flowering season.

Both queries use the same rules as generation and leave the population
unchanged. Run `ctest --test-dir build/plant-providers -R 'placement|surface'` to check
the threshold boundaries and the seeded 5158/p3 flower.

## Inspect an established population

Use [entity.h](include/botanist/entity.h) in `botanist_population` after determining
which primary roots and shoots survived establishment. Build one immutable
snapshot per resolved patch. For example, this patch holds a primary and
one nearby shoot of the same lineage.

```cpp
#include <botanist/entity.h>

std::vector<botanist::Entity> roots{
    {"a","sedge","",botanist::Form::Tuft,botanist::Stratum::Ground,1.,2.,30.,.34,false},
    {"b","sedge","a",botanist::Form::Tuft,botanist::Stratum::Ground,1.3,2.,65.,.22,true}
};
auto patch = std::make_shared<const botanist::Population>(point,"garden",std::move(roots));
botanist::registerPopulation(providers,kinds,patch);
graph::Sample query(graphInstance,providers,point);
const auto& count = query.inspect(point.frame,"life.population");
if (count.status == graph::Status::Available) {
    auto population = std::static_pointer_cast<const botanist::Population>(count.value.whole);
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
of type `botanist::ExternalParents` to the receiving population. Map the
primary ID to its owning patch key, lineage ID, form and stratum observed
at the source. The owner key is opaque to Botanist. Look up a missing local
parent in `population->externalParents`, then query the owning patch for
its placement. Botanist checks the supplied traits and rejects a primary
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
