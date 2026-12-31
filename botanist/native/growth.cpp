#include <botanist/growth.h>
#include "validation.h"
#include <algorithm>
#include <cmath>

namespace botanist {
GrowthCheck screenGrowth(const graph::Point& point, const Lineage& lineage,
                         const GrowthSite& site, const Plant& plant) {
    using graph::Observation, graph::Status;
    detail::validatePoint(point);
    const auto nonnegative = [](double v) { return std::isfinite(v) && v >= 0; };
    const auto positive = [](double v) { return std::isfinite(v) && v > 0; };
    GrowthCheck result{point,lineage.id,0.,{}};
    auto& answer = result.supported;
    answer.validity = site.source;
    answer.resolutionM = point.resolutionM;
    auto absent = [&](Status status, const std::string& why) {
        answer.status = status;
        answer.value = graph::Value::nothing(why);
        return result;
    };
    if (site.source.empty()) return absent(Status::Missing,"Missing loading conditions source");
    if (lineage.id.empty() || !positive(lineage.potentialHeightM) || !positive(plant.heightM) ||
        !positive(plant.liquidDensityKgM3) || !positive(plant.flowM3s) ||
        !nonnegative(plant.resistancePaSM3) || !nonnegative(plant.reservePa) ||
        !nonnegative(plant.stemLimitNm) || !nonnegative(plant.anchorageLimitNm))
        return absent(Status::Unsupported,"Invalid plant traits");
    if (plant.loads.empty()) return absent(Status::Missing,"Missing projected load areas");
    double momentFactor = 0;
    for (const auto& load : plant.loads) {
        if (!positive(load.areaM2) || !positive(load.dragCoefficient) ||
            !positive(load.leverM) || load.leverM > plant.heightM)
            return absent(Status::Unsupported,"Invalid area, drag coefficient or lever arm");
        momentFactor += load.areaM2 * load.dragCoefficient * load.leverM;
    }
    struct Input { const char* name; const Observation& field; };
    for (const auto& input : {Input{"availablePa",site.availablePa},{"gravityMps2",site.gravityMps2},
                              {"gasDensityKgM3",site.gasDensityKgM3},{"windMps",site.windMps},
                              {"gustMps",site.gustMps}}) {
        const auto& field = input.field;
        if (field.resolutionM) {
            if (!positive(*field.resolutionM)) return absent(Status::Unsupported,"Invalid input resolution");
            answer.resolutionM = std::max(answer.resolutionM.value_or(0.),*field.resolutionM);
        }
        if (field.status != Status::Available)
            return absent(field.status,std::string(input.name) + ": " + field.value.none);
        if (!field.value.is() || field.value.isText || !field.value.list.empty() || !nonnegative(field.value.number))
            return absent(Status::Unsupported,std::string("Invalid ") + input.name);
    }

    const auto moment = [&](double speed) {return .5 * site.gasDensityKgM3.value.number * speed * speed * momentFactor;};
    const double steady = moment(site.windMps.value.number);
    const double gust = moment(site.gustMps.value.number);
    const double peak = std::max(steady,gust);
    const double lift = plant.liquidDensityKgM3 * site.gravityMps2.value.number * plant.heightM;
    const double loss = plant.flowM3s * plant.resistancePaSM3;
    const double remaining = site.availablePa.value.number - lift - loss - plant.reservePa;
    if (!std::isfinite(steady) || !std::isfinite(gust) || !std::isfinite(remaining))
        return absent(Status::Unsupported,"Load calculation outside numeric range");
    const double heightMargin = lineage.potentialHeightM - plant.heightM;
    result.budget = Budget{lift,loss,remaining,steady,gust,plant.stemLimitNm-peak,plant.anchorageLimitNm-peak,heightMargin};
    answer.value.number = site.availablePa.value.number > 0 && remaining >= 0 && peak <= plant.stemLimitNm &&
                          peak <= plant.anchorageLimitNm && heightMargin >= 0;
    answer.validity += ". Candidate stage under steady wind and design gust. Uncertainty uncalibrated.";
    return result;
}
} // namespace botanist
