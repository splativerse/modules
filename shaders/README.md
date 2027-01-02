# Compute shaders in the graph

Use a [Studies checkout](https://github.com/splativerse/studies/blob/main/vulkan/ENGINE.md)
with the native compute paths, `glslc` and `spirv-val`. Add the Studies
path to the [ordinary module build](../README.md). The shader option
includes the Rust patch adapter. It leaves the default installation alone.

```sh
python3 build.py --latentverse ../latentverse --with-life --studies ../studies
out=build/live-patch-shaders
bin=$out/bodies/bin
"$bin/splat-shaders" list
"$bin/sample" --with=shaders --schema
"$bin/sample" --with=shader-plantae --with=shader-botanist --schema
"$bin/sample" --with=shader-planet --schema
SPLATIVERSE_INSTALLATIONS="$PWD/$out/graphs.json" ../splativerse/splat module verify --all --profile shaders/profile.json
SPLATIVERSE_INSTALLATIONS="$PWD/$out/graphs.json" ../splativerse/splat module capabilities plantae.compute --profile "$PWD/shaders/profile.json"
python3 shaders/check.py "$bin/sample" "$bin/splat-shaders"
```

The Rust package embeds compiled SPIR-V. The graph can register the
capabilities without a GPU or access to the checkout. A provider such as
`plantae.compute` advertises its input contract, kernel family, output and
one form per stage with its Vulkan target and binary SHA-256. The four
astronomical and planetary field producers share the same binary. The
selection includes Sonus and excludes animal generation. Preview raster
shaders remain in Studies. Rebuild both `sample` and `looks` after changing
the shader sources. Earlier checkouts without `vulkan/planet.comp` can
still build the original ten providers. Use current Studies for the
single Planet Lab selector and the [catalogue check](STUDIES.md).

Use `splat-shaders export NEW_DIRECTORY` to obtain the exact programs and
manifest. To dispatch a sample per provider, prepare trusted local fixtures
and the native Vulkan runner in the **same** Studies checkout using
`make -C vulkan engine` and `node vulkan/engine.mjs` there. Regenerate
fixtures after switching revisions. The dispatch check requires NumPy.
It verifies the exported programs against the sampler and uses the Studies
runner to compare buffers with reference values. It also checks the shared
stand's blade, head and pose counts.

```sh
python3 shaders/check.py "$bin/sample" "$bin/splat-shaders" --studies ../studies
python3 shaders/check.py "$bin/sample" "$bin/splat-shaders" --dispatch ../studies
```

The registration check compares each owner alone and every pair in both
orders against the full pack. It checks the default selection, duplicate
entries, unknown selectors and conflicts between individual and bulk
selection. Invalid requests must fail before emitting a schema.
The named CLI query shows declared forms. A compute offer alone has no
observation fixture.

Both reference modes check the landing page, CLI and Vulkan module names, fixture
owners and kernels, graph forms and stage digests before any dispatch.
Compile both sides with the same `glslc`. A null `dispatch` means the
check only inspected registration and assets. A measured result describes
execution by the standalone runner. Neither mode starts Ray.

## Inspect a running worker

Use Ray with [surface selection diagnostics](https://github.com/splativerse/ray/blob/main/docs/spatial-controls.md#replay-a-focused-placement-request).
With the build above, launch a fresh habitat. The surface profile records
the shader selector and the worker returns the actual registered names in
`terrain.surfaceStream.detail.registeredCompute`. Existing saved resources
keep their original selectors. This test checks the graph and existing mesh
delivery. Registration alone does not dispatch the compute stages in Ray.

```sh
SPLATIVERSE_INSTALLATIONS="$PWD/$out/graphs.json" SPLATIVERSE_SURFACE_SHADERS=1 RAY_SURFACE_SELECTION=2 ../splativerse/splat 5158 --with biosphere
```

Visit the prairie on p3. Save a `whereami` JSON result after the page
settles and copy `surface.json` beside the reported scene before exiting.
Run the replay with the matching build.

```sh
python3 bodies/looks/placement_log.py camera.json surface.json --worker "$bin/looks" --log placements.jsonl
```

The log joins only when the home, model table, record digest, counts and
frame agree. Use `--id ID` for an individual lookup. A worker budget
omission happens before Ray sees a placement. Ray then checks surface
support, authored clearings and its own per-layer budget. No primary
submission can be normal for an off-camera object. Ray tree membership
is independent, and neither proves visible pixels. An unknown ID needs
a provider query at the owning site. An earlier ecological rejection
cannot be inferred from a missing record.

### Distinguish a changed answer from an intentional clearing

With Latentverse's SampleAudit, replay also returns a bounded `traversal`
summary. `cacheHits` reuse answers. `repeated` counts fresh evaluations of
the same provider at the same target, space, time, footprint and graph
revision during this request. `changed` counts differences in the public
answer or metadata. Inspect `examples` for before and after values. A change
is diagnostic and leaves the result in use. Check `untracked` before drawing
conclusions about coverage. Older workers may report a null summary.

To measure one geographic reservation, replay a second time with only the
named scene's ground radius removed from a temporary resource.

```sh
python3 bodies/looks/placement_log.py camera.json surface.json --worker "$bin/looks" --without survey-marker --log effects.jsonl
```

Effects describe adding that reservation to the comparison page. They include
neighbour competition and budget refill. A removed ID need not have its
centre inside the radius. A budget shift means the same ID survived on both
pages and was supplied to Ray on only one. Scene-local clear boxes are
applied later by Ray and appear as `authored-clearing` in an ordinary replay.
They have no geographic radius to remove.
