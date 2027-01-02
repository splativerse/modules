#pragma once
#include "region_population.h"
#include <QJsonArray>

namespace patch {
// Bind the same registered community for a regional page or a ground disk.
land::Community community(const graph::Provider&, const botanist::Pool&, bool tallgrass);
QJsonArray crownSources(const land::Community&,std::uint64_t key,std::array<int,3> cell,
                        const graph::Value&,double sphere,std::span<const frames::GroundDisk>);
}
