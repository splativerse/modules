#include "native.h"
#include <botanist/lineage.h>
#include <stdexcept>

namespace botanist {

const char* nameOf(Form f) {
    switch (f) {
    case Form::Tuft: return "tuft";
    case Form::Pole: return "pole";
    case Form::Compact: return "compact";
    case Form::Branching: return "branching";
    }
    throw std::logic_error("Unknown growth form");
}

const char* nameOf(Stratum s) {
    return s == Stratum::Ground ? "ground" : "canopy";
}

Pool Pool::generate(const std::string& worldId, const std::string& revision, std::uint64_t seed) {
    if (worldId.empty() || revision.empty()) throw std::invalid_argument("Supply a world and generation revision");
    const auto key = native::botanist_pool_key(seed,worldId,revision);
    Pool pool{"life-1-" + std::to_string(key), {}};
    const auto count = native::botanist_pool_size();
    pool.lineages.reserve(count);
    for (size_t i=0; i<count; ++i) {
        const auto t = native::botanist_lineage(key,i);
        pool.lineages.push_back({pool.id+"-"+std::to_string(i),t.canopy ? Stratum::Canopy : Stratum::Ground,
            static_cast<Form>(t.form),t.temperatureK,t.moisture,t.lightHalfWm2,t.potentialHeightM,t.prevalence,t.spatialKey});
    }
    return pool;
}

} // namespace botanist
