#pragma once
#include <sample.h>
#include <cmath>
#include <stdexcept>

namespace botanist::detail {
// Mirror graph::Sample's identity checks for callers using the direct API.
// Both operations require local coordinates suitable for the patch lattice.
inline void validatePoint(const graph::Point& point) {
    if (point.frame.empty() || point.reality.empty() != point.revision.empty() ||
        !std::isfinite(point.radius) || point.radius < 0 || !std::isfinite(point.seconds))
        throw std::invalid_argument("Invalid site identity, footprint or epoch");
    if (point.resolutionM && (!std::isfinite(*point.resolutionM) || *point.resolutionM <= 0))
        throw std::invalid_argument("Expected positive resolution in metres");
    for (double x : point.metres)
        if (!std::isfinite(x) || std::abs(x) > 1e15)
            throw std::invalid_argument("Expected local coordinates in metres");
}
} // namespace botanist::detail
