# Structures

Structures supplies authored geometry for [Splativerse](https://github.com/splativerse/splativerse) through the optional Rust program `scene-attach`. Generators for settlements and habitats remain future work.

## Place a structure

An observatory has the same dimensions, rooms, and viewpoints whether you place it on a mountain or display it in a gallery. Define those features in the observatory’s local coordinate system. Its attachment to a parent frame determines where it sits and how it moves. You can still explore the building long after its builders have gone.

### Inspect an attachment

Run these commands from the [modules repository root](../README.md).
Cargo builds and tests the adapter independently. To resolve the
[survey marker](examples/marker/attachment.json) without a renderer, also
build [Bodies](../bodies/README.md) with [Life](../life/README.md) enabled.
Set `bin` to that build's binary directory if it differs from the example.

```sh
cargo test --locked -p scene-attach
cargo build --release --locked -p scene-attach
adapter="${CARGO_TARGET_DIR:-target}/release/scene-attach"
bin="$PWD/build/live/bodies/bin"
export SPLATIVERSE_ATTACHMENT="$PWD/structures/examples/marker/attachment.json"
export SPLATIVERSE_SAMPLE="$bin/sample"
"$bin/system" 5158 --with climate --with biosphere |
  "$adapter" --graph |
  "$SPLATIVERSE_SAMPLE" --resolve survey-marker
```

The path is `star → p3 → survey-marker`. The manifest's `scene` is an ordinary
Latentverse scene with a geographic parent. The asset ID names local geometry.
The manifest separately selects the system seed, a trusted asset catalogue,
yaw about +Y in degrees and a positive uniform scale. The defaults are zero
degrees and unit scale. The optional `terrain` key requires a matching
`shoreline.terrain` from the sampler when the asset depends on a particular
surface. Set `SPLATIVERSE_TERRAIN_PROBE` to a compatible terrain probe in that case.

To reserve ground, add an optional positive `ground_radius_m` at the
top level of a geographic attachment. For example, a radius of 0.2 in
asset metres at scale 2 projects a 0.4 m disk. The adapter writes
`ground-radius` once in placed metres on the graph scene. The
[shared ground sampler](../patch/README.md#inspect-shared-ground) checks
direct children of the sampled body. Reservations follow the geographic
anchor regardless of height or yaw. Omit the field for an elevated object
that leaves the ground free. When present, the adapter sends the same
scene node to the surface worker. Check `surfaceStream.groundReservations`
in the scene receipt. The adapter reports an unconfirmed reservation in
`said` if the provider lacks that capability. See [streamed
surfaces](../bodies/looks/README.md#inspecting-a-streamed-surface) for scope.

### Visit the marker

Continue in the same shell with the Splativerse application beside the
modules checkout. Configure the launcher to use the same Life-enabled
Bodies build and a compatible Ray viewer.

```sh
SPLATIVERSE_INSTALLATIONS="$PWD/build/live/graphs.json" ../splativerse/splat 5158 --no-session --with biosphere --looks "$(realpath "$adapter")"
```

At the prompt enter `at p3`, then `go p3 -1.7741879 -169.9572764`.
The example uses an ochre and chalk pyramid, rotated 30 degrees and enlarged
by a factor of two. Its anchor height is measured above the reference sphere.
The axes before rotation are east, up and south. Start without the
`--looks` override to use the ordinary surface alone.

The launcher supplies the original surface provider through
`SPLATIVERSE_REGION_WORKER`. The adapter passes it the unmodified system.
For the selected body it adds a scene node to a separate graph query and
uses the anchor returned by Bodies. It appends a Ray planet placement and
an include to the surface response. Other bodies and quick queries pass
through. No scene data chooses an executable.

Use a trusted local manifest and trusted includes. Paths in `assets` must
resolve under the manifest directory. Each include may declare fixed
mesh instances, lamps and clearings. Keep camera and environment controls
with the host. Ray must advertise `planet placement-origin`. There is one
geographic group per surface. The group can contain many local objects.
Independent picking by graph ID, multiple simultaneous origins and
persistent edits to the session catalogue remain open.

## Generate a structure

A settlement generator might require suitable terrain, resources and evidence of a population capable of building it. A reef builder would have different requirements. Each module declares the relationships and properties it actually uses. [Bodies](../bodies/README.md) and [Life](../life/README.md) are possible providers.

A generator needs to distinguish two cases. If no module supplies population data, it should report the missing requirement. If a survey confirms that no builders live at the site, the generator can explain why it produced no settlement. In either case, you can still visit the observatory you placed by hand.

## Where the work belongs

- Structures supplies the rules, placements and representations of built entities.
- [Latentverse](https://github.com/splativerse/latentverse) evaluates relationships and records why an instance exists.
- [Ray](https://github.com/splativerse/ray) renders and simulates the local representation.

See the [integration roadmap](https://github.com/splativerse/splativerse/blob/main/docs/reference/integration-roadmap.md) for how a session selects modules across repositories.
