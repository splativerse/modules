# Plantae meadow sample

Run `cargo test --locked -p plantae` from the workspace. The two growth
envelopes report local shoot tips and the ground reserved at each root.
The flower tip uses horizontal x and y followed by height in metres.

## Reproduce the growth check

The [earlier study](https://github.com/splativerse/studies/tree/6e16e25/plantae)
and [expanded study](https://github.com/splativerse/studies/tree/aa54ea8/plantae)
returned the same primary shoot heights and bloom size in the following
Node runs with Three.js 0.180.0.

- In `src/model.js`, merge `defaults` with the first recipe in each of
  `Prairie grass` and `Meadow blooms`. To isolate a tall single stem set
  the flower's stature to 1.5 m, habit to 86, forks to 0 and temp to 23 °C.
- Call `src/grow.js`'s `grow` at seed 1729 with wetness 0, 27.5 and 55.
  Loam yields water indices 0, 0.5 and 1. Compare the highest primary
  axis endpoint and the flower's terminal organ size within 1e-12 m.
  At full water the respective grass and flower tips reach 0.9931 and
  1.3851 m. The test also checks the horizontal flower tip coordinates.
- Compare the expanded study's `botanist/src/space.js` basal radii from
  `footprint` at a 0.25 m step. The sample supplies these with the growth
  envelope so a placement provider can consume them independently.

The port preserves the 32-bit growth and reproductive streams. Folding
the upper seed word extends the input range but allows collisions. Water
is the sole environmental control. Other climates, growth stages,
branching, blade and petal geometry, colour and motion remain open.
