#include "plantae_input.h"
#include <life/plantae_geometry.h>
#include <algorithm>
#include <cmath>
#include <limits>
#include <set>

using namespace life::plantae;

static double check(const FloweringHerb& h, double height) {
    const auto& g = h.geometry;
    CHECK(std::abs(g.heightM-height) < 1e-6 && g.trunkRadiusM == 0);
    CHECK(g.radiusM > 0 && g.radiusM <= .30*height + 1e-7);
    CHECK(g.colors.size() == 4 && g.translucency.size() == 4 && h.tissues.size() == 4);
    CHECK(g.triangles.size() == g.materials.size() && g.materials.size() == h.normals.size());
    CHECK(g.triangles.size() <= 1250);
    std::set<Tissue> seen;
    for (auto m : g.materials) seen.insert(h.tissues.at(m));
    for (auto t : {Tissue::Stem,Tissue::Blade,Tissue::Petal,Tissue::Pollen}) CHECK(seen.contains(t));
    CHECK(h.organs.front().site.parent == -1 && h.organs.front().site.key.part == Part::Shoot);
    CHECK(h.organs.back().site.key.part == Part::Bud);
    for (std::size_t j=1; j<h.organs.size(); ++j)
        CHECK(h.organs[j].site.parent == 0 && h.organs[j].triangleCount > 0);
    double radius=0, top=0;
    for (auto v : g.vertices) {
        for (float x : v) CHECK(std::isfinite(x));
        top = std::max(top,double(v[1]));
        radius = std::max(radius,std::hypot(double(v[0]),double(v[2])));
    }
    CHECK(top == g.heightM && radius == g.radiusM);
    for (auto n : h.normals) CHECK(std::abs(std::hypot(n[0],n[1],n[2])-1) < 1e-6);
    // Check emitted sheets, including curled edges, against both petals and pollen.
    double highestLeaf=0, lowestBloom=height;
    for (std::size_t i=0; i<g.triangles.size(); ++i) {
        const auto tissue = h.tissues[g.materials[i]];
        for (auto v : g.triangles[i]) {
            const double y = g.vertices.at(v)[1];
            if (tissue == Tissue::Blade) highestLeaf = std::max(highestLeaf,y);
            if (tissue == Tissue::Petal || tissue == Tissue::Pollen) lowestBloom = std::min(lowestBloom,y);
        }
    }
    CHECK(lowestBloom-highestLeaf >= .04*height);
    return lowestBloom-highestLeaf;
}

static void invalid(const std::string& id, double height) {
    try {
        floweringHerb(id,height);
    } catch (const std::invalid_argument&) {
        return;
    }
    throw std::runtime_error("Invalid herb input accepted");
}

int main() try {
    CHECK(herbRevision == 1);
    invalid("",.8);
    for (double h : {-1.,0.,.024,2.01,std::numeric_limits<double>::infinity(),
                     std::numeric_limits<double>::quiet_NaN()}) invalid("ground",h);
    std::set<std::size_t> flowerCounts, leafCounts;
    const auto coast = floweringHerb("life-1-17249563759969894636-5",.8);
    CHECK(coast.geometry.triangles.size() == 1131 && coast.organs.size() == 14);
    const double coastGap = check(coast,.8);
    double minRadius=1, maxRadius=0;
    double minGap=.8, maxGap=0;
    std::size_t maxFaces=0;
    for (int i=0;i<256;++i) {
        const auto id = "herb/"+std::to_string(i);
        const auto h = floweringHerb(id,.8);
        const auto gap = check(h,.8);
        minGap = std::min(minGap,gap);
        maxGap = std::max(maxGap,gap);
        CHECK(h.lineageId == id);
        flowerCounts.insert(h.organs.back().triangleCount);
        leafCounts.insert(h.organs.size()-2);
        minRadius = std::min(minRadius,h.geometry.radiusM);
        maxRadius = std::max(maxRadius,h.geometry.radiusM);
        maxFaces = std::max(maxFaces,h.geometry.triangles.size());
    }
    CHECK(flowerCounts.size() == 5 && leafCounts.size() >= 6 && minRadius < maxRadius-.01);
    const auto large = floweringHerb("ground",2);
    const auto small = floweringHerb("ground",.025);
    check(large,2);
    check(small,.025);
    CHECK(small.organs == large.organs && small.geometry.triangles == large.geometry.triangles);
    for (std::size_t i=0; i<small.geometry.vertices.size(); ++i)
        for (int d=0;d<3;++d)
            CHECK(std::abs(80*small.geometry.vertices[i][d]-large.geometry.vertices[i][d]) < 1e-6);
    const auto again = floweringHerb("ground",2);
    CHECK(again.organs == large.organs && again.tissues == large.tissues && again.normals == large.normals);
    CHECK(again.geometry.vertices == large.geometry.vertices && again.geometry.triangles == large.geometry.triangles);
    CHECK(again.geometry.materials == large.geometry.materials && again.geometry.colors == large.geometry.colors);
    CHECK(again.geometry.translucency == large.geometry.translucency);
    std::cout << "256 lineages at 0.8 m, radius " << minRadius << " to " << maxRadius
              << " m, max triangles " << maxFaces << ", blades " << *leafCounts.begin()
              << " to " << *leafCounts.rbegin() << ", clearance " << minGap << " to " << maxGap
              << " m, coast clearance " << coastGap << " m\n";
    return 0;
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
