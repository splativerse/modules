#pragma once
#include <array>
#include <cstdint>
#include <vector>

namespace plantae {

// Optional single-material groups for consumers that can approximate a
// coherent piece. Sorted and disjoint. All source faces remain available.
struct TriangleRange {
    std::uint32_t first, count;
    bool operator==(const TriangleRange&) const = default;
};

// Local metres, +Y up, with the ground contact at the origin. Triangle
// indices and per-face colour indices are zero-based. Colours are linear RGB.
struct Geometry {
    std::vector<std::array<float,3>> vertices;
    std::vector<std::array<std::uint32_t,3>> triangles;
    std::vector<std::uint8_t> materials;
    std::vector<std::array<float,3>> colors;
    double trunkRadiusM = 0; // positive for a load-bearing stem with solid contact
    double heightM = 0, radiusM = 0; // maximum Y and maximum radial distance in XZ
    std::vector<float> translucency; // optional transmission per palette entry
    std::vector<TriangleRange> pieces; // zero-based triangle indices
};

} // namespace plantae
