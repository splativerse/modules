#include <plantae/morphology.h>
#include <graph.h>
#include "foliage.h"
#include <plantae/plantae_geometry.h>
#include <algorithm>
#include <cmath>
#include <stdexcept>

namespace plantae {
namespace {
// Mirrors plantae::prototype::Recipe. No memory crosses the ABI by reference.
struct Controls {
    std::uint32_t seed;
    double height, habit, forks, spread, support, blade, wetness, storage;
    Foliage foliage;
};
extern "C" Controls plantae_recipe(std::uint64_t, std::uint32_t, std::uint32_t, bool);

Geometry build(const std::string& id, Form form, unsigned variant, bool alternate) {
    if (id.empty()) throw std::invalid_argument("Missing lineage");
    const auto c = plantae_recipe(graph::keyed(1,id),unsigned(form),variant,alternate);
    if (!(c.height>0)) throw std::invalid_argument("Invalid Plantae prototype");
    Recipe p;
    p.seed=c.seed;
    p.stature=c.height;
    p.habit=c.habit;
    p.forks=c.forks;
    p.spread=c.spread;
    p.support=c.support;
    p.blade=c.blade;
    p.wetness=c.wetness;
    p.storage=c.storage;
    auto plant = grow(id,p);
    dressShoots(plant,c.foliage);
    auto g = fieldMesh(plant);
    // A prolific branching draw can exceed the field budget. Rebuild a
    // less branched version of the same lineage so every retained spray
    // has its support, including in the coarse material moments.
    while (form!=Form::Tuft && g.triangles.size()>4000 && p.forks>0) {
        p.forks=std::max(0.,p.forks-6.);
        plant=grow(id,p);
        dressShoots(plant,c.foliage);
        g=fieldMesh(plant);
    }
    if (!(g.heightM>0 && g.radiusM>0)) throw std::runtime_error("Empty Plantae prototype");
    // A uniform transform preserves the crown proportions. Placement
    // separately scales this shared mesh to each supported height.
    const double scale = c.height/g.heightM;
    // A flattened grass fan can exceed the shared ground slot after
    // height normalization. Keep that cap independent of the root disk.
    const double lateral = form==Form::Tuft ? std::min(scale,1.4/g.radiusM) : scale;
    if (form!=Form::Tuft) g.trunkRadiusM=scale*plant.axes.front().radii.front();
    g.heightM=g.radiusM=0;
    for (auto& v : g.vertices) {
        v={float(v[0]*lateral),float(v[1]*scale),float(v[2]*lateral)};
        g.heightM=std::max(g.heightM,double(v[1]));
        g.radiusM=std::max(g.radiusM,std::hypot(double(v[0]),double(v[2])));
    }
    return g;
}
}

extern "C" const char* plantae_foliage_name(std::uint64_t, std::uint32_t);

const char* foliageName(const std::string& id, Form form) {
    return plantae_foliage_name(graph::keyed(1,id),unsigned(form));
}

Geometry tuftGeometry(const std::string& id,bool dense,bool tall,bool upright) {
    return build(id,Form::Tuft,unsigned(dense)+2u*unsigned(tall),upright);
}
Geometry woodyGeometry(const std::string& id,Form form,unsigned variant,bool layered) {
    if (form==Form::Tuft) throw std::invalid_argument("Expected a canopy habit");
    return build(id,form,variant,layered);
}
namespace {
template<Form form> Geometry wood(const std::string& id,unsigned variant) {
    return woodyGeometry(id,form,variant);
}

std::optional<Prototype> prototype(const std::string& id,Form form,unsigned variant) {
    switch (form) {
    case Form::Tuft:
        return Prototype{id,variant,[](const std::string& lineage,unsigned v) {
            return tuftGeometry(lineage,v & 1,v & 2);
        },true,.6f};
    case Form::Pole: return Prototype{id,variant,wood<Form::Pole>,false,0};
    case Form::Branching: return Prototype{id,variant,wood<Form::Branching>,false,0};
    case Form::Compact: return Prototype{id,variant,wood<Form::Compact>,false,0};
    }
    return std::nullopt;
}
}

std::optional<Prototype> prototypeOf(const Entity& e) {
    if (e.form==Form::Tuft)
        return prototype(e.lineageId,e.form,unsigned(e.dense) + 2u * (e.heightM > .46));
    // Stable individual habit. Keep the smallest supported saplings on
    // the short prototype, and mature plants on a taller base.
    const auto draw=graph::keyed(2,e.id);
    const unsigned variant=e.heightM<.26 ? 0 : e.heightM>24. ? 1+draw%2 : draw%3;
    return prototype(e.lineageId,e.form,variant);
}

std::vector<Prototype> prototypesOf(const Lineage& l) {
    std::vector<Prototype> out;
    for (unsigned v=0; v<(l.form==Form::Tuft ? 4u : 3u); ++v)
        if (const auto p=prototype(l.id,l.form,v)) out.push_back(*p);
    return out;
}

} // namespace plantae
