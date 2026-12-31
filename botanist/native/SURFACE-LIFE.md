# Life at a sampled site

Proposed module contracts · 28 December 2026 · [Integration tree](https://github.com/splativerse/splativerse/issues/10)

The [optional world scenario](README.md#choose-a-world-occurrence-scenario), [community provider](README.md#bind-a-site), [growth checks](README.md#check-a-vascular-growth-stage), [root placement](README.md#place-roots-in-a-metric-cell) and [tuft morphology](README.md#generate-a-rooted-tuft) implement the first parts of this design. The host supplies a stable spatial grid and resolves ground contact. Variations of water-dependent, carbon-based life are in scope. Other chemistries have no implementation or occurrence rules in this iteration.

The [Plantae design record](plantae/README.md) specifies the next plant module and its reference cases. Existing population and placement providers retain responsibility for establishment and stable roots.

## Two questions at every site

1. What could the local environment support?
2. Which organisms, if any, are established here in this realization?

A liquid coast can be lifeless. A world with a biosphere can have barren sites. A missing Life module leaves biological occupancy unknown. An explicit sterile world has zero occupancy. Neither situation should block mineral or ice detail.

```mermaid
flowchart TD
    E[Site conditions from a body or habitat] --> G[Resolved graph sample]
    B[Biogeography and established populations] --> G
    G --> L[Optional Life modules]
    G --> A[Independent substrate and weathering modules]
    L --> P[Established roots and shoots by stable ID]
    A --> D
    A --> I[Navigator and reports]
    P --> I
    P --> M[Reusable local geometry per lineage and growth form]
    M --> D[Registered render adapter]
    P --> D
    D --> R[Ray geometry, splats and filtered cover]
```

Keep the sample identity, frame, coordinates, epoch, footprint, resolution, units, validity, uncertainty and sources with every result. Where a result is unknown, explain which measurement would resolve it. Required capabilities fail at registration if absent. Measurements can still be unavailable at individual sites.

The optional [population snapshot](README.md#inspect-an-established-population)
retains individual IDs and parent links for the resolved patch. One graph
sample exposes the count and index. The host can use that same snapshot
to instantiate geometry without creating a graph entry for each blade.

## Select modules independently

Record a known taxon only when supplied. Describe ecological function, mode of attachment, growth form, development stage and physiology separately. A generated analogue can have a functional description without an invented Earth ancestry.

| Candidate provider | Local requirements | First observable output |
| --- | --- | --- |
| Aquatic phototrophs | Liquid medium, light at depth and nutrient availability | Suspended concentration or an attached mat with a support surface |
| Lichen symbioses | Suitable substrate, wetting cycles and light | Patch coverage and margins |
| Bryophytes | Surface moisture, exposure and substrate | Moss cushions or mats with rhizoids |
| Vascular herbs | Accessible water, light and rooting volume | Clumps with individual blades and interspersed shoots |
| Woody and other tall vascular forms | Hydraulic transport, load-bearing tissue and anchorage | Single axes, sparse crowns or branching canopies |

These groupings describe candidate modules. An [algal plankton population](https://oceanservice.noaa.gov/facts/phyto.html) can drift. A [lichen](https://www.anbg.gov.au/lichen/what-is-lichen.html) includes a fungus and a photosynthetic partner. [Mosses](https://anbg.gov.au/bryophyte/what-is-moss.html) need no tree root or xylem contract.

Use existing biome and cover patterns as initial spatial priors. Inspect the same seed and site before moving placement out of the [legacy terrain implementation](https://github.com/splativerse/ray/blob/081cce49/src/parametric/land/planet.cpp#L848-L965). Keep the [coastal vegetation preview](https://github.com/splativerse/bodies/blob/68b38a6/looks/looks.cpp#L660-L668) identified as a substitute. Avoid deriving occupancy from ground color, ocean fraction or camera distance.

## Variation belongs to a place

Generate a bounded pool of lineages for each inhabited world. Store the pool identity and generation revision in the graph. Reuse the same lineages wherever conditions allow. A habitat can instead reference a supplied pool. Keep species identity, community composition and individual variation distinct.

| Scope | What varies | What stays recognizable |
| --- | --- | --- |
| World | Available lineages, shared ancestry where modeled, inherited trait ranges and growth architectures | The same lineage has one identity across regions |
| Region | Relative abundance, dispersal barriers and regional absences | Neighboring regions can share species in different proportions |
| Site | Moisture, substrate, exposure, elevation, competition and patchiness | Adjacent samples resolve the same population across tile edges |
| Individual | Age, size, branching and orientation within inherited limits | The same plant persists across lens, camera and detail changes |

Consume the underlying Standpoint fields at a declared physical resolution. Map pixels, display colors and category boundaries must never seed a forest. Use continuous fields for transitions where possible. Report coarse or unknown support when only a regional classification is available. Life interprets those environmental observations. Standpoint can display a derived community layer without making climate depend on vegetation.

Filter the available pool by tolerances and reachability. Weight eligible lineages by local fitness and regional prevalence, then sample correlated patches with stable spatial identities. Keep bare ground as an explicit possibility. A dominant species may account for most cover while others occupy gaps, understory or wet margins. Do not force diversity at a genuinely restrictive site. Report fractional cover by stratum so overlapping moss and canopy are not treated as competing for the same area.

**Acceptance** · Follow a transect from exposed rock through woodland to a wet margin. Record dominant and subordinate lineages, abundance by stratum, suitability, exclusions and uncertainty at fixed footprints. Revisit in reverse order and change display resolution. The sampled individuals must match. Compare a second planet with the same regional climate and a different pool. Changing one world's pool must leave the other's identities intact.

## A first hydraulic and mechanical envelope

For each proposed tall form, evaluate a range of heights and branch layouts under the same environmental sample. Use an explicit set of model assumptions and bounds. These estimates screen plausible forms and do not predict evolution.

- Require available water potential difference in Pa to cover both lifting and flow losses. Estimate demand as `liquid density × effective gravity × vertical rise + flow × hydraulic resistance`. Use kg/m³, m/s², m, m³/s and Pa·s/m³ respectively. Use a consistent potential convention so gravity is counted once. Resistance depends on path length and conduit properties. Include a hydraulic safety margin. [Koch et al.](https://www.nature.com/articles/nature02417) give a terrestrial comparison for coast redwoods.
- Estimate crown load with [aerodynamic drag](https://www.nasa.gov/aeronautics/aeronautics-stem/bga/drag-equation/), `0.5 × gas density × relative wind speed² × drag coefficient × projected area`. Sum bending moments using each load's lever arm. Compare with the stem and anchorage limits. Keep steady wind and design gusts distinct.
- Lower gravity reduces the lift term. Higher pressure alone provides no automatic height bonus. Use the resolved gas density, moisture and temperature. At equal wind speed and shape, denser gas increases drag. Compare a thick stem with short limbs against a broad crown. Report which constraint binds, or what data is missing.

Allow development to change branching onset, internode length, crown width and leaf distribution. Compare a sequoia-like crown with a tall pole that branches late, inspired by [Carboniferous lycopsids](https://nmgs.nmt.edu/publications/guidebooks/downloads/60/60_p0235_p0242.pdf). A change of life stage at a later epoch preserves individual identity. A change in viewing distance preserves both identity and stage.

## Ground contributions and controls

A clump can supply actual blade locations. A stand can contribute a litter distribution. Separate living shoots from dead cover. Use bounded source contributions and stable site identities across adjacent tiles. Apply clearing masks and reconcile overlaps once. The same rendering interface can consume a distribution of gravel from an independent geological provider. Ice blocks, chips and grains must work with Life entirely absent.

Ray selects representation by projected error and budget. The physical sample remains queryable when geometry is aggregated. Preserve solid contact and local ray interactions independently of the visible representation. See [surface detail acceptance](https://github.com/splativerse/splativerse/issues/40).

First compare a generated coast with the same site explicitly sterile. Then substitute a habitat frame without Bodies, remove Life entirely from an icy scene and compare with a mineral surface. Repeat a walk through a clearing, change the lens and drop a light. Compare the provider evidence, applied inputs, shadows, visible detail and loading cost.
