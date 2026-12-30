#include "plantae_input.h"
#include <life/plantae_geometry.h>
#include <algorithm>
#include <cmath>

using namespace life::plantae;

static void checkMesh(const Snapshot& s, const CompiledPlant& p) {
    CHECK(p.rootId == s.rootId && p.recipe == s.recipe);
    const auto& g = p.geometry;
    CHECK(g.colors.size() == g.translucency.size() && g.colors.size() == p.tissues.size());
    CHECK(g.colors.size() <= 256 && !g.colors.empty());
    for (auto rgb : g.colors) for (float x : rgb) CHECK(x >= 0 && x <= 1);
    for (std::size_t i=0; i<p.tissues.size(); ++i) if (p.tissues[i] == Tissue::Spine) {
        const auto rgb = g.colors[i];
        CHECK(rgb[0] > rgb[1] && rgb[1] > rgb[2]);
    }
    for (float t : g.translucency) CHECK(t >= 0 && t <= 1);
    CHECK(g.triangles.size() == g.materials.size() && g.materials.size() == p.normals.size());
    double top = 0, radius = 0;
    for (auto v : g.vertices) {
        for (float x : v) CHECK(std::isfinite(x));
        top = std::max(top,double(v[1]));
        radius = std::max(radius,std::hypot(double(v[0]),double(v[2])));
    }
    CHECK(g.heightM == top && g.radiusM == radius && top > 0 && radius > 0);
    for (std::size_t i=0; i<g.triangles.size(); ++i) {
        CHECK(g.materials[i] < g.colors.size());
        const auto [a,b,c] = g.triangles[i];
        const auto& u = g.vertices.at(a);
        const auto& v = g.vertices.at(b);
        const auto& w = g.vertices.at(c);
        const auto n = p.normals[i];
        double area = 0;
        for (int j=0; j<3; ++j) {
            const int k=(j+1)%3, l=(j+2)%3;
            area += n[j]*((double(v[k])-u[k])*(double(w[l])-u[l]) - (double(v[l])-u[l])*(double(w[k])-u[k]));
        }
        CHECK(area > 0 && std::abs(std::hypot(n[0],n[1],n[2])-1) < 1e-6);
    }
    std::size_t index=0, face=0;
    auto span = [&](const Attachment& site, bool visible) {
        const auto& organ = p.organs.at(index++);
        CHECK(organ.site == site && organ.firstTriangle == face);
        CHECK((organ.triangleCount > 0) == visible);
        face += organ.triangleCount;
    };
    for (const auto& a : s.axes) span(a.site,!a.shed);
    for (const auto& b : s.blades) span(b.site,!b.shed);
    for (const auto& b : s.buds) span(b.site,b.visible);
    CHECK(index == p.organs.size() && face == g.triangles.size());
}

static void meadow() {
    Recipe recipe{.reproduction=Reproduction::Flowers, .stature=.55, .habit=53,
                  .forks=22, .spread=57, .support=22, .blade=38};
    const auto s = grow("meadow", recipe);
    const auto p = compile(s);
    checkMesh(s,p);
    CHECK(p.organs.size() == 13+151+9 && p.geometry.triangles.size() == 9931);
    CHECK(p.organs[13].firstTriangle == 2960 && p.organs[13].triangleCount == 20);
    CHECK(p.organs.back().triangleCount == 439);
    CHECK(p.geometry.heightM > .3 && p.geometry.heightM < .75);
    CHECK(p.geometry.radiusM > .36 && p.geometry.radiusM < .8);
    const auto& g = p.geometry;
    auto count = [&](Tissue tissue) {
        return std::ranges::count_if(g.materials,[&](auto m){ return p.tissues[m] == tissue; });
    };
    CHECK(count(Tissue::Blade) == 3020 && count(Tissue::Petal) == 9*9*24);
    CHECK(count(Tissue::Pollen) == 9*(48+7*25));
    const auto i = p.organs[13].firstTriangle;
    CHECK(p.normals[i] != p.normals[i+10]);
    const auto& base = g.vertices.at(g.triangles.at(i)[0]);
    const auto& blade = s.blades.front();
    const auto& origin = s.axes[blade.site.parent].points[blade.site.node];
    CHECK(base[0] == float(origin.x) && base[1] == float(origin.y) && base[2] == float(origin.z));
    const auto& tip = g.vertices.at(g.triangles.at(i+19)[2]);
    CHECK(tip[0] == float(origin.x + blade.length*blade.direction.x));
    CHECK(tip[1] == float(origin.y + blade.length*blade.direction.y - blade.length*blade.bend));

    recipe.orbit = 270;
    recipe.deciduous = 100;
    const auto winter = grow(s.rootId, recipe);
    const auto bare = compile(winter);
    checkMesh(winter,bare);
    CHECK(bare.geometry.triangles.size() == 2960 && bare.organs.size() == p.organs.size());
    for (std::size_t j=0; j<p.organs.size(); ++j) CHECK(bare.organs[j].site == p.organs[j].site);
    const auto stressed = compile(grow("root",s.recipe,{.6,-.2},Resources{.8,-.1}));
    CHECK(stressed.history && stressed.history->transmission == .8 && stressed.current.waterDelta == -.2);
    const auto restored = compile(grow(stressed.rootId,stressed.recipe,stressed.current,stressed.history));
    CHECK(stressed.organs == restored.organs && stressed.normals == restored.normals);
    CHECK(stressed.geometry.vertices == restored.geometry.vertices && stressed.geometry.triangles == restored.geometry.triangles);
    CHECK(stressed.geometry.colors == restored.geometry.colors && stressed.geometry.materials == restored.geometry.materials);
    CHECK(stressed.geometry.translucency == restored.geometry.translucency && stressed.tissues == restored.tissues);
}

static void observe(const Recipe& recipe) {
    auto s = grow("plant", recipe);
    auto p = compile(s);
    checkMesh(s,p);
    std::array<int,6> counts{};
    for (const auto& part : p.organs) {
        // A fruit's stem belongs to the reproductive group in the fixture.
        if (part.site.key.part == Part::Bud) {
            counts[5] += int(part.triangleCount);
            continue;
        }
        for (auto i=part.firstTriangle; i<part.firstTriangle+part.triangleCount; ++i) {
            const auto t = p.tissues[p.geometry.materials[i]];
            ++counts[t == Tissue::Stem ? 0 : t == Tissue::DeadWood ? 1 : t == Tissue::Connector ? 2 :
                     t == Tissue::Spine ? 3 : 4];
        }
    }
    for (auto n : counts) std::cout << n << ' ';
    std::cout << '\n';
}

int main(int argc, char**) try {
    meadow();
    if (argc > 1) replay(observe);
    return 0;
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
