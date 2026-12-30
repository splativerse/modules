#include "plantae_input.h"
#include <life/plantae_growth.h>
#include <algorithm>
#include <cmath>
#include <set>

using namespace life::plantae;

static Recipe meadow() {
    return {.reproduction=Reproduction::Flowers, .stature=.55, .habit=53,
            .forks=22, .spread=57, .support=22, .blade=38};
}

static void checkTree(const Snapshot& plant) {
    std::set<BirthKey> keys;
    for (int i = 0; i < int(plant.axes.size()); ++i) {
        const auto& a = plant.axes[i];
        CHECK(keys.insert(a.site.key).second);
        CHECK(a.site.parent < i && a.order >= 0 && a.order <= 3);
        CHECK(a.points.size() >= 2 && a.radii.size() == a.points.size());
        for (const auto& r : a.radii) CHECK(r > 0 && std::isfinite(r));
        for (const auto& v : a.points) CHECK(std::isfinite(v.x + v.y + v.z));
        if (a.order == 0) CHECK(!a.shed);
        if (a.site.parent >= 0) {
            const auto& parent = plant.axes.at(a.site.parent);
            CHECK(a.points.front() == parent.points.at(a.site.node));
            CHECK(!parent.shed || a.shed);
            CHECK(!parent.dead || a.dead);
            for (int j = 0; j < a.order; ++j)
                CHECK(a.site.key.path[j] == parent.site.key.path[j]);
        }
    }
    auto attachment = [&](const Attachment& site, bool visible) {
        CHECK(keys.insert(site.key).second);
        const auto& axis = plant.axes.at(site.parent);
        CHECK(site.node > 0 && site.node < int(axis.points.size()));
        CHECK(site.key.path == axis.site.key.path);
        CHECK(!visible || !axis.dead);
    };
    for (const auto& b : plant.blades) {
        attachment(b.site, !b.shed);
        CHECK(b.length > 0 && b.halfWidth > 0);
    }
    for (const auto& b : plant.buds) {
        attachment(b.site, b.visible);
        CHECK(b.size > 0);
    }
}

static void sameBirths(const Snapshot& a, const Snapshot& b) {
    CHECK(a.rootId == b.rootId);
    CHECK(a.axes.size() == b.axes.size() && a.blades.size() == b.blades.size() && a.buds.size() == b.buds.size());
    for (size_t i = 0; i < a.axes.size(); ++i) {
        CHECK(a.axes[i].site == b.axes[i].site);
        CHECK(a.axes[i].points == b.axes[i].points && a.axes[i].radii == b.axes[i].radii);
    }
    for (size_t i = 0; i < a.blades.size(); ++i) CHECK(a.blades[i].site == b.blades[i].site);
    for (size_t i = 0; i < a.buds.size(); ++i) CHECK(a.buds[i].site == b.buds[i].site);
}

static void checkReplay() {
    auto p = meadow();
    p.deciduous = 100;
    const auto summer = grow("root", p);
    checkTree(summer);
    CHECK(summer.axes.size() == 13 && summer.blades.size() == 151 && summer.buds.size() == 9);
    CHECK(std::abs(summer.axes.back().points.back().x - .22626911104119493) < 1e-12);
    CHECK(std::abs(summer.blades.front().length - .17333965088622766) < 1e-12);
    p.reproduction = Reproduction::Berries;
    const auto fruit = grow("root", p);
    CHECK(fruit.buds == summer.buds && fruit.axes == summer.axes && fruit.blades == summer.blades);
    p.orbit = 270;
    const auto winter = grow("root", p);
    sameBirths(summer, winter);
    CHECK(std::ranges::all_of(winter.blades, &Blade::shed));
    CHECK(std::ranges::none_of(winter.buds, &Bud::visible));
    CHECK(std::ranges::none_of(winter.axes, &Axis::dead));
    p.dieback = 100;
    p.retention = 0;
    const auto dead = grow("root", p);
    checkTree(dead);
    sameBirths(summer, dead);
    CHECK(std::ranges::count_if(dead.axes, &Axis::shed) == 9);
    const auto restored = grow("root", summer.recipe);
    CHECK(restored.axes == summer.axes && restored.blades == summer.blades && restored.buds == summer.buds);
    sameBirths(summer, grow("root", summer.recipe, {0, -.5}, Resources{}));
    bool refused = false;
    try { grow("", p); } catch (const std::invalid_argument&) { refused = true; }
    CHECK(refused);
}

// Only the reference view uses compacted parent indices.
static void observe(const Recipe& p) {
    const auto s = grow("sample", p);
    checkTree(s);
    std::array<int,4> orders{};
    std::vector<int> compact;
    int count = 0, attached = 0;
    Vec3 tip{};
    for (const auto& a : s.axes) {
        compact.push_back(a.shed ? -1 : count++);
        if (a.shed) continue;
        ++orders[a.order];
        attached += a.dead && a.order > 0;
        tip = a.points.back();
    }
    const auto blades = std::ranges::count_if(s.blades, &Blade::shed);
    const auto buds = std::ranges::count_if(s.buds, &Bud::visible);
    for (int n : orders) std::cout << n << ' ';
    std::cout << attached << ' ' << s.axes.size()-count << ' ' << blades << ' '
              << s.blades.size()-blades << ' ' << buds << ' ' << tip.x << ' ' << tip.y << ' ' << tip.z;
    for (const auto& b : s.blades) if (!b.shed) {
        std::cout << ' ' << compact.at(b.site.parent) << ' ' << b.site.node << ' ' << b.length
                  << ' ' << b.halfWidth << ' ' << b.bend << ' ' << b.twist;
        break;
    }
    for (const auto& b : s.buds) if (b.visible) {
        const auto& v = s.axes[b.site.parent].points[b.site.node];
        std::cout << ' ' << v.x << ' ' << v.y << ' ' << v.z;
        break;
    }
    std::cout << '\n';
}

int main(int argc, char**) try {
    checkReplay();
    if (argc > 1) replay(observe);
    return 0;
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
