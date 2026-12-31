#pragma once

namespace land::cube {
inline constexpr int faceRegions = 65536;
inline constexpr int cellsPerRegion = 8;
inline constexpr int plotsPerCell = 16;

// Signed basis directions in body axes (X=1,Y=2,Z=3).
struct Frame { int up, east, south; };
inline constexpr Frame frames[] = {{1,-3,-2},{-1,3,-2},{2,1,3},{-2,1,-3},{3,1,-2},{-3,-1,-2}};
} // namespace land::cube
