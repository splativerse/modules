# Botanist prairie sample

Run `cargo test --locked -p botanist` from the workspace.

## Repeat established grass

Use `prairie::GrassRepeats` through `splat_provider::Provider`. Supply the
stable owner seed, square side in metres, density in [0, 1] and established
grass founders with unique IDs, positions, shoot reach and water index.
Both input and output positions are relative to the square centre.
Each repeat references a founder and rotates its geometry in radians.
Resolve substrate, rock clearance, neighbouring roots and shade before
rendering. A root near the edge can occupy space in an adjacent square.

The provider ports [grassPatch](https://github.com/splativerse/studies/blob/aa54ea8/plantae/src/prairie.js)
at full density and the shuffled prefix from [populate](https://github.com/splativerse/studies/blob/aa54ea8/botanist/src/space.js).
The grid adapts to mean squared reach and caps at 28 × 28 cells.
Repeat IDs use the owner, grid size and cell before shuffling. Density
only changes how many trials return. Each trial exposes the draw and
water and openness threshold that it passed at full density. Failed
draws are omitted. Founder ID order breaks distance ties. The two study
random streams fold 64-bit seeds to 32 bits, so distinct owners can
draw the same pattern.

In Node at seed 1729 on a 2 m square, pass founders
`(x, z, reach, water)` of `(-0.45, 0.2, 0.28, 0.3)` and
`(0.55, -0.2, 1.25, 0.65)` in that order, with clear substrate and
zero exclusion radii. Study grass densities 0, 50, 100 and 150 gave
0, 26, 53 and 79 trials. The Rust test checks the same prefixes,
founder counts and last transforms at each nonzero density.

A wider comparison held these founders fixed at seeds 0, 1, 1729, 65432
and 4294967295. Square sides were 0.25, 1, 2 and 12 m and study
densities were 1, 50, 75, 100 and 150. All 9,020 returned positions,
rotations and founder indices matched in order. This check isolates the
trial sequence. Some founders lie outside the smaller squares.

## Reproduce the isolated pilot

The caller supplies the resolved water index, density, two basal radii
and circular obstacles. Read each decision's draw and probability first.
A viable candidate still needs room inside the square and clearance
from every obstacle and earlier admitted base. The refusal includes the
blocking disk or plant ID when applicable.

| Study rule | Pilot comparison |
| --- | --- |
| [Base protection](https://github.com/splativerse/studies/blob/aa54ea8/botanist/src/space.js) | In Node, `compatible` rejected 2 cm and 3 cm disks at 4 and 5 cm separation and accepted 6 cm. Rust checks those exact outcomes and verifies accepted neighbours independently. |
| [Grass colonies](https://github.com/splativerse/studies/blob/aa54ea8/plantae/src/prairie.js) | Keep jittered cells, nearest-source selection with fuzzy margins and the water and openness response. Use four virtual clump centres, one carrying flowers. No physical parent plant is implied. |
| [Increasing density](https://github.com/splativerse/studies/blob/aa54ea8/botanist/test/space.test.js) | The first 32 of 64 attempts match the half-density run exactly. Zero density produces no trials. Zero water rejects all trials. |

These rules were absent from the earlier 6e16e25 study files. The pilot
fixes an 8 × 8 grid and keys draws by cell and channel with SplitMix64 to
preserve candidate identity across density and obstacle changes. Counts
and positions can differ from the study's variable grid and shuffle.
The caller owns substrate eligibility. Canopy shade, competition between
crowns and recruitment across neighbouring squares remain open.

## Mature grass cover

Run the [developer sample](../provider-dev/README.md) from the modules workspace.

```sh
cargo run --locked -q -p botanist --example botanist -- sample botanist.sward 42
```

The optional [sward profile](../patch/sward.json) uses the measured water
index and the ground and canopy fractions from Life. Revision 1 treats
established grasses as perennials. On open ground, each prospective site
has three opportunities for colonisation. Under a closed canopy there is
one. The water response tends toward saturation in open ground and
retains the reference moisture input in closed shade. The 0.03 response
scale and the number of opportunities are visual modelling assumptions.
They have no calibration to a particular species or climate.

The resulting density selects a prefix of the same root proposals. Vigour
controls the reference growth envelope and establishment. No moisture
or no living cover gives zero trials. The host checks for liquid and
growth before asking for plants. Contact, canopy shade and authored gaps
still apply to the proposed roots. The original layers profile remains
available for comparison.

## Regional competition

Use the development CLI to sample one community independently of the renderer.

```sh
cargo run --locked -q -p botanist --example botanist -- sample botanist.community 42
```

The opt-in [community profile](../patch/community.json) uses an established
biosphere, fraction of the orbit with liquid water, seasonal light in W/m²,
soil fill and rooting support. These are illustrative responses for a
water-based meadow. Light saturates at 80 W/m². Woody recruitment ramps
from 0.10 to 0.45 soil fill. Grass competes for open ground before the
provider converts woody cover into root counts. A narrow visual crown
cannot increase recruitment. A sterile body, a frozen season or zero
support admits no plants. Missing active-site inputs remain unknown.

Revision 3 uses the liquid-season mean at ground elevation from
`bodies.land-temperature`. Read `inputs.temperature_k` and `cover.crown_mix`
in the community result. The weights apply only after a woody root survives.
They are illustrative and smooth between these points.

| Mean | Narrow conifer form | Rounded | Spreading |
| --- | ---: | ---: | ---: |
| 278 K or cooler | 84% | 16% | 0% |
| 289.5 K | 24% | 52% | 24% |
| 301 K or warmer | 4% | 12% | 84% |

The generated spreading palette currently represents warm lineages.
Their share rises smoothly from zero at 283.75 K to the original curve
at 289.5 K. Rounded crowns receive the difference. This is a coarse
climate estimate pending individual lineage suitability and frost inputs.

A separate draw keyed by root ID selects the habit. Each habit has two
lineages and three shared variants per lineage. The same draw applies to
full and canopy-only pages. Temperature changes the mix without changing
root budgets. The shapes stand in for growth habits, with no species
classification implied.

The older population profiles use `botanist.pool` revision 2. Its two
coolest lineages carry the spire habit and its warmest two carry spreading
crowns. The established suitability calculation weighs each lineage against
the site. IDs and thermal optima are stable, but the reassigned forms can
change trunk spacing. An authored pool keeps its declared forms.

The worker samples a nominal 16 m cell. Twelve woody and 128 clump slots
have stable IDs and jittered positions. Grass yields to nearby woody bases.
The canopy-only sample uses the same first twelve draws. The detailed
window consumes the same cover model, then runs the bounded Plantae,
Botanist and Lithos placement tests at metre scale. Regional clumps are
proxies for the stand. They do not yet summarize the individual IDs or
shadows in the detail window. A second placement pass on the same ground
can still show through at the transition.
