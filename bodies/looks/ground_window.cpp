#include "ground_window.h"
#include "../sample/cube_grid.h"
#include "../sample/frames.h"
#include "../sample/land_site.h"
#include "../sample/patch.h"
#include "../sample/shore_fragments.h"
#include <QJsonArray>
#include <QScopedValueRollback>
#include <cmath>
#include <numbers>

namespace looks {
namespace {
using namespace land::cube;
constexpr int width = cellsPerRegion*plotsPerCell;
constexpr double sphere = surface::terrainRadiusM;
// Ray's level-zero page has 64 terrain intervals and eight habitat
// intervals. The centre height and normal use the terrain filter.
constexpr double terrainCellM = width/64.;

}

void GroundWindow::install(graph::Module& module,const QJsonObject& profile) {
    patch::Selection selection;
    bool life=false;
    if (profile["graph"]!="bodies.sample") throw std::invalid_argument("Expected bodies.sample profile");
    for (auto item : profile["modules"].toArray()) {
        const auto id=item.toString();
        if (id=="bodies.biosphere" && !life) life=true;
        else if (!id.startsWith("bodies.") || !selection.accept("--with="+id.mid(7).toStdString()))
            throw std::invalid_argument("Unknown or duplicate ground provider");
    }
    if (!life || (!selection.names.contains("ground-layers") && !selection.names.contains("ground-founders")))
        throw std::invalid_argument("Expected a habitat ground profile");
    module=frames::world(std::move(module));
    using R=graph::Requirement;
    module.registerCapabilities("ray.terrain",{{"region",{"1"}}});
    module.extend("bodies.surface.footprint",{{R::Capability,"ray.terrain","region",{},{"1"}}},[](auto&){});
    providers.add({"ray.terrain.wet-share","",stars::Planet,
        [this](auto& s,auto&){ return measure(s.point); },true,true,"1","Measured regional wet fraction"});
    surface::registerShoreFragments(module,providers);
    land::registerProviders(module,providers);
    selection.install(module,providers,shoreline);
}

// The shared graph query visits the canonical centres of the survey cells.
// Never substitute the nearest available reading across a missing boundary.
graph::Observation GroundWindow::measure(const graph::Point& p) const {
    using namespace land::cube;
    if (!current) return graph::Observation::absent(graph::Status::Missing,"No terrain bound");
    const auto& r=*current;
    int edge=0;
    for (int j=-1;j<=cellsPerRegion;++j) for (int i=-1;i<=cellsPerRegion;++i) {
        const bool local=i>=0 && i<cellsPerRegion && j>=0 && j<cellsPerRegion;
        const auto& cell=local ? r.cells[j*cellsPerRegion+i] : r.halo->at(edge++);
        const auto owner=land::cellAddress(r.face,r.x*cellsPerRegion+i,r.z*cellsPerRegion+j);
        if (!owner) continue;
        const auto [x,y,z]=onSphere(owner->face,(owner->x+.5)*plotsPerCell,(owner->z+.5)*plotsPerCell,sphere);
        if (std::hypot(p.metres[0]-x,p.metres[1]-y,p.metres[2]-z)>.001) continue;
        const auto& d=cell.up;
        if (std::hypot(sphere*d[0]-x,sphere*d[1]-y,sphere*d[2]-z)>.05)
            return graph::Observation::absent(graph::Status::Missing,"Terrain centre disagrees with owner");
        constexpr double degrees=180./std::numbers::pi;
        graph::Observation wet(cell.wetShare);
        wet.resolutionM=terrainCellM;
        wet.value.whole=std::make_shared<const surface::Footprint>(surface::Footprint{
            degrees*std::atan2(y,std::hypot(x,z)),degrees*std::atan2(x,z),sphere,cell.groundM,
            cell.seaLevelM,cell.grade,cell.groundM<=cell.seaLevelM});
        return wet;
    }
    return graph::Observation::absent(graph::Status::Missing,"Outside the regional survey");
}

QJsonObject GroundWindow::inspect(graph::Graph& world,graph::Entry& host,const land::Region& region,
                                  double seconds,const QJsonObject& q) {
    if (!providers.find("ground.layers")) throw std::invalid_argument("Missing ground profile");
    const double x=q["x"].toDouble(-1), z=q["z"].toDouble(-1), radius=q["radius"].toDouble(-1);
    if (!(x>=0 && x<width && z>=0 && z<width && radius>0 && radius<=2 && region.radiusM==sphere))
        throw std::invalid_argument("Expected an on-page disk up to 2 m on the plates reference sphere");
    QScopedValueRollback<const land::Region*> bind(current,&region);
    const auto site=land::cube::onSphere(region.face,region.x*width+x,region.z*width+z,sphere);
    graph::Sample query(world,providers,{host.id,site,seconds,radius});
    const auto& result=query.inspect(host.id,"ground.layers");
    QJsonObject out{{"status",graph::nameOf(result.status)},{"surveyPitch",land::cube::plotsPerCell},
                    {"terrainCellM",terrainCellM}};
    if (result.value.is()) patch::describe(out,"ground.layers",result.value);
    else out["reason"]=QString::fromStdString(result.value.none);
    return out;
}
}
