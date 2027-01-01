#pragma once
#include "../sample/region_population.h"
#include "../sample/patch.h"
#include "../sample/cube_grid.h"
#include <numbers>
#include <sample.h>
#include <QJsonObject>

#include <bitset>
#include <map>

namespace looks {
struct Prototypes;
class RegionRecords;
QJsonObject addGroundModels(Prototypes&, std::uint64_t seed, int standRevision, bool tall, bool pieces, bool forest);
// Callbacks refer to this registry and a single synchronous page request.
class GroundWindow {
    graph::Providers providers;
    bool tall=false, brush=false;
    QJsonObject shoreline;
    patch::WindowGrid grid{};
    static constexpr int variants=2;
    std::map<std::pair<QString,int>,double> heights;
    const land::Region* current = nullptr;
    graph::Observation measure(const graph::Point&) const;
public:
    static constexpr double minDrawRadiusM(bool forest) {
        return (patch::infillSupportM+(forest ? patch::depositSupportM : 0.))*land::cube::faceRegions*
            land::cube::cellsPerRegion/(patch::minFaceComponent*std::numbers::pi/2);
    }
    static constexpr int prototypeLimit=72;
    static constexpr int standPaletteSize=5*variants;
    GroundWindow() = default;
    GroundWindow(const GroundWindow&) = delete;
    void install(graph::Module&, const QJsonObject&, double radiusM, const QJsonObject& terrain);
    void models(const QJsonObject&, int revision, const std::string& terrainRevision);
    bool tallgrass() const { return tall; }
    bool tufts() const { return heights.contains({"tuft",1}); }
    bool stands() const { return heights.contains({"stand",0}); }
    double coverHeight(const QString& kind) const { return .8*height(kind,1); }
    struct Groups {
        static constexpr int pitch=4, side=128/pitch;
        static int bin(double x,double z) { return int(z/pitch)*side+int(x/pitch); }
        std::bitset<side*side> brush;
        std::vector<botanist::Entity> draws;
        std::map<std::string,int> variants;
        QJsonObject links;
    };
    Groups group(const land::Region&,const land::RegionPopulation&,bool audit) const;
    std::optional<land::Community> community(const botanist::Pool&) const;
    double height(const QString& kind,int variant) const { return heights.at({kind,variant}); }
    QJsonObject append(const QJsonObject&, const QJsonArray&, const Groups&, RegionRecords&, int& limited, bool audit) const;
    QJsonObject draw(graph::Graph&, graph::Entry&, const land::Region&, double, const QJsonArray&);
    QJsonObject inspect(graph::Graph&, graph::Entry&, const land::Region&, double, const QJsonObject&);
};
}
