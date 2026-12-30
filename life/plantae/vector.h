#pragma once
#include <life/plantae_growth.h>
#include <cmath>

namespace life::plantae::detail {

inline Vec3 operator+(Vec3 a, Vec3 b) { return {a.x+b.x, a.y+b.y, a.z+b.z}; }
inline Vec3 operator-(Vec3 a, Vec3 b) { return {a.x-b.x, a.y-b.y, a.z-b.z}; }
inline Vec3 operator*(Vec3 a, double t) { return {a.x*t, a.y*t, a.z*t}; }
inline Vec3 cross(Vec3 a, Vec3 b) {
    return {a.y*b.z - a.z*b.y, a.z*b.x - a.x*b.z, a.x*b.y - a.y*b.x};
}
inline Vec3 linear(unsigned rgb) {
    const auto channel = [](unsigned packed) {
        const double c = (packed & 255) / 255.;
        return c < .04045 ? c / 12.92 : std::pow((c + .055) / 1.055, 2.4);
    };
    return {channel(rgb >> 16), channel(rgb >> 8), channel(rgb)};
}

} // namespace life::plantae::detail
