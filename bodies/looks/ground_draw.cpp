#include "ground_window.h"
#include "prototypes.h"
#include "region_records.h"
#include "../sample/cube_grid.h"
#include "../sample/ground_disk.h"
#include <algorithm>

namespace looks {
namespace {
QString nameOf(const QString& kind) { return "ground-"+kind; }
}

QJsonObject addGroundModels(Prototypes& resources,std::uint64_t seed,int standRevision,bool tall,bool pieces,bool forest) {
    const auto request=tall ? QJsonObject{{"op","tallpalette"},{"pieces",pieces},{"fitted",standRevision==2}} :
                       standRevision ? QJsonObject{{"op","standpalette"},{"pieces",pieces},{"brush",standRevision==3}} :
                                       QJsonObject{{"op","palette"}};
    auto palette=patch::invoke(seed,request)["models"].toArray();
    if (forest) {
        const auto floor=patch::invoke(seed,{{"op","forestpalette"},{"pieces",pieces}});
        for (const auto model : floor["models"].toArray()) palette.append(model);
    }
    if (resources.declarations.size()+palette.size()>GroundWindow::prototypeLimit)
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
            {"heightM",model["height"]},{"trunkRadiusM",0},{"flexible",kind!="stone" && kind!="deadwood" && kind!="litter"}});
        heights[symbol]=model["height"];
    }
    return heights;
}

void GroundWindow::models(const QJsonObject& table,int revision,const std::string& terrainRevision) {
    grid.revision=terrainRevision;
    grid.forest=table.contains("ground-shrub0");
    brush=revision==3;
    const bool grouped=revision!=0;
    QStringList kinds{"tuft","short","flower","stone"};
    if (grouped) kinds.append("stand");
    if (grid.forest) kinds.append({"shrub","fern","deadwood","litter"});
    if (table.size()!=kinds.size()*variants) throw std::invalid_argument("Invalid detail palette size");
    for (const QString& kind : kinds) {
        for (int variant=0;variant<variants;++variant) {
            const double height=table[nameOf(kind)+QString::number(variant)].toDouble();
            if (!(height>0 && height<=54)) throw std::invalid_argument("Invalid detail model height");
            heights[{kind,variant}]=height;
        }
    }
}

// A presentation reduction only. Keep the census, contact checks and
// canopy survey independent of the camera and of the draw budget.
GroundWindow::Groups GroundWindow::group(const land::Region& region,const land::RegionPopulation& page,bool audit) const {
    Groups result;
    std::array<std::vector<const botanist::Entity*>,Groups::side*Groups::side> bins;
    for (const auto& e : page.entities()) {
        // In a sward, primary tufts are also roots for individually
        // addressable shoots. Only replace secondary draws there.
        if (e.form!=botanist::Form::Tuft || (!region.community && e.parentId.empty())) {
            result.draws.push_back(e);
            continue;
        }
        bins.at(Groups::bin(e.eastM,-e.northM)).push_back(&e);
    }
    for (const auto& bin : bins) {
        if (bin.empty()) continue;
        auto proxy=*bin.front();
        double x=0,z=0,height=0,area=0;
        for (const auto* e : bin) {
            x+=e->eastM;
            z-=e->northM;
            height=std::max(height,e->heightM);
            area+=e->heightM*e->heightM;
        }
        x/=bin.size();
        z/=bin.size();
        const auto& cell=region.cells.at(int(z/16)*8+int(x/16));
        // Use the original contacts wherever a broad footprint could
        // bridge a shore, steep break or authored clearing.
        if (bin.size()==1 || cell.grade>.24 || cell.wetShare>0 || cell.groundM<=cell.seaLevelM+1 ||
            (!region.reservations.empty() && frames::reserved(region.reservations,
                land::cube::onSphere(region.face,region.x*128+x,region.z*128+z,region.radiusM),
                region.radiusM,12.))) {
            for (const auto* e : bin) result.draws.push_back(*e);
            continue;
        }
        if (brush) result.brush.set(Groups::bin(x,z));
        proxy.id="group-1-"+bin.front()->id;
        proxy.eastM=x;
        proxy.northM=-z;
        // A uniformly scaled clump covers area proportional to height².
        // Use the sum as an estimate up to the survey's mature height.
        // Community stands already describe the mature canopy directly.
        const int variant=bin.size()>=4 ? 1 : 0;
        if (!region.community) {
            const double mature=coverHeight("tuft");
            // Match cover in the original footprint while allowing taller
            // species to retain their own shoot and seed-head heights.
            const double target=brush ? this->height("stand",variant)*std::min(1.,std::sqrt(area)/mature) :
                                        std::min(std::sqrt(area),mature);
            proxy.heightM=std::max(height,target);
        }
        result.variants.emplace(proxy.id,variant);
        if (audit) {
            QJsonArray ids;
            for (const auto* e : bin) ids.append(QString::fromStdString(e->id));
            result.links[QString::fromStdString(proxy.id)]=ids;
        }
        result.draws.push_back(std::move(proxy));
    }
    return result;
}

QJsonObject GroundWindow::append(const QJsonObject& result,const QJsonArray& box,const Groups& groups,RegionRecords& records,int& limited,bool audit) const {
    if (heights.empty()) throw std::invalid_argument("Detail models unavailable");
    const auto rows=result["placements"].toArray();
    // Ray requests a 16-unit window, clipped separately on each page.
    // Recover the same centre on both sides, including across rotated edges.
    constexpr int width=land::cube::cellsPerRegion*land::cube::plotsPerCell;
    const auto centre=[&](int axis) {
        return box[axis].toInt()==0 ? box[axis+2].toInt()-8 : box[axis].toInt()+8;
    };
    const bool taper=stands();
    const int area=(box[2].toInt()-box[0].toInt())*(box[3].toInt()-box[1].toInt());
    const double share=std::min(1.,16.*area/std::max<qsizetype>(1,rows.size()));
    int represented=0;
    struct Counts { int grouped=0, tapered=0, supplied=0; };
    std::map<QString, Counts> counts;
    QJsonArray faded;
    struct Placement { std::uint64_t rank; std::string id; QJsonObject row; };
    std::vector<Placement> ranked;
    ranked.reserve(rows.size());
    for (const auto value : rows) {
        const auto row=value.toObject();
        auto id=row["id"].toString().toStdString();
        if (taper) {
            const auto owner=row["owner"].toArray(), uv=row["uv"].toArray();
            const double x=owner[1].toInt()%width+uv[0].toDouble()-centre(0);
            const double z=owner[2].toInt()%width+uv[1].toDouble()-centre(1);
            const auto kind=row["kind"].toString();
            // The regional stand carries the tall stratum at every range.
            // Do not add a second full-height layer when the focus moves.
            if (brush && (kind=="tuft" || kind=="flower") && groups.brush.test(Groups::bin(owner[1].toInt()%width,owner[2].toInt()%width))) {
                ++represented;
                ++counts[kind].grouped;
                if (audit) faded.append(QJsonArray{row["id"],nameOf(kind)});
                continue;
            }
            const double t=std::clamp((8.-std::hypot(x,z))/4.,0.,1.);
            const double weight=kind=="stone" ? 1. : kind=="flower" ? std::sqrt(share) : share;
            if ((graph::keyed(3,id)>>11)*0x1p-53>=weight*t*t*(3.-2.*t)) {
                ++counts[kind].tapered;
                if (audit) faded.append(QJsonArray{row["id"],nameOf(kind)});
                continue;
            }
        }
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
    if (brush) detail["representedByStand"]=represented;
    if (taper) detail["tapered"]=rows.size()-qint64(ranked.size());
    if (audit) {
        if (taper) detail["workerTapered"]=faded;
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
        const double x=owner[1].toInt()%width+uv[0].toDouble();
        const double z=owner[2].toInt()%width+uv[1].toDouble();
        const auto pose=graph::keyed(2,placement.id);
        const int variant=row["variant"].toInt(pose%variants);
        const double height=row["height_m"].toDouble();
        const double ratio=height/heights.at({kind,variant}), scale=std::clamp(ratio,.01,2.);
        limited+=scale!=ratio;
        records.append(placement.id,nameOf(kind),variant,x,z,scale,(pose>>32)*(360./4294967296.),true);
        auto [it,added]=labels.try_emplace(kind);
        if (added) it->second=records.label({{"provider","ground.layers"},{"form",kind}});
        records.describe(it->second,{height});
        ++counts[kind].supplied;
    }
    QJsonObject forms;
    const auto decisions=result["decisions"].toObject();
    for (auto it=decisions.begin();it!=decisions.end();++it) {
        const auto reasons=it.value().toObject();
        const auto& c=counts[it.key()];
        const int omitted=reasons["admitted"].toInt()-c.grouped-c.tapered-c.supplied;
        forms[it.key()]=QJsonObject{{"decisions",reasons},{"representedByStand",c.grouped},
            {"tapered",c.tapered},{"budgetOmitted",omitted},{"supplied",c.supplied}};
    }
    if (result["decisions"].isObject()) detail["forms"]=forms;
    for (auto key : {"generators","clearedPlots"})
        if (result.contains(key)) detail[key]=result[key];
    return detail;
}
}
