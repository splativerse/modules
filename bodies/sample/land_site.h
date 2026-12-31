#pragma once
#include <sample.h>
#include <QJsonObject>

namespace land {
void registerProviders(graph::Module&, graph::Providers&,bool includeLife=true);
// A page binds its own terrain readings even when another query has
// already declared the land requirements on the same graph.
void bindProviders(graph::Providers&,bool includeLife=true);
void describe(QJsonObject& output, const graph::Value& cover);
void describeGrowth(QJsonObject& output, const graph::Value& growth);
}
