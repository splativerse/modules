#pragma once
#include "cube_grid.h"
#include <graph.h>

namespace land {
inline std::uint64_t populationKey(const graph::Entry& host,const std::string& reality,const std::string& revision) {
    return graph::keyed(graph::keyed(graph::keyed(host.seed,reality),revision),host.id);
}
inline std::string populationFace(std::uint64_t key,int face) {
    return "land/1/"+std::to_string(key)+"/"+std::to_string(face);
}
inline std::string populationPage(const std::string& face,int x,int z) {
    return face+"/"+std::to_string(x)+"/"+std::to_string(z);
}
inline std::string populationCell(const std::string& face,int x,int z) {
    constexpr int span=cube::cellsPerRegion;
    return populationPage(face,x/span,z/span)+"/"+std::to_string(z%span*span+x%span);
}
}
