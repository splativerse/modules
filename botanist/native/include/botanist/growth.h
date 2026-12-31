#pragma once
#include <botanist/community.h>

namespace botanist {

// Measurements for a proposed growth stage at one site. The positive water
// potential budget excludes gravity, which is counted once by screenGrowth.
struct GrowthSite {
    std::string source;
    graph::Observation availablePa = graph::Observation::absent(graph::Status::Missing,"water potential difference");
    graph::Observation gravityMps2 = graph::Observation::absent(graph::Status::Missing,"effective gravity");
    graph::Observation gasDensityKgM3 = graph::Observation::absent(graph::Status::Missing,"gas density");
    graph::Observation windMps = graph::Observation::absent(graph::Status::Missing,"steady wind");
    graph::Observation gustMps = graph::Observation::absent(graph::Status::Missing,"design gust");
};

struct ProjectedArea {
    double areaM2, dragCoefficient, leverM;
};

// The caller supplies geometry, transport and mechanical capacities at this
// specific height. A new candidate requires its own path resistance and loads.
struct Plant {
    double heightM;
    double liquidDensityKgM3, flowM3s, resistancePaSM3, reservePa;
    double stemLimitNm, anchorageLimitNm;
    std::vector<ProjectedArea> loads;
};

struct Budget {
    double liftPa, flowLossPa, remainingPa; // remaining after reserve
    double steadyNm, gustNm, stemRemainingNm, anchorageRemainingNm;
    double heightRemainingM;
};
struct GrowthCheck {
    graph::Point point;
    std::string lineageId;
    graph::Observation supported; // 1 passes all constraints, 0 fails
    std::optional<Budget> budget; // unavailable if inputs are missing or invalid
};

// A hypothetical form can be screened even in a currently sterile habitat.
GrowthCheck screenGrowth(const graph::Point&, const Lineage&, const GrowthSite&, const Plant&);

} // namespace botanist
