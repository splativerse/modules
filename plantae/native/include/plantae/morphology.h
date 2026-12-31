#pragma once
#include <botanist/entity.h>
#include <plantae/geometry.h>
#include <string>
#include <vector>

namespace plantae {
using botanist::Lineage, botanist::Form, botanist::Stratum, botanist::Entity;

// Keep the old selection revisions distinct from the mesh generator revision.
inline constexpr int morphologyRevision = 2;
inline constexpr int fieldRevision = 2;

const char* foliageName(const std::string& lineageId, Form form);

// Two-sided leaf ribbons. Cache one prototype per lineage, density and
// stature, then scale to the site's supported height about the root.
Geometry tuftGeometry(const std::string& lineageId, bool dense, bool tall, bool upright = false);
// Normalize the plant at the root before scaling to a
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

} // namespace plantae
