#include "plantae_input.h"
#include <life/plantae_optics.h>
#include <algorithm>
#include <cmath>
#include <limits>
#include <numbers>

using namespace life::plantae;
namespace {
double length(Vec3 v) { return std::hypot(v.x,v.y,v.z); }
double dot(Vec3 a, Vec3 b) { return a.x*b.x+a.y*b.y+a.z*b.z; }
Vec3 cross(Vec3 a, Vec3 b) { return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x}; }

double triangleArea(const life::Geometry& g, std::size_t i) {
    const auto [a,b,c] = g.triangles.at(i);
    const auto& u = g.vertices[a];
    auto edge = [&](unsigned v) {
        const auto& p = g.vertices[v];
        return Vec3{double(p[0])-u[0],double(p[1])-u[1],double(p[2])-u[2]};
    };
    return .5*length(cross(edge(b),edge(c)));
}

double verify(const FloweringHerb& h, const RibbonSummary& result, unsigned pieces) {
    const auto& g = h.geometry;
    std::vector<unsigned> visits(g.triangles.size());
    const auto petals = (h.organs.back().triangleCount-223)/24;
    CHECK(result.elements.size() == pieces*(h.organs.size()-2+petals));
    CHECK(result.fallbackTriangles.size() == 452+223); // shoot and disc with stamens
    for (auto i : result.fallbackTriangles) {
        ++visits.at(i);
        const auto tissue = h.tissues[g.materials[i]];
        CHECK(tissue == Tissue::Stem || tissue == Tissue::Pollen);
    }
    double flat=0, area=0;
    for (std::size_t i=0; i<result.elements.size(); ++i) {
        const auto& e = result.elements[i];
        const auto& organ = h.organs.at(e.organ);
        CHECK(e.firstTriangle >= organ.firstTriangle && e.triangleCount > 0);
        CHECK(e.firstTriangle+e.triangleCount <= organ.firstTriangle+organ.triangleCount);
        const auto tissue = h.tissues.at(e.material);
        CHECK((tissue == Tissue::Blade && organ.site.key.part == Part::Blade) ||
              (tissue == Tissue::Petal && organ.site.key.part == Part::Bud));
        CHECK(std::isfinite(length(e.centre)));
        const auto a=length(e.along), b=length(e.across);
        CHECK(a>0 && b>0 && a<g.heightM && b<g.radiusM);
        CHECK(std::abs(dot(e.along,e.across)) < 1e-10*a*b);
        for (auto n : {e.normalStart,e.normalEnd}) {
            CHECK(std::abs(length(n)-1) < 1e-10);
            CHECK(dot(cross(e.across,e.along),n)>0);
        }
        if (i%pieces != 0) {
            const auto& prev=result.elements[i-1];
            CHECK(e.organ == prev.organ && e.normalStart == prev.normalEnd);
            CHECK(e.firstTriangle == prev.firstTriangle+prev.triangleCount);
        }
        double measured=0;
        for (auto j=e.firstTriangle; j<e.firstTriangle+e.triangleCount; ++j) {
            ++visits.at(j);
            CHECK(g.materials[j] == e.material);
            measured += triangleArea(g,j);
        }
        CHECK(std::abs(measured-e.areaM2)<1e-10*measured);
        CHECK(std::numbers::pi*a*b <= measured*(1+1e-10));
        flat += std::numbers::pi*a*b;
        area += measured;
    }
    CHECK(std::ranges::all_of(visits, [](auto count){return count==1;}));
    return flat/area;
}

void invalid(const FloweringHerb& h, unsigned pieces) {
    try { summarizeRibbons(h,pieces); }
    catch (const std::invalid_argument&) { return; }
    throw std::runtime_error("Invalid ribbon data accepted");
}

void damaged() {
    auto h = floweringHerb("control",.8);
    invalid(h,0);
    invalid(h,4);
    const auto first = h.organs[1].firstTriangle;
    // A changed material at the tip invalidates the entire first blade.
    const auto saved = h.geometry.materials[first+19];
    h.geometry.materials[first+19] = h.geometry.materials.front();
    const auto explicitBlade = summarizeRibbons(h);
    CHECK(explicitBlade.fallbackTriangles.size()==675+20);
    for (unsigned k=0; k<20; ++k)
        CHECK(explicitBlade.fallbackTriangles[452+k]==first+k);
    h.geometry.materials[first+19] = saved;
    const auto v = h.geometry.triangles[first][0];
    for (unsigned i=1; i<17; ++i) h.geometry.vertices[v+i] = h.geometry.vertices[v];
    CHECK(summarizeRibbons(h,3).fallbackTriangles == explicitBlade.fallbackTriangles);
    h.organs[1].firstTriangle++;
    invalid(h,2);
    h.organs[1].firstTriangle--;
    h.geometry.vertices.front()[0] = std::numeric_limits<float>::infinity();
    invalid(h,2);
}

void spans() {
    const auto source = floweringHerb("spans",.8);
    const auto complete = summarizeRibbons(source);
    auto h = source;
    // A shed organ has a stable birth record and an empty face range.
    // All following parent indices still refer to the complete organ list.
    auto skipped = h.organs[1];
    skipped.site.key.ordinal = 255;
    skipped.triangleCount = 0;
    h.organs.insert(h.organs.begin()+1,skipped);
    auto summary = summarizeRibbons(h);
    for (auto& element : summary.elements) {
        CHECK(element.organ >= 2);
        --element.organ;
    }
    CHECK(summary == complete);

    // Dropped, truncated and overlapping spans are corrupt metadata.
    h = source;
    h.organs.erase(h.organs.begin()+1);
    invalid(h,1);
    h = source;
    h.organs.back().triangleCount--;
    invalid(h,2);
    h = source;
    h.organs[1].triangleCount++;
    invalid(h,3);
    h.organs[1].triangleCount = std::numeric_limits<std::size_t>::max();
    invalid(h,1);

    // An intact face range with different ribbon connectivity is valid
    // explicit geometry. Preserve it instead of emitting a partial fit.
    h = source;
    const auto petal = h.organs.back().firstTriangle;
    h.geometry.triangles[petal+13][0] = h.geometry.triangles[petal][0];
    const auto changed = summarizeRibbons(h);
    CHECK(changed.elements.size()+2 == complete.elements.size());
    CHECK(changed.fallbackTriangles.size() == 675+24);
    for (unsigned j=0; j<24; ++j) CHECK(changed.fallbackTriangles[452+j] == petal+j);
    h.geometry.triangles[petal][0] = std::uint32_t(h.geometry.vertices.size());
    invalid(h,2);
}
} // namespace

int main() try {
    const std::string id = "life-1-17249563759969894636-5";
    const auto coast = floweringHerb(id,.8);
    const auto result = summarizeRibbons(coast);
    CHECK(result.elements.size() == 42 && result == summarizeRibbons(floweringHerb(id,.8),2));
    CHECK(result.elements[0].normalStart != result.elements[0].normalEnd);
    const auto half = summarizeRibbons(floweringHerb(id,.4));
    CHECK(half.elements.size() == result.elements.size());
    for (std::size_t i=0; i<result.elements.size(); ++i) {
        const auto& e=result.elements[i];
        const auto& small=half.elements[i];
        CHECK(std::abs(length(e.centre)-2*length(small.centre)) < 1e-12);
        CHECK(std::abs(length(e.along)-2*length(small.along)) < 1e-12);
        CHECK(std::abs(length(e.across)-2*length(small.across)) < 1e-12);
        CHECK(std::abs(e.areaM2-4*small.areaM2) < 1e-12);
    }
    for (unsigned pieces=1; pieces<=3; ++pieces) {
        verify(coast,summarizeRibbons(coast,pieces),pieces);
        double sum=0, minimum=1;
        for (int i=0;i<256;++i) {
            const auto h=floweringHerb("herb/"+std::to_string(i),.8);
            const auto ratio = verify(h,summarizeRibbons(h,pieces),pieces);
            minimum = std::min(minimum,ratio);
            sum += ratio;
        }
        CHECK(minimum > .94);
        std::cout << pieces << " intervals, 256 lineages, flat/source area mean "
                  << sum/256 << ", minimum " << minimum << '\n';
    }
    damaged();
    spans();
    return 0;
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
