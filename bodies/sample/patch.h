#pragma once
#include "sample.h"
#include <QJsonObject>
#include <array>
#include <set>
#include <string_view>

namespace patch {
// Surface debris adds two potential 20 cm contacts between rock and root.
inline constexpr double infillSupportM=1.25, depositSupportM=.40, minFaceComponent=.55;
// Active only during one synchronous regional sample. Inspection uses the disk.
using DrawBounds = std::array<int,5>;
struct WindowGrid {
    double radiusM;
    DrawBounds bounds{};
    QJsonObject terrain;
    bool forest = false;
    std::string revision = "1";
};
struct Selection {
    bool regionalCourse = false;
    QJsonObject approach;
    std::set<std::string> names;
    bool accept(std::string_view);
    void install(graph::Module&, graph::Providers&, QJsonObject& shoreline,
                 const WindowGrid* grid=nullptr) const;
};
// Body-wide source used by both the sampler and stream publication.
void registerFinish(graph::Module&, graph::Providers&, QJsonObject profile);
QJsonObject finishProfile();
QJsonObject invoke(std::uint64_t, const QJsonObject&);
QJsonObject siteRelief(const graph::Value&);
QJsonArray dryMaterials(const graph::Value&);
graph::Observation window(graph::Sample&, graph::Entry&, const graph::Providers&, QJsonObject& shoreline,
                          bool stones, bool plants, bool layers, bool infill, const WindowGrid* grid);
void describe(QJsonObject&, const std::string&, const graph::Value&);
}
