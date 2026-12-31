#pragma once
#include <array>
#include <cmath>
#include <string>

namespace frames {
struct GroundDisk {
    std::string id;
    std::array<double,3> up;
    double radiusM;
};

// Body-fixed chord distance, independent of scene elevation and yaw.
template<class Disks>
inline bool reserved(const Disks& disks,const std::array<double,3>& pointM,double referenceM,double contactM) {
    for (const auto& disk : disks) {
        const auto delta = [&](int k){return pointM[k]-referenceM*disk.up[k];};
        if (std::hypot(delta(0),delta(1),delta(2)) <= disk.radiusM+contactM) return true;
    }
    return false;
}
} // namespace frames
