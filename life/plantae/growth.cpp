#include <life/plantae_growth.h>
#include "architecture.h"
#include "vector.h"
#include <algorithm>
#include <cmath>
#include <numbers>
#include <stdexcept>
#include <utility>

namespace life::plantae {
namespace {

constexpr double golden = 2.39996323;
constexpr Vec3 up{0, 1, 0}, right{1, 0, 0};
using std::numbers::pi;

// Mulberry32. Keep the integer draw for independent child streams.
struct Stream {
    std::uint32_t state;
    std::uint32_t next() {
        state += 0x6d2b79f5u;
        auto t = (state ^ (state >> 15)) * (state | 1u);
        t ^= t + (t ^ (t >> 7)) * (t | 61u);
        return t ^ (t >> 14);
    }
    double operator()() { return next() * 0x1p-32; }
};

using namespace detail;
double unit(double x) { return std::clamp(x, 0., 1.); }
template<class T>
T mix(T a, T b, double t) { return a + (b-a)*t; }
Vec3 normalized(Vec3 a) {
    const double length = std::sqrt(a.x*a.x + a.y*a.y + a.z*a.z);
    return length == 0 ? a : a*(1/length);
}
Vec3 side(Vec3 dir, Vec3 reference, double angle) {
    const auto v = normalized(cross(dir, reference));
    return v*std::cos(angle) + cross(dir, v)*std::sin(angle);
}
Vec3 around(Vec3 dir, double angle, double azimuth) {
    const auto v = side(dir, std::abs(dir.y) < .95 ? up : right, azimuth);
    return normalized(v*std::sin(angle) + dir*std::cos(angle));
}
Vec3 tangent(const Axis& axis, int node) {
    return normalized(axis.points[node] - axis.points[node-1]);
}

struct Growth {
    Snapshot& plant;
    const Recipe& p;
    const Expression& e;
    const int roots, maxOrder;
    const double phase, barrel;
    Vec3 green{}, bark{};

    Growth(Snapshot& snapshot, double angle)
        : plant(snapshot), p(plant.recipe), e(plant.expression),
          roots(1 + int(std::round(12 * std::pow(1 - e.habit, 2)))),
          maxOrder(e.branch < .09 ? 0 : e.branch < .32 ? 1 : e.branch < .59 ? 2 : 3),
          phase(angle),
          barrel(std::pow(e.succulent, 10) * (1 - .84 * heightFactor())) {}

    void pigmentFromConditions() {
        constexpr unsigned pigments[] = {5472556, 12741659, 9451351, 4405076};
        green = linear(pigments[int(p.pigment)]);
        if (p.pigment == Pigment::Chlorophyll) {
            green = mix(green, linear(0x185744), unit((.48 - e.blade)*2 + e.submerged*.8));
            green = mix(green, linear(0x879c76), unit((1 - e.warmth)*.65 + (1 - heightFactor())*.35));
        }
        green = mix(green, linear(0xbd8435), .68 * (1 - e.structuralWater) * (1 - e.submerged));
        bark = mix(green, linear(0x713f27), unit(e.wood*1.6 - .44));
        bark = mix(mix(bark, linear(0x35764b), unit(e.succulent*1.45)), linear(0xb78a6b), e.bottle);
    }

    double heightFactor() const { return unit((std::log10(p.stature) + 1.6) / 3.6); }

    void primaries(Stream& draws) {
        const bool clone = p.extension == Extension::Rhizome || p.extension == Extension::Runner;
        if (clone) {
            Axis connector{};
            connector.site = {{{}, Part::Connector}, -1, 0};
            connector.color = bark;
            const double y = p.extension == Extension::Rhizome ? -.075 : .012;
            if (roots == 1) connector.points.push_back(Vec3{-.27, y, 0} * e.reach);
            for (int i = 0; i < roots; ++i) {
                const double x = (i - (roots-1)*.5)*.37;
                connector.points.push_back(Vec3{x, y, .14*std::sin(phase + i*1.4)} * e.reach);
            }
            connector.radii.assign(connector.points.size(), .018 * e.reach);
            plant.axes.push_back(std::move(connector));
        }
        const double radius = p.extension == Extension::Twining ? .006 :
            .006 + .019*e.wood + .018*(1-e.blade)*(1-e.wood) + .085*e.storage*e.storage + .21*barrel;
        for (int i = 0; i < roots; ++i) {
            const double angle = phase + golden * i;
            const double tilt = (1-e.lift) * (clone ? .4 : 1.56) * (.56 + .58*draws());
            const Vec3 dir{std::sin(tilt)*std::cos(angle), std::cos(tilt), std::sin(tilt)*std::sin(angle)};
            const double length = e.reach * (i == 0 ? 1 : .53 + .49*draws());
            const int node = clone ? (roots == 1 ? 1 : i) : 0;
            shoot(clone ? 0 : -1, node, 0, i, dir, length, length*radius, {draws.next()});
        }
    }

    void shoot(int parent, int node, int order, int ordinal, Vec3 dir, double length,
               double radius, Stream draws) {
        Axis axis{};
        axis.site = {{{}, Part::Shoot}, parent, node};
        Vec3 origin{};
        if (parent >= 0) {
            const auto& base = plant.axes[parent];
            origin = base.points[node];
            axis.site.key.path = base.site.key.path;
        }
        axis.site.key.path.at(order) = std::uint8_t(ordinal + 1);
        axis.order = order;
        axis.color = mix(bark, green, unit(order*.24 + (1-e.wood)*.44));
        axis.ribs = order < 2 ? e.succulent : 0;
        const bool climbing = order == 0 && p.extension == Extension::Twining;
        const int count = climbing ? 56 : order == 0 ? 18 : order == 1 ? 10 : 5;
        axis.points.reserve(count+1);
        axis.radii.reserve(count+1);
        axis.points.push_back(origin);
        axis.radii.push_back(radius);
        const double wave = draws()*6.28;
        const double wobble = (.055 + .21*(1-e.wood)) * (order ? 1 : 1-e.habit*.73) * (1-.92*e.storage);
        for (int i = 1; i <= count; ++i) {
            const double t = double(i)/count;
            const double bend = draws()*wobble;
            dir = around(dir, bend, draws()*6.28);
            dir.y += order ? .045*e.lift - .02 : .055*(e.lift-.43) - .064*t*(1-e.wood);
            dir.x += e.submerged*.16*std::cos(t*7 + wave);
            dir.z += e.submerged*.07*std::sin(t*9 + wave);
            if (order == 1) dir.y += e.succulent*(i < 3 ? .025 : .54);
            dir = normalized(dir);
            Vec3 next = axis.points.back() + dir*(length/count);
            next.y = std::max(next.y, std::min(radius*(1-.9*t), length/count*.5));
            if (climbing) {
                const double angle = t*6*pi;
                next = origin + Vec3{.044*(std::cos(angle)-1), .67*t, .044*std::sin(angle)}*length;
            }
            axis.points.push_back(next);
            double taper = (.07 + .93*std::pow(1-t, .79)) * (i == 1 && !order ? 1.09 : 1);
            if (order < 2) {
                const double tube = 1 - .08*t - .88*std::pow(t, 14) + barrel*.8*std::sin(pi*t);
                taper = mix(taper, tube, unit(1.6*e.succulent));
                if (!order) taper = mix(taper, 1 - .21*t - .75*std::pow(t, 10), e.bottle);
            }
            axis.radii.push_back(radius*taper);
        }

        // Recursion can reallocate the axis list. Keep the index across children.
        const int index = int(plant.axes.size());
        plant.axes.push_back(std::move(axis));
        const double capacity = order == 0 ? (7 + 24*e.habit*e.habit)/std::sqrt(roots) : order == 1 ? 6 : 3.2;
        const int children = order < maxOrder ?
            int(std::floor(capacity*e.branch*(1-.64*e.bottle)*(1-.5*e.succulent) + draws() + .72)) : 0;
        const double start = order ? .13 : mix(.06 + .32*e.wood*e.habit, .84, e.bottle);
        const double turn = wave + phase;
        for (int i = 0; i < children; ++i) {
            const double f = (i + .3 + .38*draws())/children;
            const double pos = mix(start, order ? .96 : .96 - .37*e.succulent, f);
            const int j = std::clamp(int(std::round(count*pos)), 1, count-1);
            const double angle = (.23 + e.spread*1.34)*(.85 + .32*draws())*(1-.29*f);
            auto child = around(tangent(plant.axes[index], j), angle, turn + i*golden + .39*draws());
            child.y = mix(std::max(child.y, -.22), .12 + .2*f, order ? 0 : e.bottle);
            const double envelope = mix(.5 + .53*std::sin(f*2.7 + .24), 1.01 - .86*f, unit((e.habit-.72)*3.58));
            const double ratio = order ? .32 + .23*draws() : (.77 - .54*std::pow(e.habit, 3))*(.77 + .46*draws());
            const double size = length * (order ? ratio*envelope :
                mix(mix(ratio*envelope, .44, e.bottle), .9 - .47*f, e.succulent));
            const double r = plant.axes[index].radii[j];
            const double arm = mix(std::min(r*.59, size*(.019 + .008*e.wood)),
                                   r*(.66 - .45*e.bottle), order ? 0 : e.storage);
            shoot(index, j, order+1, i, normalized(child), size, arm, {draws.next()});
        }
        if (e.blade > 0 && !(children > 2 && order < maxOrder-1))
            blades(index, length, turn, children == 0, climbing, draws);
    }

    void blades(int index, double length, double turn, bool tip, bool climbing, Stream& draws) {
        const auto& axis = plant.axes[index];
        const int count = int(axis.points.size()) - 1;
        const int amount = e.succulent > .32 || climbing ? count*2 :
            tip ? int(std::round((5 + e.potentialEnergy*8)*(1.37 - .52*e.blade))) : 4;
        const double spray = e.reach*(.049 + .042*e.potentialEnergy)*(.7 + .3*e.wood);
        const double width = (.035 + .32*std::pow(e.width, 1.54) + .085*e.wood*e.habit)*(1-.69*e.submerged);
        for (int k = 0; k < amount; ++k) {
            const double f = mix(tip || e.succulent > .32 ? .13 : .69, 1., double(k+1)/amount);
            const int node = int(std::ceil(f*count));
            auto dir = around(tangent(axis, node), (1.46-.94*f)*(.78+.4*draws()), turn + golden*k);
            dir.y = mix(std::max(-.38, dir.y), .75, e.submerged*.64);
            dir = normalized(dir);
            const auto across = side(dir, std::abs(dir.y) > .98 ? right : up, (draws()-.5)*1.48);
            const double scale = (.65 + .58*draws())*(1.24-.5*f);
            const double normal = std::max(spray, length*(.32+.36*e.blade+.36*e.submerged))*scale*(tip ? 1 : .49);
            const double len = climbing ? length*.097*scale :
                mix(normal, e.reach*.067*scale, unit(2.1*e.succulent));
            auto color = green*(.28 + draws()*.73 + f*.24);
            if (p.pigment == Pigment::Chlorophyll)
                color = mix(color, linear(0xb7d934), .09*f*f*f*draws());
            const double bend = (.18 + .39*draws())*(1-e.wood*.7)*(1-1.55*e.submerged);
            Attachment site{{axis.site.key.path, Part::Blade, std::uint8_t(k)}, index, node};
            plant.blades.push_back({site, dir, across, len, len*width, bend, draws()*2-1, color});
        }
    }

    void buds() {
        if (p.reproduction == Reproduction::None) return;
        std::vector<bool> terminal(plant.axes.size(), true);
        for (const auto& a : plant.axes)
            if (a.site.parent >= 0) terminal[a.site.parent] = false;
        std::vector<int> tips;
        for (int i = 0; i < int(terminal.size()); ++i)
            if (terminal[i]) tips.push_back(i);
        // Adjacent sample intervals can select the same terminal shoot.
        std::vector<std::uint8_t> nextBud(plant.axes.size());
        Stream draws{p.seed ^ 0x8174u};
        const int count = std::min(56, int(tips.size()));
        for (int i = 0; i < count; ++i) {
            const int index = tips[int((i + draws())*tips.size()/count)];
            const auto& axis = plant.axes[index];
            const int last = int(axis.points.size()) - 1;
            const double size = e.reach*(.044 + .11/std::sqrt(count))*(.8 + .4*draws());
            if (p.extension == Extension::Twining && axis.order == 0) {
                for (int node = 6; node <= last; node += 6) {
                    const double angle = node*6*pi/last;
                    const auto radial = normalized({std::cos(angle), .12, std::sin(angle)});
                    Attachment site{{axis.site.key.path, Part::Bud, nextBud[index]++}, index, node};
                    plant.buds.push_back({site, radial, e.reach*.044, angle});
                }
            } else {
                const auto dir = normalized(mix(tangent(axis, last), up, .52));
                Attachment site{{axis.site.key.path, Part::Bud, nextBud[index]++}, index, last};
                plant.buds.push_back({site, dir, size, draws()*6.28});
            }
        }
    }

    // All parts already have birth keys. Even a detached descendant advances
    // the condition stream so changing retention cannot move later decisions.
    void condition() {
        Stream draws{p.seed ^ 0x92353u};
        const double damage = p.dieback/100;
        for (auto& axis : plant.axes) {
            const int parent = axis.site.parent;
            const Axis* base = parent < 0 ? nullptr : &plant.axes[parent];
            const double level = base ? double(axis.site.node)/(base->points.size()-1) : 1;
            const double threshold = axis.order == 1 ? .68*level + .32*draws() : .55 + .45*draws();
            const double release = std::pow(draws(), 1./std::max(1, axis.order));
            axis.dead = damage == 1 || (base && base->dead) || (axis.order > 0 && damage > threshold);
            axis.shed = base && (base->shed || (axis.order > 0 && axis.dead && release >= p.retention/100));
            if (axis.dead && !axis.shed) axis.color = linear(axis.order ? 0x88745e : 0x776859);
        }
        const auto& s = e.season;
        const auto tint = linear(s.autumn ? 0xd55d13 : 0x9fbb3f);
        for (auto& blade : plant.blades) {
            const auto& parent = plant.axes[blade.site.parent];
            const double rank = draws();
            blade.shed = parent.dead || rank < s.loss || (parent.order == 0 && rank < damage);
            if (blade.shed) continue;
            blade.color = mix(blade.color, tint, s.transition*(p.deciduous/100)*(.47 + .5*rank));
            blade.color = blade.color*(1 - .32*s.rest);
        }
        for (auto& bud : plant.buds)
            bud.visible = !plant.axes[bud.site.parent].dead && s.rest < .85;
    }
};

} // namespace

Snapshot grow(std::string rootId, const Recipe& p, Resources current, std::optional<Resources> history) {
    if (rootId.empty()) throw std::invalid_argument("rootId");
    Snapshot plant{std::move(rootId), p, current, history, express(p, current, history), {}, {}, {}};
    Stream draws{p.seed};
    Growth growth(plant, draws()*pi*2);
    growth.pigmentFromConditions();
    growth.primaries(draws);
    growth.buds();
    growth.condition();
    return plant;
}

Snapshot detail::herbSkeleton(const std::string& lineageId) {
    // A fixed byte fold keeps the morphology stream independent of the host,
    // placement and the implementation of std::hash.
    std::uint32_t seed = 2166136261u;
    for (unsigned char c : lineageId) seed = (seed ^ c)*16777619u;
    Stream traits{seed ^ 0x71b82c53u};
    Snapshot plant{};
    plant.rootId = lineageId;
    auto& p = plant.recipe;
    p.seed = traits.next();
    p.stature = 1;
    p.pigment = Pigment::Chlorophyll;
    p.extension = Extension::Upright;
    p.reproduction = Reproduction::Flowers;

    // One primary, one terminal flower. These dimensionless shape controls
    // bypass express(), seasonal conditioning and all habitat inputs.
    auto& e = plant.expression;
    e.habit = .82 + .16*traits();
    e.wood = .10 + .19*traits();
    e.blade = .16 + .41*traits();
    e.width = e.blade*(.75 + .35*traits());
    e.reach = 1;
    e.lift = .87 + .12*traits();
    e.potentialEnergy = .2 + .8*traits(); // foliage density control only
    Stream draws{p.seed};
    Growth growth(plant, draws()*pi*2);
    growth.green = mix(linear(0x33763c),linear(0x85a636),traits());
    growth.bark = mix(growth.green,linear(0x71542c),traits()*.45);
    growth.primaries(draws);
    growth.buds();
    // Reserve the top four internodes for the terminal flower. Even an
    // upturned blade must end below the downward edge of a tilted petal.
    const auto& stem = plant.axes.front();
    const auto& bud = plant.buds.front();
    const auto& axis = bud.direction;
    // The petal extends one size radially and at most .48 across.
    const double drop = std::hypot(1.,.48)*std::hypot(axis.x,axis.z)*bud.size;
    const double ceiling = stem.points.back().y - drop - .055*e.reach;
    const double compactness = .48 + .36*traits();
    for (auto& blade : plant.blades) {
        blade.site.node = int(std::round(double(blade.site.node)*(bud.site.node-4)/bud.site.node));
        const double room = ceiling - stem.points[blade.site.node].y;
        if (!(room > 0)) throw std::logic_error("Missing space for flowering stem");
        // Bending lowers the midrib. A twisted edge can rise by the
        // combined blade half-width and its maximum .36-width curl.
        const double rise = blade.length*std::max(0.,blade.direction.y) + std::hypot(1.,.36)*blade.halfWidth;
        const double scale = std::min(compactness,room/rise);
        blade.length *= scale;
        blade.halfWidth *= scale;
    }
    return plant;
}

} // namespace life::plantae
