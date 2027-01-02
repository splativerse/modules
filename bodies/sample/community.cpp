#include "community.h"
#include "patch.h"
#include "ground_disk.h"
#include "population_key.h"
#include "../modules/surface/plates.h"
#include <plantae/morphology.h>
#include <QJsonArray>
#include <map>

namespace patch {
land::Community community(const graph::Provider& provider, const botanist::Pool& pool, bool tallgrass) {
    // Pool entries are visual references only. A palette change cannot
    // seed, move or remove a single root.
    std::map<QString,std::vector<botanist::Lineage>> trees;
    for (const auto& l : pool.lineages)
        if (l.stratum==botanist::Stratum::Canopy) trees[botanist::nameOf(l.form)].push_back(l);
    if (trees.empty()) throw std::invalid_argument("Incomplete community palette");
    return land::Community{provider,pool.id,
        [](const botanist::Entity& e){ return e.stratum==botanist::Stratum::Canopy ? .025*e.heightM : .04; },
        [trees,tallgrass](const graph::Value& value,const std::string& id,bool woodyOnly,double pitchM) {
            const auto cover=std::static_pointer_cast<const QJsonObject>(value.whole)->value("cover").toObject();
            land::RegionalStand stand{value.number,cover["canopy"].toDouble(),cover["crown_slots"].toInt(),{}};
            if (!stand.canopy && (woodyOnly || !stand.ground)) return stand;
            const auto seed=graph::keyed(graph::keyed(1,"botanist.population/1"),id);
            const auto reply=patch::invoke(seed,{{"op","regional"},{"pitch_m",pitchM},{"cover",cover},{"woody_only",woodyOnly},{"tallgrass",tallgrass}});
            stand.crownSlots=reply["crown_slots"].toInt();
            for (const auto& item : reply["roots"].toArray()) {
                const auto row=item.toArray();
                const auto key="stand-1-"+row[0].toString().toStdString();
                const botanist::Lineage* tree=nullptr;
                if (row[1].toBool()) {
                    const auto found=trees.find(row.at(6).toString());
                    if (found==trees.end()) throw std::invalid_argument("Missing Botanist crown form in palette");
                    const auto& variants=found->second;
                    tree=&variants[graph::keyed(1,key)%variants.size()];
                }
                stand.roots.push_back({key,tree ? tree->id : "plantae.perennial",{},
                    tree ? tree->form : botanist::Form::Tuft,tree ? botanist::Stratum::Canopy : botanist::Stratum::Ground,
                    (row[2].toDouble()-.5)*pitchM,
                    (.5-row[3].toDouble())*pitchM,
                    row[4].toDouble(),row[5].toDouble(),!row[1].toBool()});
            }
            return stand;
        }};
}

QJsonArray crownSources(const land::Community& provider,std::uint64_t key,std::array<int,3> cell,
                        const graph::Value& value,double sphere,std::span<const frames::GroundDisk> disks) {
    const auto [face,x,z]=cell;
    constexpr int width=land::cube::plotsPerCell;
    const double pitch=width*(sphere/surface::terrainRadiusM);
    const auto id=land::populationCell(land::populationFace(key,face),x,z);
    const auto stand=provider.expand(value,id,true,pitch);
    QJsonArray crowns;
    for (const auto& e : stand.roots) {
        const auto point=land::cube::onSphere(face,(x+.5+e.eastM/pitch)*width,(z+.5-e.northM/pitch)*width,sphere);
        const double radius=provider.contact(e);
        if (frames::reserved(disks,point,sphere,radius)) continue;
        crowns.append(QJsonObject{{"id",QString::fromStdString(e.id)},
            {"lineage",QString::fromStdString(e.lineageId)},
            {"foliage",QString::fromLatin1(plantae::foliageName(e.lineageId,e.form))},
            {"body_m",QJsonArray{point[0],point[1],point[2]}},
            {"radius_m",radius},{"height_m",e.heightM}});
    }
    return crowns;
}
}
