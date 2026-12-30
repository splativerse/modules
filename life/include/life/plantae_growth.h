#pragma once
#include <life/plantae.h>
#include <array>
#include <compare>
#include <string>
#include <vector>

namespace life::plantae {

inline constexpr int growthRevision = 1;

struct Vec3 {
    double x, y, z;
    bool operator==(const Vec3&) const = default;
};

enum class Part { Connector, Shoot, Blade, Bud };

// Scope by Snapshot::rootId. Each path component is the 1-based sibling
// number at that order (zero when absent). Blade and bud ordinals start at 0.
struct BirthKey {
    std::array<std::uint8_t, 4> path;
    Part part;
    std::uint8_t ordinal = 0;
    auto operator<=>(const BirthKey&) const = default;
};

struct Attachment {
    BirthKey key;
    int parent; // index in the complete axis array, -1 for a root
    int node;
    bool operator==(const Attachment&) const = default;
};

struct Axis {
    Attachment site;
    int order;
    std::vector<Vec3> points;
    std::vector<double> radii;
    double ribs;
    Vec3 color; // reference linear RGB including tint
    bool dead = false, shed = false;
    bool operator==(const Axis&) const = default;
};

struct Blade {
    Attachment site;
    Vec3 direction, side;
    double length, halfWidth, bend, twist;
    Vec3 color;
    bool shed = false;
    bool operator==(const Blade&) const = default;
};

struct Bud {
    Attachment site;
    Vec3 direction;
    double size, turn;
    bool visible = true;
    bool operator==(const Bud&) const = default;
};

// Complete birth order in local metres, +Y up. Filtering is a view operation.
// Blade and bud origins are axes[site.parent].points[site.node].
struct Snapshot {
    std::string rootId;
    Recipe recipe;
    Resources current;
    std::optional<Resources> history;
    Expression expression;
    std::vector<Axis> axes;
    std::vector<Blade> blades;
    std::vector<Bud> buds;
};

Snapshot grow(std::string rootId, const Recipe&, Resources current = {},
              std::optional<Resources> history = {});

} // namespace life::plantae
