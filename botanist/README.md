# Botanist prairie sample

Run `cargo test --locked -p botanist` from the workspace. The caller supplies
the resolved water index, density, two basal radii and circular obstacles.
Read each decision's draw and probability first. A viable candidate still
needs room inside the square and clearance from every obstacle and earlier
admitted base. The refusal includes the blocking disk or plant ID when
applicable.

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
