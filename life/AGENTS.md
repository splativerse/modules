# Working on Life

Start with
[the community provider](README.md). Keep independently selectable providers
for living entities and their local requirements.

- For the Plantae port, start with [the reconstruction guide](plantae/README.md). Check the reference recipes and attachment identities before mesh or splat comparisons. Keep the optional JavaScript capture outside the production build. Review any change to the reference data independently of the implementation under test.
- Query site conditions in the supplied frame at a stated time and
  footprint. Preserve unknown values. A habitat and a planet can supply
  the same requirements through different modules.
- When moving vegetation, compare the same seed and location before and
  after. Check distribution, scale, silhouettes, shadows and local tracing
  cost. Keep presentation and camera controls with the clients.
- Use the shared [programming guide](https://github.com/splativerse/splativerse/blob/main/programs/README.md)
  for repeatable clips and diagnostic design. Document each runnable
  module, its requirements and focused checks when it lands.
- Build with `cmake -S . -B build && cmake --build build`, then run
  `ctest --test-dir build --output-on-failure`. Keep the habitat test
  independent of Bodies, the renderer and the application. Use
  `build/life_probe --schema` to inspect registered providers.
- Preserve world identity across map and camera changes. Changing generated
  traits or the pool key requires a generation revision and updated fixtures.
- Keep `life_occurrence` opt-in and independent from site composition. Check
  that the host declares the required world properties and parent edge.
  Change `occurrenceRevision` when the draw or decision rule changes and
  revisit the bounded search fixture in `tests/occurrence.cpp`.
- Keep growth scenarios explicit. Test form and trial changes with the
  same community under altered gravity, hydraulic budget and gusts.
  Preserve per-trial margins, failed stages and unavailable evidence.
  Run the stages test alongside growth and community.
- Keep placement in local metric cells. Test reordered lineages and lower
  limits in both layers. Preserve IDs and transforms of surviving roots.
  Version changes to placement keys or rules and update the host fixtures.
- Keep morphology independent of the camera and host. Version changes
  to the mesh or palette with `morphologyRevision` and run the morphology
  test. A shape revision alone must preserve pool and root identities.
- Publish `life.population` only for resolved patches. Keep exact sample
  and host matching, stable root IDs and parent links in the entity test.
