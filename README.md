# Structures

Structures is the home for [Splativerse](https://github.com/splativerse/splativerse) modules that describe what life builds, from a stromatolite to a Dyson sphere. This repository currently contains the design direction. There are no runnable modules yet.

## Place a structure

An author could place the same observatory on a mountain or inside a gallery. Its dimensions, rooms and named viewpoints belong to its local frame. Its attachment determines where it is and how it moves. A viewer needs the geometry and its placement even when the builders are long gone.

## Generate a structure

A settlement generator might require suitable terrain, resources and evidence of a population capable of building it. A reef builder would have different requirements. Each module declares the relationships and properties it actually uses. [Bodies](https://github.com/splativerse/bodies) and [Life](https://github.com/splativerse/life) are possible providers.

If a required population property is missing, the generator should explain the missing requirement. The authored observatory remains available. If the property exists and the site has no builders, the generator can explain why it produced no settlement.

## Where the work belongs

- Structures supplies the rules, placements and representations of built entities.
- [Latentverse](https://github.com/splativerse/latentverse) evaluates relationships and records why an instance exists.
- [Ray](https://github.com/splativerse/ray) renders and simulates the local representation.

See the [integration roadmap](https://github.com/splativerse/splativerse/blob/main/docs/reference/integration-roadmap.md) for how a session selects modules across repositories.
