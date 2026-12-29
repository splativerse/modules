# Structures

Structures is a proposed set of [Splativerse](https://github.com/splativerse/splativerse) modules for things that living organisms build, from stromatolites to Dyson spheres. This repository describes the design. It has no runnable modules yet.

## Place a structure

An observatory has the same dimensions, rooms, and viewpoints whether you place it on a mountain or display it in a gallery. Define those features in the observatory’s local coordinate system. Its attachment to a parent frame determines where it sits and how it moves. You can still explore the building long after its builders have gone.

## Generate a structure

A settlement generator might require suitable terrain, resources and evidence of a population capable of building it. A reef builder would have different requirements. Each module declares the relationships and properties it actually uses. [Bodies](https://github.com/splativerse/bodies) and [Life](https://github.com/splativerse/life) are possible providers.

A generator needs to distinguish two cases. If no module supplies population data, it should report the missing requirement. If a survey confirms that no builders live at the site, the generator can explain why it produced no settlement. In either case, you can still visit the observatory you placed by hand.

## Where the work belongs

- Structures supplies the rules, placements and representations of built entities.
- [Latentverse](https://github.com/splativerse/latentverse) evaluates relationships and records why an instance exists.
- [Ray](https://github.com/splativerse/ray) renders and simulates the local representation.

See the [integration roadmap](https://github.com/splativerse/splativerse/blob/main/docs/reference/integration-roadmap.md) for how a session selects modules across repositories.
