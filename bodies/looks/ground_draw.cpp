#include "ground_window.h"
#include "prototypes.h"
#include "region_records.h"
#include "../sample/cube_grid.h"
#include <algorithm>

namespace looks {
namespace {
QString nameOf(const QString& kind) { return "ground-"+kind; }
}

QJsonObject addGroundModels(Prototypes& resources,std::uint64_t seed) {
    const auto palette=patch::invoke(seed,{{"op","palette"}})["models"].toArray();
    if (resources.declarations.size()+palette.size()>72)
        throw std::runtime_error("Surface detail exceeds prototype budget");
    QJsonObject heights;
    for (const auto value : palette) {
        const auto model=value.toObject();
        const auto kind=model["kind"].toString(), name=nameOf(kind);
        const auto variant=model["variant"].toInt();
        const auto symbol=name+QString::number(variant);
        if (resources.files.contains(symbol+".obj")) throw std::runtime_error("Duplicate detail model");
        resources.files[symbol+".obj"]="mtllib "+symbol+".mtl\n"+model["obj"].toString();
        resources.files[symbol+".mtl"]=model["mtl"];
        resources.bindings+=QString("(obj-mesh %1 \"%1.obj\")\n").arg(symbol);
        resources.declarations.append(QJsonObject{{"model",name},{"variant",variant},
            {"heightM",model["height"]},{"trunkRadiusM",0},{"flexible",kind!="stone"}});
        heights[symbol]=model["height"];
    }
    return heights;
}

void GroundWindow::models(const QJsonObject& table) {
    if (table.size()!=4*variants) throw std::invalid_argument("Invalid detail palette size");
    for (const QString kind : {"tuft","short","flower","stone"}) {
        for (int variant=0;variant<variants;++variant) {
            const double height=table[nameOf(kind)+QString::number(variant)].toDouble();
            if (!(height>0 && height<=54)) throw std::invalid_argument("Invalid detail model height");
            heights[{kind,variant}]=height;
        }
    }
}

QJsonObject GroundWindow::append(const QJsonObject& result,RegionRecords& records,int& limited,bool audit) const {
    if (heights.empty()) throw std::invalid_argument("Detail models unavailable");
    const auto rows=result["placements"].toArray();
    struct Placement { std::uint64_t rank; std::string id; QJsonObject row; };
    std::vector<Placement> ranked;
    ranked.reserve(rows.size());
    for (const auto value : rows) {
        const auto row=value.toObject();
        auto id=row["id"].toString().toStdString();
        ranked.push_back({graph::keyed(1,id),std::move(id),row});
    }
    // Reserve room for the wider page. The renderer still applies its own
    // layered limit after testing the actual terrain and clearings.
    const auto keep=std::min<size_t>(4096,ranked.size());
    std::partial_sort(ranked.begin(),ranked.begin()+keep,ranked.end(),[](const auto& a,const auto& b) {
        return std::tie(a.rank,a.id)<std::tie(b.rank,b.id);
    });
    QJsonObject detail{{"provider","ground.layers"},{"examined",result["examined"]},{"admitted",rows.size()},
                       {"supplied",qint64(keep)}};
    if (audit) {
        QJsonArray omitted;
        for (size_t i=keep;i<ranked.size();++i)
            omitted.append(QJsonArray{ranked[i].row["id"],nameOf(ranked[i].row["kind"].toString())});
        detail["workerOmitted"]=omitted;
    }
    ranked.resize(keep);
    std::map<QString,quint8> labels;
    for (const auto& placement : ranked) {
        const auto& row=placement.row;
        const auto kind=row["kind"].toString();
        const auto owner=row["owner"].toArray(), uv=row["uv"].toArray();
        constexpr int width=land::cube::cellsPerRegion*land::cube::plotsPerCell;
        const double x=owner[1].toInt()%width+uv[0].toDouble();
        const double z=owner[2].toInt()%width+uv[1].toDouble();
        const auto pose=graph::keyed(2,placement.id);
        const int variant=pose%variants;
        const double height=row["height_m"].toDouble();
        const double ratio=height/heights.at({kind,variant}), scale=std::clamp(ratio,.01,2.);
        limited+=scale!=ratio;
        records.append(placement.id,nameOf(kind),variant,x,z,scale,(pose>>32)*(360./4294967296.),true);
        auto [it,added]=labels.try_emplace(kind);
        if (added) it->second=records.label({{"provider","ground.layers"},{"form",kind}});
        records.describe(it->second,{height});
    }
    return detail;
}
}
