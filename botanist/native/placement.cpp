#include <botanist/placement.h>
#include <algorithm>
#include <array>
#include <cmath>
#include <map>
#include <numbers>
#include <numeric>
#include <queue>
#include <set>
#include <stdexcept>
#include <string_view>
#include <tuple>
#include <unordered_set>

namespace botanist {

double basalRadiusM(Form form, double heightM) {
    if (!std::isfinite(heightM) || heightM<=0)
        throw std::invalid_argument("Invalid established plant height");
    if (form==Form::Tuft) return .04; // includes secondary shoots
    static const auto growth=exampleGrowthScenario();
    // Reserve a flared base around the load-bearing section.
    return 1.42*growth.forms.at(form).stemRadiusRatio*heightM;
}

namespace {
constexpr int candidatesPerLayer = 256;
constexpr double tuftRadiusM = .25; // each proxy represents a small clump
double unit(std::uint64_t bits) { return double(bits >> 11) * 0x1p-53; }

struct Stream {
    std::size_t shape;
    std::uint64_t seed;
    double expected;
    double weight;
    int slot = 0;
    std::uint64_t key() const { return graph::mixed(seed + slot); }
    // One random draw in each unit interval gives floor(expected) trials
    // plus one with probability equal to the remaining fractional count.
    double draw() const { return slot + unit(key()); }
    double priority() const { return draw() / expected * weight; }
};
} // namespace

std::vector<Placement> place(const GrowthReport& growth, const std::string& cellId,
                             double widthM, int canopyLimit, int groundLimit, int revision, CanopyDemand* demand) {
    if (revision != 2 && revision != placementRevision && revision != habitatPlacementRevision)
        throw std::invalid_argument("Unsupported placement revision");
    const auto& count = growth.viable.value;
    if (growth.viable.status != graph::Status::Available || !count.is() || count.isText ||
        !count.list.empty() || count.number != double(growth.shapes.size()))
        throw std::invalid_argument("Placement requires a resolved growth report");
    if (cellId.empty() || !std::isfinite(widthM) || widthM <= 0 || canopyLimit < 0 || groundLimit < 0)
        throw std::invalid_argument("Supply a stable cell ID, positive width and nonnegative placement limits");

    std::array<int,2> left{canopyLimit,groundLimit}, tried{};
    const auto later = [&](const Stream& a, const Stream& b) {
        if (a.priority() != b.priority()) return a.priority() > b.priority();
        return growth.shapes[a.shape].lineageId > growth.shapes[b.shape].lineageId;
    };
    using Queue = std::priority_queue<Stream,std::vector<Stream>,decltype(later)>;
    std::array<Queue,2> streams{Queue(later),Queue(later)};
    const auto cell = graph::keyed(graph::keyed(1,"life.placement"),cellId);
    std::unordered_set<std::string_view> seen;
    const auto radiusOf = [revision](const GrowthShape& s) {
        return s.form == Form::Tuft ? std::max(tuftRadiusM,s.crownRadiusM)
                                    : s.crownRadiusM * (revision == 2 ? 1. : std::sqrt(s.meanAreaRatio));
    };
    CanopyDemand census;
    std::vector<std::pair<double,double>> crowns;
    double smallest = widthM;
    for (const auto& s : growth.shapes)
        if (s.stratum == Stratum::Canopy) smallest = std::min(smallest,radiusOf(s));
    for (std::size_t i=0; i<growth.shapes.size(); ++i) {
        const auto& s = growth.shapes[i];
        if (s.lineageId.empty() || !seen.insert(s.lineageId).second || !(s.fraction > 0 && s.fraction <= 1)
            || !std::isfinite(s.crownRadiusM) || s.crownRadiusM <= 0 || !(s.meanAreaRatio > 0 && s.meanAreaRatio <= 1))
            throw std::invalid_argument("Invalid lineage, projected cover or crown radius");
        const double radius = radiusOf(s);
        const double ratio = widthM / radius;
        const double expected = s.fraction * ratio * ratio / std::numbers::pi;
        if (!std::isfinite(expected)) throw std::invalid_argument("Placement density outside numeric range");
        const auto lineage = graph::keyed(graph::keyed(cell,nameOf(s.stratum)),s.lineageId);
        // Eligibility still follows density. Order eligible canopy roots
        // by projected cover so a thin crown cannot monopolize the cap.
        // The smallest crown keeps its prior priority relative to ground.
        const bool canopy = s.stratum == Stratum::Canopy;
        if (canopy && (demand || revision == habitatPlacementRevision))
            crowns.emplace_back(s.fraction, expected);
        const double scale = canopy ? smallest / radius : 1.;
        Stream stream{i,lineage,expected,scale*scale};
        if (stream.draw() < expected) streams[canopy ? 0 : 1].push(stream);
    }
    // Sum in canonical order even if a provider reorders its lineages.
    std::sort(crowns.begin(), crowns.end());
    for (const auto& [fraction, count] : crowns) {
        census.cover += fraction;
        census.expected += count;
    }
    if (revision == habitatPlacementRevision) {
        // Small crowns can imply hundreds of stems. Include the space needed
        // below and between adult crowns. Round once on the owning cell, so
        // neither the caller's prefix nor the camera can shift the draw.
        constexpr double growingAreaM2 = 256. / 12.; // 12 mature stems per 16 m square at full cover
        const double capacity = std::min(1.,census.cover) * widthM * widthM / growingAreaM2;
        const double draw = unit(graph::keyed(cell,"life.canopy-space/1"));
        left[0] = int(std::min(double(canopyLimit),std::floor(capacity + draw)));
    }
    census.limit = left[0];
    // The collision set includes accepted roots beyond the caller's caps.
    // Dropping detail in one layer must never move or reveal a different
    // stem in another. Stop once both requested prefixes are complete.
    std::vector<std::array<double,2>> occupied;
    std::vector<Placement> out;
    auto ready = [&](int layer) {
        return tried[layer] < candidatesPerLayer && !streams[layer].empty();
    };
    while (true) {
        const bool canopy = ready(0), ground = ready(1);
        if (!(left[0] && canopy) && !(left[1] && ground)) break;
        const int layer = !canopy || (ground && later(streams[0].top(),streams[1].top())) ? 1 : 0;
        auto& next = streams[layer];
        auto current = next.top();
        next.pop();
        const auto key = current.key();
        if (++tried[layer] < candidatesPerLayer) {
            ++current.slot;
            if (current.draw() < current.expected) next.push(current);
        }
        const double east = (unit(graph::mixed(key+1))-.5)*widthM;
        const double north = (unit(graph::mixed(key+2))-.5)*widthM;
        if (std::any_of(occupied.begin(),occupied.end(),[&](const auto& p) {
            const double x = east-p[0], y = north-p[1];
            return x*x + y*y < stemGapM*stemGapM;
        })) continue;
        occupied.push_back({east,north});
        if (!left[layer]) continue;
        --left[layer];
        out.push_back({"growth-1-" + std::to_string(key),current.shape,east,north,360*unit(graph::mixed(key+3))});
    }
    census.admitted = census.limit - left[0];
    if (demand) *demand = census;
    return out;
}

TuftDecision tuftDecision(double fineFraction, const std::string& candidateId) {
    if (candidateId.empty() || !(fineFraction >= 0 && fineFraction <= 1))
        throw std::invalid_argument("Tuft establishment requires a candidate ID and a fine soil fraction in [0, 1]");
    // Illustrative thresholds. Holding the candidate draw fixed makes
    // establishment monotone as penetrable ground becomes more abundant.
    constexpr double minimum = .18, sufficient = .50;
    const auto seed = graph::keyed(tuftEstablishmentRevision,"life.establishTuft");
    return {std::clamp((fineFraction-minimum)/(sufficient-minimum),0.,1.), unit(graph::keyed(seed,candidateId))};
}

bool establishTuft(double fineFraction, const std::string& candidateId) {
    return tuftDecision(fineFraction,candidateId).passes();
}

std::vector<bool> excludedRoots(std::span<const RootContact> roots) {
    for (const auto& r : roots)
        if (r.id.empty() || !std::isfinite(r.eastM) || !std::isfinite(r.northM))
            throw std::invalid_argument("Root contact requires a nonempty ID and finite coordinates");

    const auto seed = graph::keyed(rootContactRevision,"life.rootContact");
    const auto rank = [seed](const RootContact& r) {
        return std::tuple{r.stratum == Stratum::Ground,graph::keyed(seed,std::string(r.id)),r.id};
    };
    std::vector<bool> excluded(roots.size());
    std::vector<std::size_t> order(roots.size());
    std::iota(order.begin(),order.end(),std::size_t{0});
    std::sort(order.begin(),order.end(),[&](auto i, auto j) { return roots[i].eastM < roots[j].eastM; });

    // Sweep east. Index the active strip by north so even a long row along
    // a cell boundary only needs distance checks against nearby stems.
    std::set<std::pair<double,std::size_t>> strip;
    std::size_t first = 0;
    for (auto i : order) {
        const auto& a = roots[i];
        while (a.eastM - roots[order[first]].eastM >= stemGapM) {
            const auto j = order[first++];
            strip.erase({roots[j].northM,j});
        }
        for (auto it = strip.lower_bound({a.northM-stemGapM,0});
             it != strip.end() && it->first <= a.northM+stemGapM; ++it) {
            const auto j = it->second;
            const auto& b = roots[j];
            if (a.id == b.id || std::hypot(a.eastM-b.eastM,a.northM-b.northM) >= stemGapM) continue;
            excluded[rank(a) < rank(b) ? j : i] = true;
        }
        // A loss never removes a competitor from another root's neighbourhood.
        strip.emplace(a.northM,i);
    }
    return excluded;
}

std::vector<Shoot> spread(const std::vector<Stem>& stems, double widthM, std::size_t limit) {
    if (!(widthM > 0 && widthM <= 1e6))
        throw std::invalid_argument("Supply a bounded local patch in metres");
    constexpr double gap = .18;
    const double half = .5 * widthM;
    const auto inside = [half](double v) { return -half <= v && v < half; };
    const auto bin = [](double v) { return int(std::floor(v / gap)); };
    using Point = std::array<double,2>;
    std::map<std::pair<int,int>,std::vector<Point>> occupied;
    std::unordered_set<std::string_view> ids;
    struct Candidate { std::uint64_t order; Shoot shoot; };
    std::vector<Candidate> trials;
    for (std::size_t i=0; i<stems.size(); ++i) {
        const auto& stem = stems[i];
        if (stem.id.empty() || !ids.insert(stem.id).second || !inside(stem.eastM) || !inside(stem.northM)
            || !(stem.fraction >= 0 && stem.fraction <= 1) || !std::isfinite(stem.tuftHeightM)
            || stem.tuftHeightM < 0 || (stem.fraction > 0 && !stem.tuftHeightM) || stem.quarterTurns > 3)
            throw std::invalid_argument("Invalid stem, position or tuft growth");
        occupied[{bin(stem.eastM),bin(stem.northM)}].push_back({stem.eastM,stem.northM});
        if (!stem.fraction) continue;
        const auto seed = graph::keyed(graph::keyed(1,"life.spread"),stem.id);
        // Illustrative dispersal kernel. Uniform area trials attenuate
        // towards the margin. Local lineage cover controls recruitment.
        const double reach = std::clamp(4 * stem.tuftHeightM, .65, 1.65);
        const double density = std::min(1.,std::sqrt(8 * stem.fraction));
        for (int slot=0; slot<8; ++slot) {
            const auto key = graph::mixed(seed+slot);
            auto draw = [key](int j) { return unit(graph::mixed(key+j)); };
            const double r = std::sqrt(draw(1));
            if (draw(2) >= density*(1-r)) continue;
            const double angle = 2*std::numbers::pi*draw(3);
            double dx = r*reach*std::cos(angle), dz = r*reach*std::sin(angle);
            for (unsigned turn=0; turn<stem.quarterTurns; ++turn) {
                const double old = dx;
                dx = -dz;
                dz = old;
            }
            const double x = stem.eastM + dx, z = stem.northM + dz;
            if (!inside(x) || !inside(z)) continue;
            const double h = stem.tuftHeightM * (.58+.36*draw(4)) * (1-.28*r);
            const double turn = 360*draw(5) + 90*stem.quarterTurns;
            trials.push_back({key,{"shoot-1-"+std::to_string(key),i,x,z,h,turn>=360 ? turn-360 : turn}});
        }
    }
    // A fixed priority gives the same winners across cell boundaries,
    // regardless of traversal order. A lower limit takes a prefix.
    std::sort(trials.begin(),trials.end(),[](const auto& a,const auto& b) { return a.order < b.order; });
    std::vector<Shoot> out;
    for (auto& candidate : trials) {
        if (out.size() == limit) break;
        const double x = candidate.shoot.eastM, z = candidate.shoot.northM;
        const int a = bin(x), b = bin(z);
        bool crowded = false;
        for (int i=a-1; i<=a+1 && !crowded; ++i) for (int j=b-1; j<=b+1; ++j) {
            const auto it = occupied.find({i,j});
            if (it == occupied.end()) continue;
            for (const auto& p : it->second)
                if ((p[0]-x)*(p[0]-x)+(p[1]-z)*(p[1]-z) < gap*gap) crowded = true;
        }
        if (crowded) continue;
        occupied[{a,b}].push_back({x,z});
        out.push_back(std::move(candidate.shoot));
    }
    return out;
}
namespace {
// Quintic value interpolation and its analytic gradient in lattice units.
// Attenuate the fine band on steep parts of the broad field. The gradient
// is a property of this population pattern, not measured terrain slope.
struct Field { double value = 0, dx = 0, dz = 0; };
Field field(std::uint64_t seed, double x, double z) {
    const auto ix = std::int64_t(std::floor(x)), iz = std::int64_t(std::floor(z));
    auto smooth = [](double t) { return t*t*t*(10+t*(6*t-15)); };
    auto slope = [](double t) { return 30*t*t*(1-t)*(1-t); };
    x -= ix;
    z -= iz;
    const double u = smooth(x), v = smooth(z);
    Field out;
    for (int i=0; i<2; ++i) for (int j=0; j<2; ++j) {
        const double sample = unit(graph::mixed(graph::mixed(seed ^ std::uint64_t(ix+i)) ^ std::uint64_t(iz+j)));
        const double wx = i ? u : 1-u, wz = j ? v : 1-v;
        out.value += wx*wz*sample;
        out.dx += (i ? 1 : -1)*slope(x)*wz*sample;
        out.dz += (j ? 1 : -1)*slope(z)*wx*sample;
    }
    return out;
}
} // namespace

Stand stand(const Shoot& shoot, const std::string& patchId, double viableHeightM, double groundCover) {
    // A stand can share a continuous field across many local spread
    // windows. At 1e9 m even the rotated fine band fits an int64 lattice.
    if (shoot.id.empty() || patchId.empty() || !(std::abs(shoot.eastM)<=1e9 && std::abs(shoot.northM)<=1e9)
        || !(groundCover>0 && groundCover<=1) || !std::isfinite(viableHeightM)
        || !(shoot.heightM>0 && shoot.heightM<=viableHeightM))
        throw std::invalid_argument("Stand requires a supported shoot and positive cover");
    const auto seed = graph::keyed(graph::keyed(1,"life.stand"),patchId);
    const double x = shoot.eastM, z = shoot.northM;
    const auto broad = field(seed,x/5,z/5);
    const auto fine = field(graph::mixed(seed),(.8*x+.6*z)/1.25,(.8*z-.6*x)/1.25);
    const double edge = broad.dx*broad.dx + broad.dz*broad.dz;
    const double vigor = std::clamp(broad.value + .44*(fine.value-.5)/(1+3*edge),0.,1.);
    const double fill = std::clamp(std::sqrt(groundCover) + 1.2*(vigor-.4),0.,1.);
    const double maturity = .35 + .57*vigor;
    return {std::lerp(shoot.heightM,viableHeightM,maturity),unit(graph::keyed(seed,shoot.id)) < fill};
}

} // namespace botanist
