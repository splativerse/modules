#include "patch.h"
#include "cube_grid.h"
#include "frames.h"
#include "../system/physics.h"
#ifdef BODIES_HAS_COMMUNITY
#include "community.h"
#include "population_key.h"
#endif
#include "../modules/surface/plates.h"
#include <QJsonArray>
#include <QScopedValueRollback>
#include <algorithm>
#include <cmath>
#include <map>
#include <numbers>

namespace patch {
namespace {
using namespace graph;
using namespace land::cube;

using Vector = std::array<double,3>;
using Address = std::array<int,3>;
using Sources = std::function<QJsonArray(Address,const Value&)>;

Vector centreOfCell(Address address, double sphere) {
    const auto [face,x,z] = address;
    return onSphere(face,(x+.5)*plotsPerCell,(z+.5)*plotsPerCell,sphere);
}

// All plots in a survey cell use the same environmental observation.
// Query order, viewport, requested filter and clip radius never enter it.
QJsonObject habitat(Sample& outer, Entry& host, const Providers& rules, Address address,
                    bool stones, bool plants, bool layers, double sphere, bool drawing, double& resolution,
                    const Sources& sources) {
    auto point = outer.point;
    point.frame = host.id;
    point.metres = centreOfCell(address,sphere);
    point.radius = .5;
    point.resolutionM.reset();
    Sample local(outer.graph,rules,point);
    const auto read = [&](const char* name) -> const Value& {
        const auto& obs = local.inspect(host.id,name);
        if (!obs.value.is()) throw frames::Unavailable(obs.status,std::string(name)+": "+obs.value.none);
        if (obs.resolutionM) resolution = std::max(resolution,*obs.resolutionM);
        return obs.value;
    };
    QJsonObject inputs;
    // Never turn a mixed or submerged cell into a dry detail proposal.
    // It still has its base page. Inspection keeps the original diagnosis.
    if (drawing && read("ray.terrain.wet-share").number>0.) {
        inputs["wet"]=true;
        return inputs;
    }
    if (rules.find("planet.surface") && (stones || sources)) {
        const auto& surface = read("planet.surface");
        const auto relief = siteRelief(surface);
        if (stones) {
            inputs["materials"] = dryMaterials(surface);
            inputs["bank"] = relief.value("bank");
        }
        if (sources && relief["shelter"].toDouble()>0 && read("ray.terrain.wet-share").number==0.)
            inputs["shelter"] = relief["shelter"];
    }
    if (stones) {
        const auto& area = read("bodies.shore-fragment-area").list;
        const double share = std::clamp((area.at(0)+area.at(1)+area.at(2))/(.25*std::numbers::pi),0.,1.);
        inputs["stone"] = QJsonArray{share, read("ray.terrain.wet-share").number};
    }
    if (plants) {
        if (layers) {
            const double liquid = read("bodies.land-liquid").number;
            inputs["liquid"] = liquid;
            if (liquid<=0) return inputs;
        }
        if (layers && rules.find("botanist.community")) {
            const auto& community=read("botanist.community");
            const auto& answer=*std::static_pointer_cast<const QJsonObject>(community.whole);
            const auto cover=answer["cover"].toObject();
            inputs["canopy"]=cover["canopy"];
            inputs["community"]=answer;
            if (sources && cover["canopy"].toDouble()>0 && read("ray.terrain.wet-share").number==0.)
                inputs["crowns"]=sources(address,community);
            if (community.number>0) inputs["plants"]=QJsonArray{cover["vigour"],community.number};
            return inputs;
        }
        const auto& cover = read("life.cover").list;
        const auto density = cover.at(0);
        if (layers) inputs["canopy"] = cover.at(1);
        // A sterile cell has no plant trials. Its geology still exists.
        if (density>0 && read("life.growth").number>0) {
            if (layers && rules.find("botanist.sward")) {
                const auto& stand = read("botanist.sward");
                const auto detail = std::static_pointer_cast<const QJsonObject>(stand.whole);
                inputs["sward"] = *detail;
                inputs["plants"] = QJsonArray{detail->value("vigour"),stand.number};
            } else {
                inputs["plants"] = QJsonArray{read("bodies.soil-moisture").number,density};
            }
        }
    }
    return inputs;
}
} // namespace

Observation window(Sample& s, Entry& host, const Providers& rules, QJsonObject& shoreline,
                   bool stones, bool plants, bool layers, bool infill, const WindowGrid* grid) {
    const auto* draw=grid && grid->bounds[3]>grid->bounds[1] ? &grid->bounds : nullptr;
    double sphere=grid ? grid->radiusM : surface::terrainRadiusM;
    // A standalone graph inspection has no worker grid. Recover the same
    // whole-metre radius as the body-generated terrain and placement chart.
    if (!grid && rules.find("planet.surface")) {
        const auto& radius=s.graph.get(host,"radius");
        if (!radius.is()) return Observation::absent(Status::Unknown,radius.none);
        sphere=std::round(radius.number*stars::physics::earthRadius);
    }
    // Keep habitat addresses fixed. Only the number of proposal plots per
    // cell varies. Cap it at twice the original resolution on large bodies.
    const int subdivisions=std::clamp(int(std::round(plotsPerCell*sphere/surface::terrainRadiusM)),1,32);
    const int side=faceRegions*cellsPerRegion*subdivisions;
    const double step=std::numbers::pi/2/side;
    if (!draw && !(s.point.radius>0 && s.point.radius<=2))
        return Observation::absent(Status::Unsupported,"Ground window requires a disk of radius (0,2] m");
    const auto site = frames::radialSite(s,host);
    if (!site.value.is()) return site;
    const double lat = site.value.list[0]*std::numbers::pi/180, lon = site.value.list[1]*std::numbers::pi/180;
    const Vector up{std::cos(lat)*std::sin(lon), std::sin(lat), std::cos(lat)*std::cos(lon)};
    const auto dot = [&](int axis) { return up[std::abs(axis)-1]*(axis>0 ? 1 : -1); };
    // Each face's outward component is >= 1/sqrt(3) on that face.
    // Over this small cap it exceeds .55, bounding the angular coordinate
    // gradient by 1/.55. Include three 20 cm contacts before clipping.
    // Infill adds a 45 cm crown and one short-root competition step.
    const bool forest=layers && rules.find("botanist.community") && (!grid || grid->forest);
    const double support = (infill ? infillSupportM : .60)+(forest ? depositSupportM : 0.);
    const double margin = ((draw ? 0. : s.point.radius)+support)/(minFaceComponent*sphere*step);
    if (margin>subdivisions)
        return Observation::absent(Status::Unsupported,"Ground disk exceeds the supplied one-cell halo");
    const auto seed = keyed(keyed(host.seed,host.id),"ground/1");
    QJsonArray plots, surveys, forests;
    const auto disksOnGround=layers ? frames::groundDisks(s.graph,host) : std::vector<frames::GroundDisk>{};
    Sources sources;
#ifdef BODIES_HAS_COMMUNITY
    // Expand only the touched cells, in their own chart, with the same
    // identity as the regional population. Older palettes stay replayable.
    if (forest) {
        const auto reality=s.point.reality.empty() ? std::to_string(s.graph.seed) : s.point.reality;
        const auto revision=grid ? grid->revision : (s.point.revision.empty() ? "1" : s.point.revision);
        const auto key=land::populationKey(host,reality,revision);
        sources=[&,key,provider=std::optional<land::Community>{}](Address cell,const Value& value) mutable {
            if (!provider) provider=community(*rules.find("botanist.community"),
                                             botanist::Pool::generate(host.id,"1",host.seed),false);
            return crownSources(*provider,key,cell,value,sphere,disksOnGround);
        };
    }
#endif
    std::map<Address,QJsonObject> cache;
    double resolution = subdivisions*step*sphere;
    // A nested terrain measurement must never replace the caller's evidence.
    QScopedValueRollback<QJsonObject> restore(shoreline);
    for (int face=0;face<6;++face) {
        const auto axes = land::cube::frames[face];
        const double height = dot(axes.up);
        if (height<minFaceComponent) continue;
        const auto range = [&](int axis) {
            const double centre = std::atan2(dot(axis),height)/step+side/2;
            double lo=centre, hi=centre;
            if (draw) {
                // On each chart the ratio is linear-fractional with a
                // positive denominator. Extrema lie at rectangle corners.
                const auto [f,left,top,right,bottom]=*draw;
                for (int x : {left,right}) for (int z : {top,bottom}) {
                    const auto p=onSphere(f,x,z,1.);
                    const auto component=[&](int a){ return (a<0 ? -1 : 1)*p[std::abs(a)-1]; };
                    const double t=std::atan2(component(axis),component(axes.up))/step+side/2;
                    lo=std::min(lo,t);
                    hi=std::max(hi,t);
                }
            }
            return std::pair{std::max(0,int(std::floor(lo-margin))),
                             std::min(side-1,int(std::floor(hi+margin)))};
        };
        const auto [left,right] = range(axes.east);
        const auto [top,bottom] = range(axes.south);
        for (int z=top;z<=bottom;++z) for (int x=left;x<=right;++x) {
            const Address cell{face,x/subdivisions,z/subdivisions};
            auto [it,fresh] = cache.try_emplace(cell);
            if (fresh) {
                it->second = habitat(s,host,rules,cell,stones,plants,layers,sphere,draw!=nullptr,resolution,sources);
                surveys.append(QJsonObject{{"cell",QJsonArray{face,cell[1],cell[2]}},{"inputs",it->second}});
                const auto crowns=it->second.take("crowns").toArray();
                const auto stand=it->second["community"].toObject();
                const bool wash=it->second.contains("shelter") &&
                    (it->second.contains("plants") || it->second.value("canopy").toDouble()>0.);
                if (!crowns.empty() || wash) {
                    it->second["forest"]=forests.size();
                    const auto site=stand["inputs"].toObject();
                    QJsonObject cellSite{{"crowns",crowns},{"moisture",site["moisture"]}};
                    if (wash) {
                        cellSite["shelter"]=it->second["shelter"];
                        cellSite["density"]=stand["cover"].toObject()["density"];
                    }
                    forests.append(cellSite);
                }
            }
            auto plot = it->second;
            const auto owner = std::to_string(face)+"/"+std::to_string(x)+"/"+std::to_string(z);
            plot["seed"] = QString::number(keyed(seed,owner));
            plot["owner"] = QJsonArray{face,x,z};
            plot["axes"] = QJsonArray{axes.up,axes.east,axes.south};
            plots.append(plot);
        }
    }
    const QJsonArray centre{sphere*up[0],sphere*up[1],sphere*up[2]};
    QJsonObject request{{"op","window"},{"sphere",sphere},{"side",side},{"centre",centre},
                        {"radius",s.point.radius},{"plots",plots}};
    if (!forests.isEmpty()) request["forests"]=forests;
    if (draw) {
        QJsonArray bounds;
        for (int i : *draw) bounds.append(i);
        request["draw"]=bounds;
        request["chart_side"]=faceRegions*cellsPerRegion*plotsPerCell;
    }
    if (layers) {
        QJsonArray disks;
        for (const auto& d : disksOnGround) {
            const auto& [x,y,z] = d.up;
            const double distance = sphere*std::hypot(x-up[0],y-up[1],z-up[2]);
            if (distance > d.radiusM+s.point.radius+support+.1) continue;
            disks.append(QJsonObject{{"id",QString::fromStdString(d.id)},{"radius_m",d.radiusM},
                {"body_m",QJsonArray{sphere*x,sphere*y,sphere*z}}});
        }
        request["layers"] = QJsonObject{{"infill",infill},{"exclusions",disks},
                                         {"tallgrass",s.graph.module.extensions.contains("tallgrass.patch")}};
    }
    auto result = invoke(seed,request);
    if (layers) result["support_m"] = support;
    Observation out(result.take("value").toDouble());
    result["centre_m"] = centre;
    result["sides"] = side;
    result["surveys"] = surveys;
    out.value.whole = std::make_shared<const QJsonObject>(result);
    out.resolutionM = resolution;
    out.validity = draw ? "Body-fixed ground/1. Half-open plot ownership after contact resolution." :
                   "Body-fixed ground/1. Disk clips centres on the terrain reference sphere. "
                   "Owner UV increases along cube east and south. Coarse habitat sampled per cell.";
    return out;
}
} // namespace patch
