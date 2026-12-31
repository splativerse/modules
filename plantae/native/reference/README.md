# Plantae · native growth reference

The native `plantae_growth` library grows explicit specimens from the
recorded Three.js studies. The reference viewer and JavaScript runtime
are optional development tools.

| What to try | What it exercises |
| --- | --- |
| [Grow Meadow blooms](#grow-a-native-specimen) | A recipe, its growing conditions and a seasonal change. The catalog spans 24 controls and 23 studies. |
| [Visit the coast on 5158/p3](https://github.com/splativerse/splativerse/blob/main/docs/tutorials/sky-and-coast.md) | The optional [biosphere build of Bodies](../../../README.md#try-the-consolidated-providers) uses one upright flowering form from Plantae in the revision 3 surface palette. |
| [Check a flower and a nearby gap](https://github.com/splativerse/splativerse/blob/main/programs/README.md#check-a-flower-and-a-nearby-gap) | Revisit the same roots after orbital travel and compare survey records with rendered detail. |

## Grow a native specimen

Link `plantae_growth` and include [plantae/plantae_growth.h](../include/plantae/plantae_growth.h). Start from the 24 reference defaults and seed 1729, then apply the seven Meadow blooms overrides.

```cpp
using namespace plantae;
Recipe meadow{.reproduction=Reproduction::Flowers, .stature=.55, .habit=53,
              .forks=22, .spread=57, .support=22, .blade=38};
auto summer = grow("example-root", meadow);
meadow.deciduous = 100;
meadow.orbit = 270;
auto winter = grow("example-root", meadow);
```

Summer has four primaries, nine laterals, 151 blades and nine visible flower sites. Winter retains the same 13 shoots and attachment records. All blades are marked `shed` and the buds have `visible == false`. Filter the complete snapshot for presentation. A blade or bud starts at `snapshot.axes[site.parent].points[site.node]`. Points are in metres relative to the root, with Y up. The reference linear RGB tints include illustrative shading.

Use the host's stable root ID together with `site.key` for identity. Each birth key contains the shoot's path of sibling numbers before pruning, part kind and local ordinal. Two buds can share a tip. The ordinal distinguishes them. These keys survive seasonal shedding, changes in retention and switching flowers to fruit for the same structure. Array indices are local to the snapshot. Changing the seed, structural inputs or growth revision can regenerate the tree. Do not use this recipe to establish a population.

[plantae/plantae.h](../include/plantae/plantae.h) also exposes `validate(recipe)` and `express(recipe, current, history)` for callers that only need environmental response. Both `express` and `grow` take optional current and historical resource observations. Each has a light transmission in [0, 1] and a finite additive water adjustment. The solo experiment uses full transmission and zero adjustment. Structure uses the supplied history, falling back to current resources. Active energy responds to current conditions, dormancy and damage. Unsupported controls or resources and empty root IDs throw `std::invalid_argument`. Validate external seeds before converting them to `std::uint32_t`.

## Compile close geometry

Include [plantae/plantae_geometry.h](../include/plantae/plantae_geometry.h) and link the same `plantae_growth` target. Pass the complete snapshot from `grow`. The compiler takes no new random draws.

```cpp
auto plant = compile(summer);
const plantae::Geometry& mesh = plant.geometry;
const auto& organ = plant.organs.at(summer.axes.size()); // first blade
if (organ.triangleCount) {
    auto material = mesh.materials.at(organ.firstTriangle);
    auto tissue = plant.tissues.at(material);
    auto normal = plant.normals.at(organ.firstTriangle);
}
auto rebuilt = compile(grow(plant.rootId, plant.recipe, plant.current, plant.history));
```

The indexed mesh uses the original root frame and metres. Use its measured height and horizontal radius for bounds. Requested stature controls growth, so the resulting height can differ. The compiler leaves trunk collision radius at zero. Each organ records its original attachment and a contiguous triangle range. Shed axes, shed blades and hidden buds keep empty ranges. Look up the parent in the complete axis array, including shed axes. Keep `recipeRevision`, `growthRevision` and `geometryRevision` with persistent replay inputs.

The [construction notes](outputs.md) describe the swept stems, bent and twisted blades, petals, discs, stamens and fruit. Treat each blade or petal as one sheet visible from either side. Normals come from the final triangles. The compiler omits faces that collapse at float precision. It groups linear tints into 16 brightness bands per tissue to fit the Life palette. It leaves the reference viewer's extra vertex lighting out of the materials. Leaf transmission of 0.58 and petal transmission of 0.38 are illustrative choices. Other tissues are opaque.

## Share a flowering form across a lineage

For a host that already knows which mature roots can flower, `floweringHerb` builds a flexible prototype directly from a stable lineage ID and a reference height. It uses the same native shoot, blade, bud and mesh construction as a full specimen. Link `plantae_growth` and include [plantae/plantae_geometry.h](../include/plantae/plantae_geometry.h).

```cpp
auto herb = plantae::floweringHerb(lineageId, .8);
double scale = supportedHeightM / herb.geometry.heightM;
```

Compile once per lineage and reference height. Scale uniformly about each accepted root using the host's supported height. For replay keep `herbRevision`, `growthRevision` and `geometryRevision` with the cache key. Use the instance root ID together with each organ's birth key to distinguish instances. An empty ID or a reference height outside 0.025–2 metres throws `std::invalid_argument`.

Revision 1 draws the habit, stem, blade dimensions, colour and petal count from the lineage ID. It shows one upright shoot with a terminal flower. The stem, blade, petal and pollen each use one material. The trunk radius remains zero. The horizontal radius stays within 30% of height, the crown allowance in the example tuft trial. Across the 256 test lineages at 0.8 m, radii ranged from 0.141 to 0.240 m and the largest mesh had 1,211 triangles.

The [streamed surface palette](../../README.md#streamed-vegetation) calls
`floweringHerb` at a reference height of 0.8 m. It selects the shape
after establishment for a repeatable share of primary ground tufts
between 0.15 and 1.60 m tall. Secondary shoots keep their ordinary tuft
form. The shape preserves lineage, root ID and supported height. The morphology revision controls selection and the field revision controls geometry.

The flowering share is illustrative. This helper bypasses `express` and
seasonal conditioning. To study the response of a specimen to light,
water or season, supply the recipe and resources to `grow`, then call
`compile`. The Meadow blooms recipe above does not determine which roots
establish on a generated coast.

## Inspect the optical summary of an herb

Include [plantae/plantae_optics.h](../include/plantae/plantae_optics.h) and link `plantae_growth`. The summary leaves the source mesh intact. The [surface palette](../../README.md#streamed-vegetation) can attach the face ranges from the three-piece fit to the mesh. Consumers can use these intervals with their own optical approximation. The palette carries no fitted ellipses.

```cpp
auto herb = plantae::floweringHerb(lineageId, .8);
auto summary = plantae::summarizeRibbons(herb, 2);
for (const auto& element : summary.elements) {
    const auto& attachment = herb.organs.at(element.organ).site;
    auto tissue = herb.tissues.at(element.material);
}
```

Choose one, two or three equal groups of longitudinal steps per blade or petal. The compiler supplies six steps. Each ellipse follows the midrib chord and the combined width directions of its rows. Its perpendicular semi-axes `along` and `across` are in local metres. The face normal points along `cross(across, along)`. For a lighting gradient, interpolate `normalStart` to `normalEnd` along the first axis and normalize. Adjacent pieces share their boundary normal.

The source range starts at `firstTriangle` and covers `triangleCount` faces. `areaM2` measures the one-sided source sheet. The ellipse fits inside the projected interval bounds, which can limit its area. The sum of ellipse areas cannot measure silhouette coverage. Multiple ellipses can leave visible pinches at joins. Evaluate those gaps before selecting a display representation.

Keep the faces indexed by `fallbackTriangles` explicit. These include the shoot, disc and stamens. A changed row layout, mixed materials or a failed fit preserves the entire affected ribbon. Empty organ spans retain their indices. Inconsistent face ranges, invalid indices, nonfinite vertices or an invalid piece count throw `std::invalid_argument`. Include `ribbonRevision` and the piece count with the source geometry key when caching a summary.

The [projection comparison](review/README.md) shows the same curved
blades from the side and above. Run it to measure silhouette and
lighting separately before changing a fit.

## Check the native implementation

Run from plantae/native after the [standalone configure step](../../../README.md#exercise-partial-configurations) with build directory `build`.

```sh
cmake --build build --target surface_test entity_test plantae_test plantae_growth_test plantae_geometry_test plantae_herb_test plantae_optics_test
ctest --test-dir build -R '^(surface|entity|plantae.*)$' --output-on-failure
```

For an independent C++20 check without Latentverse or Python, compile the sources directly.

```sh
mkdir -p build
c++ -std=c++20 -Iinclude reference/expression.cpp reference/growth.cpp reference/geometry.cpp tests/plantae_geometry.cpp -o build/plantae-standalone
build/plantae-standalone
```

The native checks cover validation, resource history, season, replay and birth keys. When Python 3.9 or later is available at configure time, `plantae-reference` also reads the independent fixtures. It compares state, counts and sampled attachment indices exactly for all 87 specimens. Reach, daylight, energy, last shoot tip, first blade measurements and first bud location use absolute or relative tolerance 10⁻¹² for double precision math across libraries. It reports both maximum errors, excluding zero references from relative error. The 2,582 sweep cells check layout digests, valid response ranges and attachment invariants. The sweeps have no captured growth landmarks.

The geometry test checks root-relative bounds, finite unit normals, organ ranges and replay. The reference check also compares full triangle counts per group for all 87 specimens. Matching those counts leaves vertex-level and visual comparisons open. The optics test checks all three interval counts on 256 herb lineages, including exact source coverage, bounds, area and normals. The [surface test](../tests/surface.cpp) checks revision 2 replay, revision 3 selection and optional face groups. The [entity test](../tests/entity.cpp) checks population identity and parent links.

## Start with a flowering meadow

Use [catalog.json](catalog.json) to build an input vector. Copy all defaults, apply the chosen study's overrides, then apply any explicit edits. Keep the seed with the individual. For **Meadow blooms** at seed 1729 the four primaries support nine lateral shoots, 151 blades and nine flower sites. The full mesh has 9,931 triangles. Changing reproduction to Berries should leave the same supporting shoots and bud positions. Rotating the camera should change none of these values.

Use [recipe.py](recipe.py) from plantae/native with Python 3.9 or later. It exports v1 JSON for the original viewer or a future native reader. The examples recover a specimen, vary the reproductive display, then create a sweep. The exporter only reconstructs inputs. It does not draw the resulting plants.

```sh
python3 reference/recipe.py --check
python3 reference/recipe.py 'Meadow blooms' > meadow.json
python3 reference/recipe.py 'Meadow blooms' --seed 0 --patch '{"reproduction":"Berries"}' > berries.json
python3 reference/recipe.py 'Meadow blooms' -n 4 > flower-array.json
python3 reference/recipe.py 'Growth forms' -n 8 --axes habit forks > crowns.json
```

The independent layout check covers 2,582 populated cells. It compares the ordered coordinates and swept values against the captured JavaScript output.

[Growth rules](growth.md) describe the generator. [Reference cases](#acceptance-data) capture observable outputs. A study names a starting recipe and a set of axes. A new plant can combine any valid settings. Adding a new study should require no renderer change.

## Module boundary

The generated surface and the specimen study share geometry code.
They begin with different inputs.

```mermaid
flowchart LR
    Site["Site and lineage pool"] --> Root["Established root"]
    Root --> Shape["Surface palette"]
    Shape -->|selected primary tuft| Herb["Shared flowering herb"]
    Shape --> Other["Ordinary tuft or woody form"]
    Herb --> Mesh["Mesh and optional ribbon ranges"]
    Mesh --> Ray
    Other --> Ray
    Study["Explicit recipe and resources"] --> Growth["Growth snapshot"]
    Growth --> Specimen["Specimen mesh and organ spans"]
```

- **Latentverse** supplies containment, typed references, observations and requirements. The laboratory module used a host containing sites and lineages, with each individual under a site and a typed reference to a lineage. The [graph exercise](https://github.com/splativerse/splativerse/issues/40#issuecomment-8172849957) reproduced growth for 23 studies, 325 one-axis samples and nine stand members. It used explicit inputs and the reference generator. No plant vocabulary was added to the core.
- **Botanist** resolves establishment, the shared local lineage pool, feasible growth stages and root placement. Plantae expresses the chosen genotype under local conditions. Keep [population identities](../../../botanist/native/SURFACE-LIFE.md) separate from morphology and rendering revisions. A world may support many lineages with local dominance. A named example must never establish life on its own.
- **Hosts** can be habitats, planetary surfaces or authored scenes. Resolve environmental values at a defined time and footprint, with source, units and validity. A missing measurement stays unknown. Air pressure, photon flux, local spectrum and immersion need independent evidence. An established root with unavailable morphology retains its identity and reports the missing capability.
- **Ray** receives root-relative meshes, materials, placement and optional triangle ranges. It can release rendering detail independently of the population.

## What the graph must carry

The [catalog](catalog.json) records all 24 fields with their source names, limits, defaults, enumeration order and logarithmic flags. It includes the four illustrative spectra and pigment responses. These are reference controls for a water-dependent model, with no claim of biological calibration. Use explicit adapters between the host and this versioned vocabulary.

| Scope | Controls | Meaning |
|---|---|---|
| Host and epoch | tilt, orbit | Degrees. Orbit is the seasonal phase, measured from the northward equinox. |
| Local site | latitude, wetness, temp, soil | Degrees, water regime from arid through immersed, growing-season °C and substrate. Wetness above 75 also affects buoyancy. |
| Local medium | pressure, oxygen, co2 | kPa, volume percent and ppm. |
| Local light | light, spectrum | Photon flux in µmol/m²/s and the filtered 400–750 nm mix at the organism. Power alone cannot recover the spectrum. |
| Lineage architecture | stature, habit, forks, spread, support | Potential axis length in metres, dominance, branching, angular spread and rigidity. |
| Lineage tissue and development | blade, storage, extension, reproduction, pigment | Blade width, stem storage, growth habit, reproductive display and pigment response. |
| Lineage response | deciduous, retention | Leaf loss propensity and dead lateral branch retention in percent. |
| Individual | dieback | Damage in percent. A dormant individual can recover at the next season. Death is a separate condition. |

Also carry an unsigned 32-bit reference seed including zero, an attachment frame and position, generator revision, and current and historical site transmission and water adjustment. Each placement in a stand has its own seed and local X/Z offset. The original solo recipe assumes unobstructed light and zero local water adjustment. These defaults describe the controlled experiment.

Native integration must respect Botanist's water transport, gravity, wind and growth-stage limits. Keep the reference replay path measurable separately from applying those extra constraints. Do not silently clamp a requested world to the atlas range. Expose unsupported inputs and record the rule that limited growth.

## Range of forms

| Use these studies | Check for |
|---|---|
| Growth forms · Dominance × branching | A continuous range from several low leaders to a narrow, strongly dominant crown |
| Seasons & tilt · Dieback & retention · Dormant or dead | Opposite seasons, reversibility, standing dead wood, detached branches |
| Alien suns · Atmospheres · Climate bands | Pigment overlap, partial pressures, temperature and water availability |
| Lichen mat · Prairie grass · Desert rosette | Small ground forms, narrow blades and radial leaves |
| Columnar cactus · Barrel cactus · Grandidier’s baobab · Madagascar octopus tree | Ribbing, spines, swollen trunks, taper and crown position |
| Meadow blooms · Fruit & nuts | Petals, stamens, berries and capped nuts on stable sites |
| Twining vine · Rhizome colony | Helical stems, below-ground connectors and above-ground runners |
| Rainforest canopy · Giant sequoia · Coastal conifers | Tall branching envelopes and terminal foliage sprays |
| Kelp bed | Flexible submerged tissue, altered blade curvature and suppressed woody growth |

Every entry has an exact base recipe and ordered axes. Names describe the reference's visual studies. They do not assert taxonomy or biological feasibility. The controls allow crossovers such as a flowering runner. There is no need for one C++ class per preset.

## Reconstruct the sweep tool

Version 1 has two input forms. A specimen has `seed`, `parameters` and optional `settings`. An array has `seed`, `base`, ordered `axes`, resolution `n` and derived `rows`. Apply the six condition defaults to old recipes missing those fields. Validate all other inputs. Restore from the base and axes, then recompute the rows. Inspecting a base specimen uses its values exactly. A sweep replaces only the selected coordinates. Each cell keeps the same seed. Taking a cell as a new base makes its full parameter vector available for the next experiment.

| Distinct axes | Numeric resolutions | With choices |
|---|---|---|
| 2 | 2, 3, 4, 6, 8 | 2, 3, 4 |
| 3 | 2, 3, 4, 5, 6 | 2, 3, 4 |
| 6 | 2, 3 | 2, 3 |
| 8 | 2 | 2 |

For coordinate i, use t = i/(n−1). Interpolate linear ranges directly and logarithmic ranges as min × (max/min)^t. Stature uses three significant digits. Other sampled scalars round to the nearest integer, with ties toward positive infinity. Sample choices at round(t × (count−1)). Orbit alone uses round(360 × i/n), avoiding a duplicate full turn. Base controls can retain fractional values.

The first two axes are column and row. For three axes wrap the third axis into tiles with ceil(√n) tiles across. Leave unused cells null. For six and eight axes, even-numbered coordinates starting at zero are base-n column digits, odd ones are row digits, least significant first. Traverse tiles by row then column and cells within each tile by row then column. **Fit each** and **True scale** affect viewing only. Blade visibility, camera rotation and file export must leave the growth records untouched.

## Acceptance data

All JSON Lines files have one case per line. Start with the exact discrete outputs. For numeric comparisons report absolute and relative errors, allowing for the numeric precision of the port. The captured values are reference observations, independent of GPU pixel output.

| File | Coverage |
|---|---|
| [specimens.jsonl](specimens.jsonl) | 87 specimens, including the 23 bases, all 16 extension × reproduction pairs, seed endpoints, five petal counts, season, damage and spectrum controls. Apply each patch after the study overrides. Orders count surviving axes at depths 0–3. The first blade tuple contains parent, node, length, half width, bend and twist. Full and preview maps give triangle counts by nonempty material group. |
| [arrays.jsonl](arrays.jsonl) | 26 layouts including 6D, 8D and an incomplete last tile row. Each digest hashes compact UTF-8 JSON of [row, column, swept values…] tuples in traversal order with JavaScript number formatting. |
| [communities.jsonl](communities.jsonl) | 12 stands of nine plants. Compare seeds, local placements, historical and current resources and resulting counts. |
| [debris.jsonl](debris.jsonl) | 15 cases covering short and prolonged accumulation, burial without decay, and persistent wood. Compare the actual stock separately from the bounded sample. |

With a separate checkout of the reference program and its dependencies installed, run `node reference/capture.mjs "$PLANTAE_SOURCE"` from plantae/native. This checks the recorded files byte for byte using the original JavaScript implementation. The catalog pins source fingerprints and Three.js 0.180.0. Use `--write` only to capture an intentionally revised baseline. Review the diff. No Node installation is needed for normal Life builds.

## Port status and next steps

**Explicit specimens.** Full meshes matched the reference triangle counts
by group across 87 specimens. Mean silhouette overlap over three views
was 99.96% for Meadow blooms, 100% for Barrel cactus, 99.93% for Twining
vine and 99.98% for Grandidier’s baobab. The [illustrated comparison](https://github.com/splativerse/splativerse/blob/main/docs/reference/milestone-6.md#native-plants-at-close-range)
uses CPU projections.

**Generated plants.** The revision 3 surface palette can mark up to
three intervals per blade or petal on the flowering herb. When Ray
advertises `planet scatter-pieces-v1`, Bodies writes those ranges into
the shared mesh. Ray constructs [optical levels and shadow summaries](https://github.com/splativerse/ray/blob/main/docs/scene-format.md#group-triangles-for-distant-views)
from the triangles and keeps full geometry up close. The [5158/p3 replay](https://github.com/splativerse/splativerse/blob/main/docs/reference/milestone-6.md#optical-groups-across-a-restart)
confirmed the same prepared groups and root on return. Group counts
alone cannot show how an individual flower or its shadow changes with
distance.

**Experimental hierarchy.** A separate [Meadow blooms experiment](https://github.com/splativerse/splativerse/issues/40#issuecomment-8172849957)
grouped 151 fitted blades, 162 analytic stem segments and 90 flower
pieces into 35 shoot, 12 main-stem or three whole-plant summaries by
material. Only the blade fits used a learned model. This hierarchy is
outside the surface palette. Reconstructing the plant still requires its
children or the original recipe.

**Open work.** Broader generated forms need evidence for local resources,
seasonal flowering and competition. Compare which forms can grow, which
establish and which remain visible across sites and worlds. Preserve
root and attachment identities across changes in rendering detail.
Moving shade, gaps through distance changes and the balance of shed
material still need separate checks.
