#pragma once
#include <plantae/plantae_growth.h>
#include <cstdint>

namespace plantae {
// Same layout as the Rust foliage::Profile. Native assembly uses the
// architecture and measurements. The name is an opaque catalogue index.
struct Foliage {
    enum Kind : std::uint32_t { Broad, Needle, Palmate, Fan };
    std::uint32_t name;
    Kind kind;
    double length, width, twig;
    std::uint32_t branches, leaves;
};

void dressShoots(Snapshot&, Foliage);
}
