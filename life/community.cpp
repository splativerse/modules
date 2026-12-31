#include "native.h"
#include <life/community.h>
#include "validation.h"
#include <algorithm>
#include <cmath>
#include <stdexcept>
#include <string_view>
#include <unordered_set>

namespace life {
using graph::Observation, graph::Status;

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
    const auto key = native::life_pool_key(seed,worldId,revision);
    Pool pool{"life-1-" + std::to_string(key), {}};
    const auto count = native::life_pool_size();
    pool.lineages.reserve(count);
    for (size_t i=0; i<count; ++i) {
        const auto t = native::life_lineage(key,i);
        pool.lineages.push_back({pool.id+"-"+std::to_string(i),t.canopy ? Stratum::Canopy : Stratum::Ground,
            static_cast<Form>(t.form),t.temperatureK,t.moisture,t.lightHalfWm2,t.potentialHeightM,t.prevalence,t.spatialKey});
    }
    return pool;
}

double Community::patchWidthM() const {
    return std::max(point.resolutionM.value_or(0.), 2*point.radius);
}

Community sample(const Pool& pool, const graph::Point& point, const Site& site) {
    detail::validatePoint(point);
    std::optional<double> resolution = point.resolutionM;
    auto include = [&](std::optional<double> width) {
        if (!width) return;
        if (!std::isfinite(*width) || *width <= 0) throw std::invalid_argument("Expected positive resolution in metres");
        resolution = std::max(resolution.value_or(0.), *width);
    };
    include(site.resolutionM);
    const auto absent = [&](Status status, const std::string& reason) {
        auto result = Observation::absent(status,reason);
        result.resolutionM = resolution;
        result.validity = site.source;
        return Community{point,pool.id,result,{},{},site};
    };
    if (site.occupancy == Occupancy::Unknown) return absent(Status::Unknown,"Occupancy has not been established");
    if (site.source.empty()) return absent(Status::Missing,"Missing site provenance");
    Community out{point,pool.id,std::vector<double>{0,0},{},{},site};
    out.cover.resolutionM = resolution;
    if (site.occupancy == Occupancy::Sterile) {
        out.cover.validity = site.source + ". Explicitly sterile.";
        return out;
    }
    if (pool.id.empty() || pool.lineages.empty()) return absent(Status::Missing,"No candidate lineages");
    std::unordered_set<std::string_view> identities;
    identities.reserve(pool.lineages.size());
    for (const auto& l : pool.lineages) {
        if (l.id.empty() || !identities.insert(l.id).second)
            return absent(Status::Unsupported,"Missing or duplicate lineage ID");
        if (!std::isfinite(l.temperatureK) || l.temperatureK <= 0 ||
            !(l.moisture >= 0 && l.moisture <= 1) || !std::isfinite(l.lightHalfWm2) ||
            l.lightHalfWm2 <= 0 || !std::isfinite(l.potentialHeightM) || l.potentialHeightM <= 0 ||
            !std::isfinite(l.prevalence) || l.prevalence <= 0)
            return absent(Status::Unsupported,"Invalid lineage traits");
    }
    struct Input { const char* name; const Observation& field; bool share; };
    for (const Input& input : {Input{"temperatureK",site.temperatureK,false}, {"moisture",site.moisture,true},
                               {"lightWm2",site.lightWm2,false}, {"rooting",site.rooting,true}}) {
        const auto& field = input.field;
        include(field.resolutionM);
        const auto& v = field.value;
        if (field.status != Status::Available) return absent(field.status,std::string(input.name) + ": " + v.none);
        if (!v.is() || v.isText || !v.list.empty() || !std::isfinite(v.number) || v.number < 0 ||
            (input.share && v.number > 1))
            return absent(Status::Unsupported,std::string("Invalid ") + input.name);
    }
    out.cover.resolutionM = resolution;
    out.cover.validity = site.source + ". Seasonal terrestrial cover estimate. Uncertainty uncalibrated.";
    // Coarse climate limits what we know about the site. The independent
    // population field still varies inside a climate band.
    const double width = out.patchWidthM();
    if (resolution && *resolution > width)
        out.cover.validity += " Environmental conditions assumed uniform across finer modeled patches.";
    std::vector<native::Species> traits;
    traits.reserve(pool.lineages.size());
    for (const auto& l : pool.lineages)
        traits.push_back({l.id,l.spatialKey,l.temperatureK,l.moisture,l.lightHalfWm2,l.prevalence,l.stratum==Stratum::Canopy});
    std::vector<native::Member> ranked(traits.size());
    const native::Site inputs{point.metres,width,site.temperatureK.value.number,site.moisture.value.number,
                              site.lightWm2.value.number,site.rooting.value.number};
    const auto cover = native::botanist_cover(inputs,traits.data(),traits.size(),ranked.data());
    using native::Reason;
    switch (cover.limit) {
    case Reason::NoLight: out.exclusions.emplace_back("No light"); return out;
    case Reason::NoWater: out.exclusions.emplace_back("No accessible liquid water"); return out;
    case Reason::NoRoots: out.exclusions.emplace_back("No rooting support"); return out;
    case Reason::Present: break;
    default: return absent(Status::Unsupported,"Invalid lineage abundance");
    }
    out.cover.value.list = {cover.ground,cover.canopy};
    for (const auto& member : ranked) {
        const auto& l = pool.lineages.at(member.index);
        switch (member.reason) {
        case Reason::Present: out.members.push_back({l,member.fraction}); break;
        case Reason::Temperature: out.exclusions.push_back(l.id+" temperature"); break;
        case Reason::Moisture: out.exclusions.push_back(l.id+" moisture"); break;
        case Reason::Region: out.exclusions.push_back(l.id+" regional absence"); break;
        case Reason::ZeroWeight: break;
        default: return absent(Status::Unsupported,"Invalid lineage exclusion");
        }
    }
    return out;
}

void registerCommunity(graph::Providers& providers, graph::Kinds kinds, PoolAt poolAt, SiteAt siteAt) {
    if (!poolAt || !siteAt || !kinds) throw std::invalid_argument("Life needs site and pool resolvers and applicable kinds");
    for (const char* name : {"life.pool", "life.cover", "life.ground-dominant", "life.canopy-dominant"})
        if (providers.find(name)) throw std::invalid_argument(std::string("Duplicate provider ") + name);
    providers.add({"life.pool", "", kinds,
        [resolve=std::move(poolAt)](graph::Sample& request, graph::Entry& target) -> Observation {
            auto pool = resolve(request,target);
            if (!pool || pool->id.empty()) return Observation::absent(Status::Missing, "No lineage pool for this world");
            Observation result(pool->id);
            result.value.whole = std::move(pool);
            return result;
        }, true,true,"1","Candidate lineage pool for this world or habitat"});
    providers.add({"life.cover", "1", kinds,
        [resolve=std::move(siteAt)](graph::Sample& request, graph::Entry& target) -> Observation {
            if (request.point.frame != target.id)
                return Observation::absent(Status::Unsupported, "Query in the site's local frame");
            const auto& id = request.inspect(target.id,"life.pool");
            const auto pool = std::static_pointer_cast<const Pool>(id.value.whole);
            static const Pool none{};
            auto community = std::make_shared<Community>(sample(pool ? *pool : none,request.point,resolve(request,target)));
            auto result = community->cover;
            if (result.value.is()) result.value.whole = std::move(community);
            return result;
        }, true,true,"2","Seasonal projected cover by stratum [ground, canopy]"});
    for (const Stratum layer : {Stratum::Ground, Stratum::Canopy}) {
        const std::string name = nameOf(layer);
        providers.add({"life." + name + "-dominant", "", kinds,
            [layer](graph::Sample& request, graph::Entry& target) -> Observation {
                auto result = request.inspect(target.id,"life.cover");
                if (!result.value.is()) return result;
                const auto community = std::static_pointer_cast<const Community>(result.value.whole);
                for (const Member& m : community->members) {
                    if (m.lineage.stratum == layer) {
                        result.value = m.lineage.id;
                        return result;
                    }
                }
                result.status = Status::Inapplicable;
                result.value = graph::Value::nothing(std::string("No cover in ") + nameOf(layer));
                return result;
            }, true,true,"2","Most abundant lineage by projected " + name + " cover"});
    }
}

} // namespace life
