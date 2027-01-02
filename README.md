# Splativerse modules

First-party providers for the [Latentverse](https://github.com/splativerse/latentverse)
graph contract. Applications select the capabilities they use. The build
can include several independent providers.
See [one square metre](patch/README.md) to try the optional Rust providers.
See [Planet terrain](planet/README.md) to compare a seeded coast and inspect the graph observation.
See [compute shader registration](shaders/README.md) to inspect and replay the optional Studies stages.
Compare [Studies with the live providers](shaders/STUDIES.md) for coverage, test sites and known gaps.
See [the native provider contract](provider/README.md) for Rust study ports.
Use [the development commands](provider-dev/README.md) to list generators and replay a sample from JSON.

## Try the consolidated providers

Use a separate Latentverse checkout, CMake, Python 3, a C++20 compiler,
Qt 6 Core and Gui, and a stable Rust toolchain. From this directory
build the graph, system, sampler and scene tools with Life enabled.

```sh
python3 build.py --latentverse ../latentverse --with-life
ctest --test-dir build/live/bodies --output-on-failure --no-tests=error -j4
cargo test --locked --workspace
cargo build --release --locked -p scene-attach
```

Check out [the application](https://github.com/splativerse/splativerse)
on `main` alongside this repository. Select this build for one shell.
The last command uses the atlas example bundled with Bodies.

```sh
export SPLATIVERSE_INSTALLATIONS="$PWD/build/live/graphs.json"
../splativerse/splat module verify --all
../splativerse/splat module verify --all --profile region
../splativerse/splat graph --profile atlas --browse spiral
```

The manifest names trusted local programs and data. Regenerate it after
relocating the source tree. Use `unset SPLATIVERSE_INSTALLATIONS` to return
to the application's original checkout discovery. Keep builds used by
saved profiles. Use `--out PATH` for a new directory while comparing
revisions. The launcher still needs separate Navigator and Ray builds
for the interactive viewer.

## Exercise partial configurations

Omit `--with-life` to build under `build/bare`. The region profile requires
the biosphere. Test the bare build using a smaller selection.

```sh
python3 build.py --latentverse ../latentverse
echo '{"graph":"bodies.sample","modules":["bodies.landscape","bodies.regional-ice"]}' > build/bare/land.json
SPLATIVERSE_INSTALLATIONS="$PWD/build/bare/graphs.json" ../splativerse/splat module verify --all --profile build/bare/land.json
cmake -S life -B build/life -DLATENTVERSE:PATH="$PWD/../latentverse"
cmake --build build/life --parallel 4
ctest --test-dir build/life --output-on-failure --no-tests=error
cmake -S plantae/native -B build/plant-providers -DLATENTVERSE="$PWD/../latentverse"
cmake --build build/plant-providers --parallel 4
ctest --test-dir build/plant-providers --output-on-failure --no-tests=error
```

The `--with-life` application profile bundles three separate providers.
[Life](life/README.md) evaluates occurrence, [Botanist](botanist/native/README.md)
selects populations and [Plantae](plantae/README.md) grows their geometry.
The standalone plant tests above run without Life.

## Source history and ownership

Each imported directory retains its licence, tests and source history.
The revisions below reproduce the initial comparison independently.

| Provider | Starting revision | Role |
| --- | --- | --- |
| [Structures](structures/README.md) | [8c476d9](https://github.com/splativerse/structures/commit/8c476d9) | Optional Rust adapter for attaching an authored scene to a frame |
| [Bodies](bodies/README.md) | [75721e3](https://github.com/splativerse/bodies/commit/75721e3) | Catalogue, systems, physical observations, surface and scene generation |
| [Life](life/README.md) | [1a0bcdb](https://github.com/splativerse/life/commit/1a0bcdb) | World biosphere occurrence |
| [Events](events/README.md) | [af2bd72](https://github.com/splativerse/events/commit/af2bd72) | Design notes for future time-dependent events |

Keep new Rust providers independently selectable. Use Latentverse
observations for shared facts. The application owns profile selection
and the renderer chooses local representations. The first-party workspace
does not enable providers implicitly.
