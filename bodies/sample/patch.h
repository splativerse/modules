#pragma once
#include "sample.h"
#include <QJsonObject>
#include <array>
#include <set>
#include <string_view>

namespace patch {
// Active only during one synchronous regional sample. Inspection uses the disk.
using DrawBounds = std::array<int,5>;
struct Selection {
    std::set<std::string> names;
    bool accept(std::string_view);
    void install(graph::Module&, graph::Providers&, QJsonObject& shoreline,
                 const DrawBounds* draw=nullptr) const;
};
// Body-wide source used by both the sampler and stream publication.
void registerFinish(graph::Module&, graph::Providers&, QJsonObject profile);
QJsonObject finishProfile();
QJsonObject invoke(std::uint64_t, const QJsonObject&);
graph::Observation window(graph::Sample&, graph::Entry&, const graph::Providers&, QJsonObject& shoreline,
                          bool stones, bool plants, bool layers, bool infill, const DrawBounds* draw);
void describe(QJsonObject&, const std::string&, const graph::Value&);
}
