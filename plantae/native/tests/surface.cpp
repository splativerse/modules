#include <plantae/surface.h>
#include <plantae/plantae_optics.h>
#include <stdexcept>
#include <set>

using namespace plantae;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

void checkPieces(const Lineage& l, const surface::Shape& plain, const Entity& e) {
    constexpr auto include=surface::Pieces::Include;
    constexpr int revision=surface::morphologyRevision;
    const auto hinted=surface::palette(l,revision,include).back();
    const auto picked=surface::select(e,revision,include).value();
    CHECK(hinted.modelKey()==plain.modelKey() && picked.modelKey()==plain.modelKey());
    CHECK(hinted.generate==picked.generate && hinted.variant==plain.variant);
    const auto original=plain.generate(l.id,plain.variant);
    const auto mesh=hinted.generate(l.id,hinted.variant);
    CHECK(original.pieces.empty() && !mesh.pieces.empty());
    CHECK(original.vertices==mesh.vertices && original.triangles==mesh.triangles);
    CHECK(original.colors==mesh.colors && original.materials==mesh.materials);
    CHECK(original.translucency==mesh.translucency && original.heightM==mesh.heightM);
    CHECK(original.radiusM==mesh.radiusM && original.trunkRadiusM==mesh.trunkRadiusM);
    const auto summary=plantae::summarizeRibbons(plantae::floweringHerb(l.id,.8),3);
    std::vector<TriangleRange> expected;
    for (const auto& el : summary.elements) expected.push_back({el.firstTriangle,el.triangleCount});
    CHECK(mesh.pieces==expected);
    const auto legacy=surface::select(e,2,include).value();
    CHECK(legacy.modelKey()==l.id && legacy.generate(l.id,legacy.variant).pieces.empty());
}

int main() {
    Entity known{"growth-1-3516140522879324627","life-1-17249563759969894636-5","",
                 Form::Tuft,Stratum::Ground,0,0,0,.721,false};
    const auto decision=surface::floweringDecision(known).value();
    CHECK(decision.draw==7 && decision.threshold==8 && decision.passes());
    CHECK(!surface::floweringDecision(known,2));
    known.parentId="other";
    CHECK(!surface::floweringDecision(known));
    const auto pool=botanist::Pool::generate("habitat","1",42);
    std::set<std::pair<std::string,unsigned>> names;
    for (const auto& l : pool.lineages) {
        const auto prior=surface::palette(l,2);
        const auto shapes=surface::palette(l);
        CHECK(shapes.size()==prior.size()+(l.form==Form::Tuft));
        for (const auto& shape : shapes) {
            CHECK(names.emplace(shape.modelKey(),shape.variant).second);
            CHECK(shape.lineageId==l.id);
        }
        if (l.form!=Form::Tuft) continue;
        int count=0;
        for (unsigned n=0;n<1024;++n) {
            Entity e{std::to_string(n),l.id,{},l.form,l.stratum,1,1,30,.6,true};
            auto p=surface::select(e).value();
            CHECK(surface::select(e,2)->modelKey()==l.id);
            if (p.detail.empty()) { CHECK(p.variant==3); continue; }
            ++count;
            if (count==1) checkPieces(l,p,e);
            CHECK(p.modelKey()==shapes.back().modelKey() && p.flexible && !p.variant);
            e.eastM+=128;
            CHECK(p.modelKey()==surface::select(e)->modelKey());
            e.parentId="parent";
            CHECK(surface::select(e)->detail.empty());
            e.parentId.clear();
            for (double h : {.024,.14,1.61}) {
                e.heightM=h;
                CHECK(surface::select(e)->detail.empty());
            }
        }
        CHECK(count>0 && count<200);
    }
    CHECK(names.size()==48);
    constexpr int trial=surface::habitatMorphologyRevision;
    std::set<std::string_view> styles;
    for (const auto& l : pool.lineages) {
        const auto prior=surface::palette(l);
        const auto shapes=surface::palette(l,trial,surface::Pieces::Include);
        CHECK(prior.size()==shapes.size());
        for (size_t i=0;i<shapes.size();++i) {
            const auto& shape=shapes[i];
            if (shape.detail.empty()) continue;
            styles.insert(shape.detail);
            const auto mesh=shape.generate(l.id,shape.variant);
            const auto before=prior[i].generate(l.id,shape.variant);
            CHECK(mesh.heightM>0 && mesh.radiusM>0 && mesh.heightM==before.heightM);
            CHECK((mesh.trunkRadiusM>0)==(before.trunkRadiusM>0));
            if (shape.detail!="flowering-herb") CHECK(mesh.vertices!=before.vertices);
            if (l.form==Form::Tuft && i+1==shapes.size()) {
                CHECK(!mesh.pieces.empty() && mesh.radiusM<=.241);
                for (auto piece : mesh.pieces)
                    CHECK(piece.count && piece.first+piece.count<=mesh.triangles.size());
            }
        }
        for (unsigned n=0;n<128;++n) {
            Entity e{std::to_string(n),l.id,{},l.form,l.stratum,1,1,30,.6,true};
            const auto picked=surface::select(e,trial,surface::Pieces::Include).value();
            const auto& shape=shapes[surface::floweringDecision(e,trial).value_or(surface::FloweringDecision{}).passes()
                                        ? shapes.size()-1 : picked.variant];
            CHECK(picked.modelKey()==shape.modelKey() && picked.generate==shape.generate);
        }
    }
    CHECK(styles.contains("upright-tuft") && styles.size()>=3);
    try { surface::palette(pool.lineages.front(),5); }
    catch (const std::invalid_argument&) { return 0; }
    return 1;
}
