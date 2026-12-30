#pragma once
#include <life/entity.h>
#include <life/geometry.h>
#include <string>
#include <vector>

namespace life {

inline constexpr int morphologyRevision = 2;

// Two-sided leaf ribbons. Cache one prototype per lineage, density and
// stature, then scale to the site's supported height about the root.
Geometry tuftGeometry(const std::string& lineageId, bool dense, bool tall, bool upright = false);
// Use the ratios in exampleGrowthScenario. Scale about the root to a
// passing growth stage. Variant 0 is short, variants 1 and 2 are tall.
Geometry woodyGeometry(const std::string& lineageId, Form form, unsigned variant, bool layered = false);

// A provider can add another growth form without exposing its rules to a
// renderer. Members with the same key share one root-relative geometry.
struct Prototype {
    std::string lineageId;
    unsigned variant;
    Geometry (*generate)(const std::string&, unsigned);
    bool flexible;
    float translucency;
};
std::optional<Prototype> prototypeOf(const Entity&);
std::vector<Prototype> prototypesOf(const Lineage&);

} // namespace life
