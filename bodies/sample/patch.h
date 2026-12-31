#pragma once
#include "sample.h"
#include <QJsonObject>
#include <set>
#include <string_view>

namespace patch {
struct Selection {
    std::set<std::string> names;
    bool accept(std::string_view);
    void install(graph::Module&, graph::Providers&, QJsonObject& shoreline) const;
};
QJsonObject invoke(std::uint64_t, const QJsonObject&);
graph::Observation window(graph::Sample&, graph::Entry&, const graph::Providers&, QJsonObject& shoreline,
                          bool stones, bool plants, bool layers, bool infill);
void describe(QJsonObject&, const std::string&, const graph::Value&);
}
