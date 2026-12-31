#pragma once
#include <plantae/geometry.h>
#include <plantae/plantae_growth.h>
#include <cstddef>

namespace plantae {

inline constexpr int geometryRevision = 1;

enum class Tissue { Stem, Connector, DeadWood, Spine, Blade, Petal, Pollen, Fruit, Cap };

struct OrganSpan {
    Attachment site; // parent indexes the original, complete axis array
    std::size_t firstTriangle, triangleCount; // zero count when absent this season
    bool operator==(const OrganSpan&) const = default;
};

struct CompiledPlant {
    std::string rootId;
    Recipe recipe;
    Resources current;
    std::optional<Resources> history;

    Geometry geometry;
    std::vector<Tissue> tissues; // indexed by geometry.materials, like geometry.colors
    std::vector<std::array<float,3>> normals; // geometric unit normal per triangle
    std::vector<OrganSpan> organs; // axes, blades, then buds in birth order
};

// Compile a complete grow() result in its original local metres. No host,
// placement, camera or random inputs. The result owns its replay inputs.
CompiledPlant compile(const Snapshot&);

Geometry fieldMesh(const Snapshot&);

inline constexpr int herbRevision = 1;

// Shared upright flowering form for an already supported ground lineage.
// Scope each organ key by the instance's root ID when placing this geometry.
struct FloweringHerb {
    std::string lineageId;
    Geometry geometry;
    std::vector<Tissue> tissues;
    std::vector<std::array<float,3>> normals;
    std::vector<OrganSpan> organs;
};

// Morphology only. Supply a prototype height in [0.025, 2] metres.
enum class Corolla { Rounded, Rayed, Cupped };
FloweringHerb floweringHerb(const std::string& lineageId, double referenceHeightM,
                            Corolla = Corolla::Rounded);

} // namespace plantae
