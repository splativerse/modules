#pragma once
#include <graph.h>
#include <limits>
#include <string>

namespace life {

// Host declarations. The edge and all four world properties must exist before
// registration. Pass opaque canonical identity and generator keys as text.
struct OccurrenceBinding {
    std::string parentKind, worldKind;
    std::string worldId, generatorKey, eligible, ageGyr;
    std::string part = {}; // optional Latentverse table and search grouping
};

// Scenario parameters, not estimates of the frequency or onset of life.
struct Scenario {
    double fraction = std::numeric_limits<double>::quiet_NaN();
    double minimumAgeGyr = std::numeric_limits<double>::quiet_NaN();
};

inline constexpr int occurrenceRevision = 1;
void registerOccurrence(graph::Module&, const OccurrenceBinding&, Scenario);

} // namespace life
