# Native provider contract

Each Rust generator implements [Provider](src/lib.rs) with a stable name,
a rule revision, typed input and an owned result. The host supplies an
owner seed and resolved observations. One dependency-free crate carries
the interface. The shared graph contract remains in Latentverse.

| Part | Responsibility |
| --- | --- |
| Graph adapter | Declare selectors, required observations, units and supported footprints. Resolve a site at a specified epoch. Preserve missing, unsupported, unknown and inapplicable states separately from measured zero. |
| Provider | Validate the supplied domain and return deterministic results in the specified frame and units. Return `Invalid` for out-of-range inputs. Record changes to generation rules under a new revision. |
| Placement resolver | Compare eligible footprints in a common frame with a bounded neighbour search. Preserve identity and give a reason for each refusal. |
| Client | Select display resources, level of detail and drawing budgets. Preserve world decisions even when an object is omitted. |

A host can supply virtual inputs to reproduce a study. The application
supplies registered observations. Keep fixture coordinates, UI controls,
paths and renderer state out of the generation function. An owner key
includes the stable body and address for spatial generators. Never seed
from a camera position, traversal index, display budget or page arrival.
The key is a stream input. Object IDs also retain their owner and local
identity. A profile can select the same provider with different inputs.

See [the provider development guide](../provider-dev/README.md) for sample commands, input fixtures and replay checks.

## First ports

| Study | Native generator or utility | Current use |
| --- | --- | --- |
| [Lithos](../lithos/README.md) | Fragment trials and a separate mixed river bed | The ground query uses granite trials. The bed tests size sorting, wear and early rejection. |
| [Plantae](../plantae/README.md) | Meadow and nine mature grass envelopes | The ground query uses the meadow envelope. The grass forms have separate study comparisons. |
| [Botanist](../botanist/README.md) | Root trials and founder-based grass repeats | The ground query resolves trial contacts. The repeat generator tests density and ancestry. |
| [Materials](../materia/README.md) | Wetting and a reusable world sampler | The pilot uses wetting. The sampler checks aligned channels on a synthetic signal. |

Run `cargo test --locked --workspace` here or from the repository root.
Only the [registered query](../patch/README.md#query-a-ground-window)
exercises graph selection and the host bridge. Passing a library comparison
does not establish that the viewer consumes that output.
