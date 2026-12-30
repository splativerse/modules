#pragma once
#include <sample.h>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace life {

enum class Occupancy { Unknown, Sterile, Established };
enum class Stratum { Ground, Canopy };
enum class Form { Tuft, Pole, Compact, Branching };
const char* nameOf(Form);
const char* nameOf(Stratum);

struct Lineage {
    std::string id;
    Stratum stratum;
    Form form;
    double temperatureK, moisture, lightHalfWm2, potentialHeightM, prevalence;
    std::uint64_t spatialKey;
};

struct Pool {
    std::string id;
    std::vector<Lineage> lineages;

    // The caller supplies a canonical world key. Never pass a camera or tile identity.
    static Pool generate(const std::string& worldId, const std::string& revision, std::uint64_t seed);
};

struct Site {
    Occupancy occupancy = Occupancy::Unknown;
    std::string source;
    // Same footprint as the query. Growing-season means, including darkness in irradiance.
    graph::Observation temperatureK = graph::Observation::absent(graph::Status::Missing, "temperature");
    graph::Observation moisture = graph::Observation::absent(graph::Status::Missing, "accessible liquid water fraction");
    graph::Observation lightWm2 = graph::Observation::absent(graph::Status::Missing, "surface irradiance");
    graph::Observation rooting = graph::Observation::absent(graph::Status::Missing, "rootable fraction");
    std::optional<double> resolutionM;
};

struct Member {
    Lineage lineage;
    double fraction; // projected cover in its own stratum
};
struct Community {
    graph::Point point;
    std::string poolId;
    graph::Observation cover; // [ground, canopy] on success
    std::vector<Member> members; // descending cover, then lineage identity
    std::vector<std::string> exclusions;
    Site site; // supplied conditions, provenance and individual validity

    // Population filter only. Cover retains the coarsest reported input support.
    double patchWidthM() const;
};

// The host resolves ground contact into one stable site frame before querying.
// Inputs describe this footprint. Patch variation is independent of camera height.
Community sample(const Pool&, const graph::Point&, const Site&);

using PoolAt = std::function<std::shared_ptr<const Pool>(graph::Sample&, graph::Entry&)>;
using SiteAt = std::function<Site(graph::Sample&, graph::Entry&)>;
void registerCommunity(graph::Providers&, graph::Kinds, PoolAt, SiteAt);

} // namespace life
