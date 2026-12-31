#include <plantae/surface.h>
#include <plantae/plantae_optics.h>
#include <graph.h>
#include <stdexcept>
#include <utility>

namespace plantae::surface {
namespace {
static_assert(plantae::herbRevision == 1 && plantae::morphologyRevision == 2);

bool flowers(int revision) {
    if (revision == plantae::morphologyRevision) return false;
    if (revision == morphologyRevision || revision == habitatMorphologyRevision) return true;
    throw std::invalid_argument("Unsupported surface morphology revision");
}

template<Pieces pieces, plantae::Corolla style>
Geometry herbGeometry(const std::string& id, unsigned) {
    auto plant = plantae::floweringHerb(id,.8,style);
    if constexpr (pieces == Pieces::Include) {
        const auto summary = plantae::summarizeRibbons(plant,3);
        for (const auto& element : summary.elements)
            plant.geometry.pieces.push_back({element.firstTriangle,element.triangleCount});
    }
    return std::move(plant.geometry);
}

using plantae::Corolla;
template<Corolla style>
Shape bloom(const std::string& id, Pieces pieces, std::string_view name) {
    const auto generate = pieces == Pieces::Include ? herbGeometry<Pieces::Include,style> : herbGeometry<Pieces::Omit,style>;
    return {{id,0,generate,true,.6f},name};
}

Shape herb(const std::string& id, int revision, Pieces pieces) {
    if (revision == habitatMorphologyRevision) {
        switch (graph::keyed(1,"life.corolla/"+id)%3) {
        case 1: return bloom<Corolla::Rayed>(id,pieces,"rayed-herb");
        case 2: return bloom<Corolla::Cupped>(id,pieces,"cupped-herb");
        }
    }
    return bloom<Corolla::Rounded>(id,pieces,"flowering-herb");
}

// Lineage identity already carries the planet pool. Keep prototype slots,
// crown bounds, growth stages and root placement independent of styling.
Shape vegetative(Prototype p, Form form, int revision) {
    if (revision != habitatMorphologyRevision || graph::keyed(1,"life.habit/"+p.lineageId)%2)
        return {p,{}};
    if (form == Form::Tuft) {
        p.generate = [](const std::string& id,unsigned v){ return tuftGeometry(id,v&1,v&2,true); };
        return {p,"upright-tuft"};
    }
    if (form == Form::Branching) {
        p.generate = [](const std::string& id,unsigned v){ return woodyGeometry(id,Form::Branching,v,true); };
        return {p,"layered-crown"};
    }
    return {p,{}};
}

} // namespace

// An illustrative habit at supported stature, independent of camera,
// neighbours and visit order. It makes no inference about flowering date.
std::optional<FloweringDecision> floweringDecision(const Entity& e, int revision) {
    if (!flowers(revision) || e.form!=Form::Tuft || e.stratum!=Stratum::Ground || !e.parentId.empty() ||
        e.id.empty() || !(e.heightM>=.15 && e.heightM<=1.6)) return std::nullopt;
    const auto lineage = graph::keyed(graph::keyed(1,"life.flowering-habit"),e.lineageId);
    // Vary the fraction between lineages. Keep the ordinary form dominant.
    return FloweringDecision{unsigned(graph::keyed(lineage,e.id)%FloweringDecision::bins), unsigned(2 + lineage%7)};
}

std::vector<Shape> palette(const Lineage& l,int revision,Pieces pieces) {
    std::vector<Shape> result;
    for (const auto& p : prototypesOf(l)) result.push_back(vegetative(p,l.form,revision));
    if (flowers(revision) && l.form==Form::Tuft && l.stratum==Stratum::Ground)
        result.push_back(herb(l.id,revision,pieces));
    return result;
}

std::optional<Shape> select(const Entity& e,int revision,Pieces pieces) {
    if (auto habit=floweringDecision(e,revision); habit && habit->passes()) return herb(e.lineageId,revision,pieces);
    if (auto p=prototypeOf(e)) return vegetative(*p,e.form,revision);
    return std::nullopt;
}
} // namespace plantae::surface
