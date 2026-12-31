#pragma once
#include "../sample/region_population.h"
#include <sample.h>
#include <QJsonObject>

namespace looks {
// Callbacks refer to this registry and a single synchronous page request.
class GroundWindow {
    graph::Providers providers;
    QJsonObject shoreline;
    const land::Region* current = nullptr;
    graph::Observation measure(const graph::Point&) const;
public:
    GroundWindow() = default;
    GroundWindow(const GroundWindow&) = delete;
    void install(graph::Module&, const QJsonObject&);
    QJsonObject inspect(graph::Graph&, graph::Entry&, const land::Region&, double, const QJsonObject&);
};
}
