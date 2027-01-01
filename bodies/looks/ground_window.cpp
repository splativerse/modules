#include "ground_window.h"
#include "../sample/community.h"
#include "../sample/cube_grid.h"
#include "../sample/frames.h"
#include "../sample/land_site.h"
#include "../sample/patch.h"
#include "../sample/shore_fragments.h"
#include <QJsonArray>
#include <QScopedValueRollback>
#include <cmath>
#include <numbers>
#include <map>

namespace looks {
namespace {
using namespace land::cube;
constexpr int width = cellsPerRegion*plotsPerCell;

// Ray's level-zero page has 64 terrain intervals and eight habitat
// intervals. The centre height and normal use the terrain filter.
double terrainCellM(double radiusM) { return (width/64.)*(radiusM/surface::terrainRadiusM); }

}

void GroundWindow::install(graph::Module& module,const QJsonObject& profile,double radiusM,
                           const QJsonObject& terrain) {
    if (!(radiusM>=100000 && radiusM<=20000000)) throw std::invalid_argument("Invalid ground survey radius");
    grid.radiusM=radiusM;
    grid.terrain=terrain;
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
    if (selection.names.contains("planet") != !terrain.isEmpty() ||
        (!terrain.isEmpty() && std::abs(terrain["recipe"].toObject()["radiusKm"].toDouble()*1000.-radiusM)>.01))
        throw std::invalid_argument("Planet ground profile requires its terrain snapshot");
    module=frames::world(std::move(module));
    using R=graph::Requirement;
    module.registerCapabilities("ray.terrain",{{"region",{"1"}}});
    module.extend("bodies.surface.footprint",{{R::Capability,"ray.terrain","region",{},{"1"}}},[](auto&){});
    providers.add({"ray.terrain.wet-share","",stars::Planet,
        [this](auto& s,auto&){ return measure(s.point); },true,true,"1","Measured regional wet fraction"});
    surface::registerShoreFragments(module,providers);
    land::registerProviders(module,providers,!selection.names.contains("community"));
    selection.install(module,providers,shoreline,&grid);
    tall=selection.names.contains("tallgrass");
}

// The shared graph query visits the canonical centres of the survey cells.
// Never substitute the nearest available reading across a missing boundary.
graph::Observation GroundWindow::measure(const graph::Point& p) const {
    using namespace land::cube;
    if (!current) return graph::Observation::absent(graph::Status::Missing,"No terrain bound");
    const auto& r=*current;
    const auto sphere=r.radiusM;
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
        wet.resolutionM=terrainCellM(sphere);
        wet.value.whole=std::make_shared<const surface::Footprint>(surface::Footprint{
            degrees*std::atan2(y,std::hypot(x,z)),degrees*std::atan2(x,z),sphere,cell.groundM,
            cell.seaLevelM,cell.grade,cell.groundM<=cell.seaLevelM});
        return wet;
    }
    return graph::Observation::absent(graph::Status::Missing,"Outside the regional survey");
}

QJsonObject GroundWindow::draw(graph::Graph& world,graph::Entry& host,const land::Region& region,
                               double seconds,const QJsonArray& box) {
    if (!providers.find("ground.layers")) throw std::invalid_argument("Missing ground profile");
    const auto sphere=grid.radiusM;
    if (box.size()!=4 || region.radiusM!=sphere) throw std::invalid_argument("Expected plates detail bounds");
    const int x=box[0].toInt(-1), z=box[1].toInt(-1);
    const int right=box[2].toInt(-1), bottom=box[3].toInt(-1);
    if (x<0 || z<0 || right>width || bottom>width || right<=x || bottom<=z || right-x>16 || bottom-z>16)
        throw std::invalid_argument("Expected up to 16 by 16 on-page plots");
    const int u=region.x*width, v=region.z*width;
    QScopedValueRollback<const land::Region*> bind(current,&region);
    QScopedValueRollback<patch::DrawBounds> clip(grid.bounds,{region.face,u+x,v+z,u+right,v+bottom});
    const auto site=land::cube::onSphere(region.face,u+.5*(x+right),v+.5*(z+bottom),sphere);
    // Bound distance to any corner along the two chart axes for exclusions.
    const double radius=(right-x+bottom-z)*std::numbers::pi*sphere/(4.*width*faceRegions);
    graph::Sample query(world,providers,{host.id,site,seconds,radius});
    const auto& result=query.inspect(host.id,"ground.layers");
    if (!result.value.is()) throw std::runtime_error(result.value.none);
    QJsonObject out;
    patch::describe(out,"ground.layers",result.value);
    return out["patch"].toObject();
}

QJsonObject GroundWindow::inspect(graph::Graph& world,graph::Entry& host,const land::Region& region,
                                  double seconds,const QJsonObject& q) {
    if (!providers.find("ground.layers")) throw std::invalid_argument("Missing ground profile");
    const auto sphere=grid.radiusM;
    const double x=q["x"].toDouble(-1), z=q["z"].toDouble(-1), radius=q["radius"].toDouble(-1);
    if (!(x>=0 && x<width && z>=0 && z<width && radius>0 && radius<=2 && region.radiusM==sphere))
        throw std::invalid_argument("Expected an on-page disk up to 2 m on the terrain reference sphere");
    QScopedValueRollback<const land::Region*> bind(current,&region);
    const auto site=land::cube::onSphere(region.face,region.x*width+x,region.z*width+z,sphere);
    graph::Sample query(world,providers,{host.id,site,seconds,radius});
    const auto& result=query.inspect(host.id,"ground.layers");
    QJsonObject out{{"status",graph::nameOf(result.status)},{"surveyPitch",land::cube::plotsPerCell},
                    {"terrainCellM",terrainCellM(sphere)}};
    if (result.value.is()) patch::describe(out,"ground.layers",result.value);
    else out["reason"]=QString::fromStdString(result.value.none);
    // Contact remains inspectable where a wet neighbour prevents dry detail.
    if (!grid.terrain.isEmpty()) {
        const auto& surface=query.inspect(host.id,"planet.surface");
        if (!surface.value.is()) throw std::runtime_error(surface.value.none);
        QJsonObject record;
        patch::describe(record,"planet.surface",surface.value);
        out["surface"]=record["patch"];
    }
    return out;
}
}

namespace looks {
std::optional<land::Community> GroundWindow::community(const botanist::Pool& pool) const {
    const auto* provider=providers.find("botanist.community");
    if (!provider) return {};
    return patch::community(*provider,pool,tall);
}
}
