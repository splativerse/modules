#pragma once
#include <array>
#include <cmath>
#include <numbers>

namespace land::cube {
inline constexpr int faceRegions = 65536;
inline constexpr int cellsPerRegion = 8;
inline constexpr int plotsPerCell = 16;

// Signed basis directions in body axes (X=1,Y=2,Z=3).
struct Frame { int up, east, south; };
inline constexpr Frame frames[] = {{1,-3,-2},{-1,3,-2},{2,1,3},{-2,1,-3},{3,1,-2},{-3,-1,-2}};

// Continuous chart coordinates in nominal plots from the face origin.
inline std::array<double,3> onSphere(int face, double x, double z, double radiusM) {
    const auto slope = [](double u) {
        return std::tan((u/(plotsPerCell*cellsPerRegion*faceRegions)-.5)*std::numbers::pi/2);
    };
    const double u=slope(x), v=slope(z), r=radiusM/std::hypot(1.,u,v);
    const auto axes = frames[face];
    std::array<double,3> p;
    const auto set = [&](int a,double value){ p[std::abs(a)-1]=a<0 ? -value : value; };
    set(axes.up,r);
    set(axes.east,r*u);
    set(axes.south,r*v);
    return p;
}
} // namespace land::cube
