#pragma once
#include <botanist/community.h>
#include <string_view>
#include <unordered_map>

namespace botanist {

// One established root in the patch axes. A shoot names its primary
// parent by stable ID. Primary entities leave parentId empty.
struct Entity {
    std::string id, lineageId, parentId;
    Form form;
    Stratum stratum;
    double eastM, northM, turnDeg, heightM;
    bool dense;
};

// A primary observed in another patch. The host supplies its stable owner
// key and traits. A reference carries no placement and adds no local root.
struct ExternalPrimary {
    std::string owner, lineageId;
    Form form;
    Stratum stratum;
};
using ExternalParents = std::unordered_map<std::string,ExternalPrimary>;

class Population {
public:
    const graph::Point origin;
    const std::string poolId;
    const ExternalParents externalParents;
    Population(graph::Point origin, std::string poolId, std::vector<Entity> entities,
               ExternalParents external = {});
    Population(const Population&);
    const std::vector<Entity>& entities() const { return roots; }
    const Entity* find(const std::string& id) const;
private:
    // Keys borrow the immutable IDs. Rebuild the index on a snapshot copy.
    const std::vector<Entity> roots;
    const std::unordered_map<std::string_view, std::size_t> byId;
};

// Bind one resolved patch. Only a request at its original sample point
// and host can read the count and the Population in value.whole.
void registerPopulation(graph::Providers&, graph::Kinds, std::shared_ptr<const Population>,
                        std::string name="life.population");

} // namespace botanist
