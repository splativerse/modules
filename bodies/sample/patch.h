#pragma once
#include "sample.h"
#include <QJsonObject>
#include <set>
#include <string_view>

namespace patch {
struct Selection {
    std::set<std::string> names;
    bool accept(std::string_view);
    void install(graph::Module&, graph::Providers&) const;
};
void describe(QJsonObject&, const std::string&, const graph::Value&);
}
