# Sample a native provider

Each participating crate owns a Cargo example with its name. It calls the
same typed [Provider](../provider/README.md) used by native callers.
Run from the modules workspace with stable Rust. No renderer, JavaScript
installation or graph profile is required.

```sh
cargo run --locked -q -p plantae --example plantae -- list
cargo run --locked -q -p plantae --example plantae -- sample plantae.grass 1729 \
  '{"form":"Buffalograss","moisture":0.5}'
cargo run --locked -q -p materia --example materia -- sample materia.tiles 263056
```

| Example | Available samples | What to inspect |
| --- | --- | --- |
| [life](../life/README.md) | `life.occurrence` | World scenario and draw |
| [plantae](../plantae/README.md) | `plantae.prototype`, `plantae.foliage`, `plantae.meadow`, `plantae.tallgrass`, `plantae.grass` | Growth, foliage, protected bases and crown dimensions |
| [botanist](../botanist/README.md) | `botanist.pool`, `botanist.community`, `botanist.cover`, `botanist.sward`, `botanist.trials`, `botanist.understory`, `botanist.grass_repeats` | Local abundance, establishment draws, founder IDs and placements |
| [lithos](../lithos/README.md) | `lithos.trials`, `lithos.river-bed` | Stone candidates, clast sizes and refusals |
| [materia](../materia/README.md) | `materia.wetting`, `materia.tiles` | Finish response and shared UV coordinates and weights |

Use `plantae.tallgrass` for the tall meadow dimensions. The
`botanist.understory` example returns short grass trials before the ground
window resolves canopy shade and competing roots. It does not generate shrubs.

## Replay a sample

`list` emits a JSON array. Each item includes a name, rule revision and
example input. `sample NAME SEED [JSON|-]` uses that example by default.
Supply a complete JSON object inline or use `-` for standard input.
The command writes a single JSON result with `name`, `revision`, `seed`,
`input` and `output`. Invalid samples exit with code 2 and write a JSON
error to standard error. The rule revision identifies the generator.
Record the checkout revision too when comparing builds.

Build all commands once for repeated use. This example uses jq to
extract the input from a saved result.

```sh
cargo build --locked --workspace --examples
target/debug/examples/lithos sample lithos.river-bed 42 > bed.json
jq '.input' bed.json | target/debug/examples/lithos sample lithos.river-bed 42 -
python3 provider-dev/check.py
```

Pass an unsigned decimal 64-bit seed. The tile sampler requires a
32-bit tile seed. Seeds in results are decimal strings. Integer values
above JavaScript's safe range also travel as strings. Founder IDs accept
either representation. Keep them lossless through replay.

## Compare with Studies

For an instanced GLB, inspection PNG and raw blade and pose buffers,
[export a seed-head stand](../plantae/README.md#export-a-seed-head-stand).
The provider smoke check compares three densities and validates the
exported geometry counts and binary layouts.

For the [Studies CLI](https://github.com/splativerse/studies/tree/572616e/cli),
run the following from its checkout with Three.js available to Plantae.
Compare `scale.reachM` against `output.reach_m` in the first grass
example above. Both gave 0.09533301944438881 m at seed 1729. In this
loam control, wetness 27.5 resolves to a water index of 0.5.

```sh
node cli/study.mjs plantae --preset "Prairie grass" --seed 1729 \
  --set mode=Solo --set extension=Runner --set stature=0.16 \
  --set habit=15 --set spread=89 --set blade=13 --set wetness=27.5 \
  --json solo.json --preview solo.png
```

Match the model, units and site as well as the seed. A geometry envelope
cannot establish agreement in blade shape or colour. The tile command
samples coordinates and weights. Baking maps is a separate step. Use
[ground windows](../patch/README.md#query-a-ground-window) to check graph
selection and occupancy.

## Add a generator

1. Implement `Provider` in the owning crate. Derive Serde deserialization
   for the input and serialization for the output. Reject unknown fields.
2. Add `splat-provider-dev = { path = "../provider-dev" }` under
   `[dev-dependencies]`. Register a small, valid fixture in the crate's
   example, following [Materia](../materia/examples/materia.rs).
3. For a new crate, add its command name to [check.py](check.py). Build
   the examples and rerun the replay check. Include domain tests for the
   generator itself. Keep fixtures and argument parsing in the example
   so normal consumers only link the generator and its dependencies.
