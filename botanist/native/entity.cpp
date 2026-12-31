#include <botanist/entity.h>
#include "validation.h"
#include <cmath>
#include <stdexcept>
#include <utility>

namespace botanist {
namespace {
auto indexRoots(const graph::Point& at, const std::string& pool, const std::vector<Entity>& roots) {
    detail::validatePoint(at);
    if (pool.empty()) throw std::invalid_argument("Supply a population's lineage pool ID");
    std::unordered_map<std::string_view,std::size_t> index;
    index.reserve(roots.size());
    for (std::size_t i=0; i<roots.size(); ++i) {
        const auto& e = roots[i];
        if (e.id.empty() || e.lineageId.empty() || !index.emplace(e.id,i).second)
            throw std::invalid_argument("Expected a unique root ID and a lineage ID");
        if (!std::isfinite(e.eastM) || !std::isfinite(e.northM) || !(e.turnDeg >= 0 && e.turnDeg < 360)
            || !std::isfinite(e.heightM) || e.heightM <= 0)
            throw std::invalid_argument("Invalid root position, bearing or height");
        if ((e.stratum != Stratum::Ground && e.stratum != Stratum::Canopy) ||
            (e.form != Form::Tuft && e.form != Form::Pole && e.form != Form::Compact && e.form != Form::Branching))
            throw std::invalid_argument("Unknown stratum or growth form");
    }
    return index;
}

bool samePoint(const graph::Point& a, const graph::Point& b) {
    return a.frame == b.frame && a.reality == b.reality && a.revision == b.revision &&
           a.metres == b.metres && a.seconds == b.seconds && a.radius == b.radius &&
           a.resolutionM == b.resolutionM;
}
} // namespace

Population::Population(graph::Point at, std::string pool, std::vector<Entity> entities, ExternalParents external)
    : origin(std::move(at)), poolId(std::move(pool)), externalParents(std::move(external)), roots(std::move(entities)),
      byId(indexRoots(origin,poolId,roots)) {
    // Resolve links after indexing so the host may supply any traversal order.
    for (const auto& [id,parent] : externalParents)
        if (id.empty() || parent.owner.empty() || parent.lineageId.empty() || find(id))
            throw std::invalid_argument("Expected a distinct external primary with an owner and lineage");
    for (const auto& child : roots) {
        if (child.parentId.empty()) continue;
        const auto matches = [&](const auto& parent) {
            return parent.lineageId == child.lineageId && parent.form == child.form && parent.stratum == child.stratum;
        };
        if (const auto* parent = find(child.parentId)) {
            if (parent->parentId.empty() && matches(*parent)) continue;
        } else if (auto it = externalParents.find(child.parentId); it != externalParents.end() && matches(it->second))
            continue;
        throw std::invalid_argument("A shoot needs a matching local or external primary root");
    }
}

Population::Population(const Population& other)
    : Population(other.origin,other.poolId,other.roots,other.externalParents) {}

const Entity* Population::find(const std::string& id) const {
    const auto it = byId.find(id);
    return it == byId.end() ? nullptr : &roots[it->second];
}

void registerPopulation(graph::Providers& providers, graph::Kinds kinds, std::shared_ptr<const Population> population, std::string name) {
    if (!population) throw std::invalid_argument("Supply a resolved population");
    providers.add({std::move(name), "1", kinds,
        [patch=std::move(population)](graph::Sample& request, graph::Entry& target) {
            if (target.id != patch->origin.frame || !samePoint(request.point,patch->origin))
                return graph::Observation::absent(graph::Status::Unsupported,
                    "Query the population's host at the resolved patch, footprint and epoch");
            graph::Observation result(double(patch->entities().size()));
            result.value.whole = patch;
            result.resolutionM = patch->origin.resolutionM;
            return result;
        }, true,true,"1","Established root and shoot count in one resolved patch"});
}
} // namespace botanist
