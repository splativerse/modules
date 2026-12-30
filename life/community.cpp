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

namespace {
double unit(std::uint64_t bits) { return double(bits >> 11) * 0x1p-53; }

// Continuous value noise in the supplied frame. Each lattice value is independent
// of traversal order. Broad samples tend to the field mean instead of aliasing.
double patch(std::uint64_t key, const graph::Point& p, double scale, double width) {
    std::array<double,3> part;
    std::array<std::uint64_t,3> base;
    for (int i = 0; i < 3; ++i) {
        const double u = p.metres[i] / scale;
        base[i] = static_cast<std::int64_t>(std::floor(u));
        const double x = u - std::floor(u);
        part[i] = x*x*(3-2*x);
    }
    double value = 0;
    for (int corner = 0; corner != 8; ++corner) {
        auto h = key;
        double weight = 1;
        for (int i = 0; i < 3; ++i) {
            const bool upper = corner & (1 << i);
            h = graph::mixed(h ^ (base[i] + upper));
            weight *= upper ? part[i] : 1-part[i];
        }
        value += weight * unit(h);
    }
    const double ratio = width / scale;
    return .5 + (value-.5) / (1 + ratio*ratio);
}

double fraction(double x) { return std::clamp(x, 0., 1.); }
} // namespace

Pool Pool::generate(const std::string& worldId, const std::string& revision, std::uint64_t seed) {
    if (worldId.empty() || revision.empty()) throw std::invalid_argument("Supply a world and generation revision");
    const auto key = graph::keyed(graph::keyed(graph::keyed(seed,"life.pool/1"), worldId), revision);
    Pool pool{"life-1-" + std::to_string(key), {}};
    for (unsigned i = 0; i < 12; ++i) {
        const auto k = graph::mixed(key ^ i);
        const auto trait = [k](const char* name) { return unit(graph::keyed(k,name)); };
        const bool tall = i >= 6;
        const auto form = tall ? (i%3 == 0 ? Form::Pole : i%3 == 1 ? Form::Compact : Form::Branching) : Form::Tuft;
        pool.lineages.push_back({
            pool.id + "-" + std::to_string(i), tall ? Stratum::Canopy : Stratum::Ground, form,
            277 + 30*trait("season"), .1 + .85*trait("moisture"), 20 + 145*trait("light"),
            tall ? 4 + 110*std::pow(trait("height"), 3) : .04 + 1.3*trait("height"),
            .15 + 2*trait("prevalence"), graph::keyed(k, "patch")});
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
    const double light = site.lightWm2.value.number, water = site.moisture.value.number;
    const double roots = site.rooting.value.number;
    if (!light || !water || !roots) {
        out.exclusions.push_back(!light ? "No light" : !water ? "No accessible liquid water" : "No rooting support");
        return out;
    }
    auto& totals = out.cover.value.list;
    for (const auto& l : pool.lineages) {
        const bool tall = l.stratum == Stratum::Canopy;
        const double warmth = fraction(1-std::abs(site.temperatureK.value.number-l.temperatureK)/21);
        const double moisture = fraction(1-std::abs(water-l.moisture)/.65);
        const double region = patch(l.spatialKey, point, 25000, width);
        const double reach = fraction((region-.18)/.50);
        const double cluster = patch(graph::mixed(l.spatialKey), point, tall ? 64 : 8, width);
        if (!warmth || !moisture || !reach) {
            out.exclusions.push_back(l.id + (!warmth ? " temperature" : !moisture ? " moisture" : " regional absence"));
            continue;
        }
        const double fit = warmth * moisture * light/(light+l.lightHalfWm2);
        const double weight = l.prevalence * reach * (0.1+3*cluster*cluster) * fit*fit;
        if (!weight) continue;
        totals[tall] += weight;
        if (!std::isfinite(totals[tall])) return absent(Status::Unsupported,"Invalid lineage abundance");
        out.members.push_back({l,weight});
    }
    // Equal footprints can carry both canopy and herbs. Unused area remains bare.
    for (Member& m : out.members) {
        const bool tall = m.lineage.stratum == Stratum::Canopy;
        const double capacity = roots * fraction(water / (tall ? .45 : .22));
        m.fraction *= capacity / (totals[tall] + .25);
    }
    std::sort(out.members.begin(),out.members.end(),[](const Member& a, const Member& b) {
        return a.fraction == b.fraction ? a.lineage.id < b.lineage.id : a.fraction > b.fraction;
    });
    totals = {0,0};
    for (const auto& m : out.members) totals[m.lineage.stratum == Stratum::Canopy] += m.fraction;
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
