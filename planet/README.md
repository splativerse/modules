# Planet terrain

The Rust `planet` provider resolves a per-body plate survey, erosion and
gorge cuts. It samples the resulting field twice. The weather boundary
uses the broad surface. Terrain pages add local relief.
Elevations are signed metres above the liquid datum.
Coordinates use +Y north, +Z at longitude zero and +X east.

This version supports mixed land and water on solid plate worlds. It
implements the controls in [Recipe](src/lib.rs). Other geology is separate work.

## Generated relief

Body-derived recipes select `reliefModel: "geologic-v1"` and `detailPct: 0`.
Inspect `observation.landforms` for the continuous Geologist layers
(`upliftM`, `orogenM`, `subsidenceM`, `fillM`, `marginM`, `looseM`), depth
below the drainage spill, and three dimensionless weights. The [weights](src/landforms.rs)
are procedural estimates. The sediment weight reduces the amplitude,
the ridge weight folds the noise toward sharp crests and the smooth floor
weight suppresses displacement entirely at one. Filled floors can stay
level at high elevation. These quantities describe landforms and cannot
identify evaporites or prove that a surface is salt.

Eight rotated, warped bands in body coordinates span pitches of 480 m
down to about 1.9 m. A footprint filters the observation. Shared mesh
vertices always use the same full field. The new model preserves the
surveyed land/water sign at each sample and leaves submerged ground alone.
Its suffix in the terrain ID separates cached heights from older offers.

Recipes without `reliefModel` retain the earlier elevation-scaled detail
at low `detailPct`. Positive `detailPct` selects the optional sampled
relief, which can shift the shore. Combining it with `geologic-v1` is invalid.

## Reproduce the Mixed coast comparison

Use Node.js with the [Studies checkout](https://github.com/splativerse/studies/tree/e282acb91f6776d5a86b5d99fc41ed8848dd174c)
at revision `e282acb` and its Planet dependencies installed. Set
`STUDIES` to that checkout. From the modules root run

```sh
root=$(mktemp -d)
export PLANET_REFERENCE="$root/reference"
node planet/tests/reference.mjs "$STUDIES" "$PLANET_REFERENCE"
export PLANET_FIELDS="$root/fields" ATMOS_REFERENCE="$root/air"
node planet/tests/fields.mjs "$STUDIES" "$PLANET_REFERENCE" "$PLANET_FIELDS"
node atmos/tests/flow.mjs "$STUDIES" "$ATMOS_REFERENCE"
cargo test --release --locked -p planet -p atmos -- --include-ignored --nocapture
```

The comparison generator checks the revision and reads the interactive
`labPreset` recipe. It writes reference observations, drainage arrays,
the dry and wet mask and eight independent signed-height pages. It also
extracts a 1024 × 1024 signed little-endian height sample at 5 cm per unit
from the published prediction. Only the latter is an input to the Rust
generator. The provider removes the broad relief, blends the edges and
uses three residual textures across four physical scales. No neural
weights or JavaScript runtime are needed by the provider. A zero-detail
recipe runs without this sample. Missing detail data for a nonzero
request raises an error.

Regenerate older reference data to include the six Geologist layers and
dry substrate weights. The comparison calls the Studies surface sampler
at each unfiltered plate site with water overlays disabled. Material
weights use the sampled height after relief. The broad classification
still governs the relief itself. See the [ground window](../patch/README.md#trace-substrate-into-the-ground-window).
The tests compare every drainage receiver on six 192 × 192 faces and
every broad boundary sample on a 128 × 65 grid. Point and tile heights
allow 0.1 mm error against Studies. Neighbouring Rust edges and
regenerated pages must agree exactly. The test drops the survey and
requests the pages in reverse order.

## Inspect the graph observation

Use a Bodies build with the optional patch providers. Life is optional.
Run from the modules root with the same reference directory.

```sh
python3 build.py --latentverse ../latentverse --with-patch
bin=build/bare-patch/bodies/bin
python3 bodies/sample/planet_test.py "$bin/sample" "$PLANET_REFERENCE"
```

[The sampler check](../bodies/sample/planet_test.py) supplies a stated
one-Earth-radius body. It selects `sample --with=planet`, passing
`SPLATIVERSE_PLANET_PROFILE` as JSON containing a body ID and a typed
recipe. `SPLATIVERSE_PLANET_RELIEF` selects the local sample file. Keep
the asset immutable for the life of a worker. Each process caches one
survey. The terrain ID includes the graph owner, provider revision,
physical recipe and digest of the selected relief input.

Query `planet.surface` for signed elevation. Its `patch` record carries
the plate, bedrock, erosion, gorge incision, local wet state and terrain
ID. The sample diameter filters the relief bands. The sampler reports
an incompatible radius separately from a different host or an
unresolved radial direction. The standalone provider can return a 65 × 65
page for levels 0 through 16. Observing the field in the sampler does
not yet establish that a renderer consumed those pages.

## Deliver signed heights to Ray

The native Patch build installs the height library alongside Looks.
For a standalone library use `cargo build --locked --release -p planet-height`.
Use Looks built with the patch providers and a Ray advertising
`planet height-source-v1`. In the same environment as the sampling
check set `SPLATIVERSE_HEIGHT_PROVIDER` to the absolute path of the
trusted library (on Linux, `target/release/libplanet_height.so` for the
standalone build). The application launcher reads `bodyTools.heightProvider`
from the trusted installation unless the environment sets the path.
Use a host whose radius and sea fraction match the recipe. Leave
`SPLATIVERSE_PLANET_PROFILE` unset for ordinary sessions.

Looks asks the graph for the selected body's `planet.surface` record and
publishes the owner, revision, recipe and terrain identity as `planet.height`.
The camera address binds the SHA-256 of those bytes. The native sampler
reconstructs and checks the identity, including the relief digest, before
sharing a read-only survey across Ray's tile jobs. There is no per-vertex
process launch or JSON decoding. The executable path comes from the host.

Ray requests unit directions for its own tile layouts. The sampler gives
the same final elevation at each coincident point, independent of LOD.
At the coast, the finished surface preserves negative bed heights and
applies the Studies 1 cm minimum on dry ground. Compare point probes with
`probes.json` from the reference generator. Use `reference.json` for raw
plate observations and the original footprint filters.

The Looks binding supports partial water coasts. An explicit radius
requires layered weather and Ray's `height-source-radius-v1`. A regional
worker can place vegetation and minerals on that sphere when Ray also
advertises `height-source-stream-v1`. Both the scatter manifest and worker
input carry the SHA-256 of `planet.height`. The worker verifies it and
the radius on each exact page and canopy survey before using Ray's
sampled ground. Streams from the original plate survey cannot be reused.
An explicit recipe without forcing leaves weather and waves to Ray. The hash in
`whereami` identifies the loaded snapshot. With `RAY_LOG_LAND=1`,
`terrain.heightPages` reports resident grids beneath the observer,
their selection state and their surface hashes after inundation.

## Planet-driven weather

### Generated bodies

From the Modules checkout, build the native providers and select the
installation. No individual body, land seed or weather seed is required
in the environment.

```sh
python3 build.py --latentverse ../latentverse --with-patch
export SPLATIVERSE_INSTALLATIONS="$PWD/build/bare-patch/graphs.json"
unset SPLATIVERSE_PLANET_PROFILE SPLATIVERSE_PLANET_RELIEF SPLATIVERSE_HEIGHT_PROVIDER
bin=build/bare-patch/bodies/bin
"$bin/system" 704 --with climate | "$bin/sample" --with=planet p2 0 0 1 0 0 p2
../splativerse/splat 704 --no-session --browse
```

In the session use `clock set 0; at p2; go p2 7.7 45`. Check
`whereami` for the physical radius, signed terrain and weather grid.
The inspector resolves each requested body. Looks uses this route for
partial liquid water coasts with the library and a compatible renderer.
Repeat in a new session with `state p2.cloud 0` before visiting.
The body forcing carries `clear: true`. Both layers and the local inset
lose their optical weight. The weather revision gains `/clear-v1`.
Terrain, winds, water energy and ice retain the original values. An
unknown cloud fraction does not assert zero.

If the native observation is unavailable, check `weatherFallback` and
the scene notices. A capable renderer shows a clear preview for
unsupported air or water and preserves a vacuum when air is absent.
An older renderer or missing installation can still select legacy weather.
Build with `--with-life --with-patch` and select `build/live-patch/graphs.json`
to test the regional population with `--with biosphere`. For close-up
detail set `SPLATIVERSE_SURFACE_PROFILE=community-v3` and use a Ray with
`height-source-detail-v1` and `scatter-detail-v1`. The [ground window](../patch/README.md)
uses the radius and digest of the same survey as weather. Leave the variable
unset for the regional population alone. A placement build without a matching
worker or renderer capability reports a weather fallback.
To request a survey explicitly without placement, set
`SPLATIVERSE_PLANET_PROFILE='{"body":"p2","forcing":"body"}'` in
the launcher environment. An unavailable explicit selection fails.

Repeat with seed 17305. Use the same installation for both commands.
Inspect `planet.conditions.patch.bodyClimate`, `forcing`, `reads` and
`revision`. The host supplies the target ID. Planet derives independent
terrain seeds from its graph identity, rounds the radius to metres and
sea coverage to a whole percent and generates plates without a learned
relief file. The host can still specify a matching recipe. Ray accepts
radii of 100,000 to 20,000,000 m. A missing capability or mismatched
snapshot fails the binding.

The coupled model currently applies to settled liquid water coasts
with air. Atmos converts pressure from bar to hPa and warmth from K to
°C. Gravity must be 1–30 m/s², pressure 300–2,000 hPa and temperature
−5 to 38 °C. Humidity starts at an assumed 80 percent. The square root
of equatorial speed relative to Earth sets bounded band and vortex
scales. Tilt above 90° reverses jet and spin signs. These are model
assumptions. The epoch starts at tick zero and each step is three hours.
No separate reference fixture supplies winds or geography.

For a generated body the resolved forcing carries
`"reservoir":"airTemperature"`. Atmos integrates up to 24 hours of
near-surface temperature from six-hour history samples and the requested
instant. At tick zero it uses the instantaneous value. Hydros estimates
open water above +1 °C and complete cover below −1 °C with a smooth
transition. It interpolates the prescribed cold and warm water transfer
values by temperature. Ice reduces evaporation and moisture supply and
limits currents, local wind sea and incoming swell. This is a bounded
approximation with no stored ice mass, salinity or seasonal heat budget.

Read `observation.water.iceFraction`, `temperatureK`, `supply` and
`hsM` on a wet sample. Supply is a unitless moisture contribution.
Atmos uses upwind moisture in the cloud calculation. Looks requires
`weather-sea-ice-v1` and supplies the same diffuse reflectance as its
solid water scenes. Ray receives the ice area and the wet area separately.
At seed 704 on p2, sample longitude 84.375° E at latitudes 22.5°,
28.125° and 33.75° N at tick zero to see open, partial and complete
cover. The entire sea on p4 is solid. It stays outside this water and air
model.

The inspector distinguishes unsupported dry surfaces, frozen seas and
other condensates from inapplicable gas envelopes and lost atmospheres.
Missing observations retain their reason. Run the `looks-body-weather`
CTest to compare both generated worlds, seek forward 1,000,001 ticks
and return, and exercise the unavailable cases.

### Explicit control

Add this example `forcing` field to the selected body's profile. These
values reproduce Mixed coast side B in the regression comparison.

```json
{
  "forcing": {
    "epochTick": 64,
    "probeId": 152,
    "climate": {
      "seed": 1729, "gravity": 9.81, "pressureHpa": 1000,
      "temperatureC": 21, "humidity": 74, "eddies": 14,
      "projectionPct": 7, "jet": 1, "bands": 1, "spin": 1
    }
  }
}
```

The observation uses `epochTick + floor(seconds / 10800)`. Use nonnegative
ticks through 2147483647 for the current Ray reader. The provider accepts
the full unsigned 32-bit range. The optional probe ID defaults to zero and
labels a sample independently of the camera and weather identity. Omit
`forcing` for a terrain-only profile. The retired string selection and
missing climate fields are rejected.

The signed terrain supplies radius, elevation and wet fraction.
[Atmos](../atmos/src/flow.rs) takes the seed, gravity in m/s², launch
pressure in hPa, air temperature in °C, relative humidity in percent,
storm count, projection percentage, signed jet and spin multipliers and
band frequency. It solves broad currents with overlapping time windows
and a spherical spectral projection. [Hydros](../hydros/src/lib.rs)
uses wind history to supply currents, surface moisture, swell and local
waves. [Atmos columns](../atmos/src/column.rs) then resolve cloud type,
altitude and optical depth. Both crates consume the same
[spherical field contract](../weather-grid/src/lib.rs).

`planet.conditions` identifies the terrain, climate and absolute tick.
Looks delivers the same observation via `planet weather-grid-v2`, with a
finer inset at the requested site. Its unsigned 32-bit `seed` is the
climate seed reported by the inspector. It stays fixed across locations
and ticks so Ray can reproduce local cloud and wave variations.
The worker caches one snapshot.
Reconstruction is independent of playback history. No wind input files or
Studies installation are used during playback.

The explicit control defaults to `"reservoir":"prescribed"` for the
Studies thermal bands. Select `"reservoir":"airTemperature"` to use
the temperature model instead. The selection is part of the cache key
and weather revision. The terrain does not depend on this choice.
Alternate condensates and gas giants still need separate validation.
The lower water column includes fractional cover, base, depth, optical
depth, relative condensate centroid, free rise and outflow spread. The
centroid is the first vertical moment of the same condensate path used
for extinction. The Studies controls check spread against each cloudy
site's outflow recipe. Clear columns carry no lower layer.

The upper field independently supplies coverage and wind. Studies
provides no optical path or physical bounds for the veil. Atmos models
it as wind-aligned ice with an estimated base above the inversion and
near the −38 °C level, capped at 18 km. Loft interpolates thickness
from 450 to 1,550 m and ice path from 5 to 17 g/m². Extinction assumes
30 µm effective ice radius. These are water-world model choices.
Ray projects both layers into Gaussians, selects detail and lights
them. The graph never supplies a baked shadow or a camera-dependent
choice of model.
