# Life

Life answers whether a world has an established biosphere. The Rust
`life.occurrence` provider and the `life_occurrence` graph adapter run
independently of plant generation. See [Botanist](../botanist/native/README.md)
for local populations and [Plantae](../plantae/README.md) for plant shapes.

From this directory run the isolated check with a sibling Latentverse checkout.

```sh
cmake -S . -B build -DLATENTVERSE="$PWD/../../latentverse"
cmake --build build
ctest --test-dir build --output-on-failure
```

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

Use `biosphere=established` or `biosphere=sterile` in a bounded graph query. A fraction of zero provides a sterile control under the same climate and identity. Pass an unresolved value to a site as `botanist::Occupancy::Unknown`. Even on an established world, local cover may be zero. Retain the host's canonical bindings, scenario settings and occurrence revision with a discovery.

The [headless fixture](tests/occurrence.cpp) queries 128 equally eligible worlds, compares the two endpoint controls, renames the graph entries and repeats the query. Run `build/occurrence_test` to see the resulting count.
