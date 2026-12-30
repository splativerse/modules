#pragma once
#include <life/plantae_geometry.h>

namespace life::plantae {

inline constexpr int ribbonRevision = 1;

// Root-local metres. Along points toward the tip, across from left to right.
// The vectors are perpendicular semi-axes. The sheet faces cross(across,along).
struct RibbonElement {
    Vec3 centre, along, across;
    Vec3 normalStart, normalEnd; // unit normals at the ends of the fitted interval
    double areaM2; // one-sided area of the source sheet in this interval
    std::uint8_t material; // geometry.colors and tissues
    std::size_t organ; // FloweringHerb::organs
    std::uint32_t firstTriangle, triangleCount; // source interval
    bool operator==(const RibbonElement&) const = default;
};

struct RibbonSummary {
    std::vector<RibbonElement> elements;
    std::vector<std::uint32_t> fallbackTriangles; // keep these original triangles explicit
    bool operator==(const RibbonSummary&) const = default;
};

// One, two or three intervals per blade or petal. Invalid topology for
// one ribbon retains the complete ribbon in the fallback.
RibbonSummary summarizeRibbons(const FloweringHerb&, unsigned maxPieces = 2);

} // namespace life::plantae
