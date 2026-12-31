#include <botanist/stages.h>
#include <algorithm>
#include <cmath>
#include <numbers>
#include <stdexcept>

namespace botanist {

GrowthScenario exampleGrowthScenario() {
    return {"Illustrative vascular growth assumptions v1. Uncalibrated.",
            {.05,.1,.25,.5,.75,1.}, 1000.,4e-8,1e9,100000.,25e6,.8,1500.,
            {{Form::Tuft,      {.30,.020,.65,.55,.65}},
             {Form::Pole,      {.055,.010,.30,.90,.35}},
             {Form::Compact,   {.25,.018,.75,.65,.55}},
             {Form::Branching, {.16,.012,.45,.75,.50}}}};
}

namespace {
constexpr double sizeRange = .7;
// Integrate max(floor, 1 - sizeRange*u³)² for a uniform size draw.
// Above the crossing u the shortest passing trial sets the height.
double meanAreaRatio(double floor) {
    const double u = std::cbrt(std::clamp((1.-floor)/sizeRange,0.,1.));
    const double d = sizeRange*u*u*u;
    return u*(1.-d/2.+d*d/7.) + (1.-u)*floor*floor;
}

bool positive(double v) { return std::isfinite(v) && v > 0; }
bool nonnegative(double v) { return std::isfinite(v) && v >= 0; }
bool fraction(double v) { return v > 0 && v <= 1; }

GrowthTrial trial(const graph::Point& point, const Lineage& lineage, const GrowthSite& site,
                  const GrowthScenario& scenario, const GrowthForm& form, double heightM) {
    const double crown = heightM * form.crownRadiusRatio;
    const double stem = heightM * form.stemRadiusRatio;
    const double plan = std::numbers::pi * crown * crown;
    const double section = std::numbers::pi * stem * stem;
    // A straight hydraulic path and a round stem in bending. Keep the
    // exposed stem and crown as separate loads with different lever arms.
    Plant plant{heightM, scenario.liquidDensityKgM3, scenario.flowM3sPerM2 * plan,
                scenario.resistancePaSPerM2 * heightM / section, scenario.reservePa,
                scenario.stemStrengthPa * section * stem / 4, scenario.anchorageNmPerM2 * plan,
                {{2*stem*heightM,scenario.stemDrag,.5*heightM},
                 {plan*form.frontalFraction,form.crownDrag,form.crownLeverRatio*heightM}}};
    auto check = screenGrowth(point,lineage,site,plant);
    std::vector<std::string> reasons;
    if (!check.budget) {
        reasons.push_back(check.supported.value.none);
    } else if (!check.supported.value.number) {
        const auto& b = *check.budget;
        if (site.availablePa.value.number == 0) reasons.emplace_back("No water potential difference");
        if (b.remainingPa < 0) reasons.emplace_back("Insufficient hydraulic pressure");
        if (b.stemRemainingNm < 0) reasons.emplace_back("Stem bending limit exceeded");
        if (b.anchorageRemainingNm < 0) reasons.emplace_back("Anchorage limit exceeded");
        if (b.heightRemainingM < 0) reasons.emplace_back("Inherited height exceeded");
    }
    return {std::move(plant),crown,std::move(check),std::move(reasons)};
}
} // namespace

GrowthReport resolveGrowth(const Community& community, const GrowthSite& site, const GrowthScenario& scenario) {
    using graph::Status;
    if (community.cover.status != Status::Available) return {community.cover,{},{},site};
    GrowthReport out{0.,{},{},site};
    out.viable.resolutionM = community.cover.resolutionM;
    out.viable.validity = community.cover.validity;
    if (community.members.empty()) return out;
    const auto absent = [&](Status status, const std::string& why) {
        out.viable.status = status;
        out.viable.value = graph::Value::nothing(why);
        out.shapes.clear();
        return std::move(out);
    };
    if (scenario.source.empty() || scenario.heightFractions.empty())
        return absent(Status::Missing,"Supply growth assumptions and trial heights");
    if (!positive(scenario.liquidDensityKgM3) || !positive(scenario.flowM3sPerM2) ||
        !nonnegative(scenario.resistancePaSPerM2) || !nonnegative(scenario.reservePa) ||
        !nonnegative(scenario.stemStrengthPa) || !positive(scenario.stemDrag) ||
        !nonnegative(scenario.anchorageNmPerM2))
        return absent(Status::Unsupported,"Invalid growth scenario");
    double last = 0;
    for (double part : scenario.heightFractions) {
        if (!fraction(part) || part <= last)
            return absent(Status::Unsupported,"Expected increasing trial fractions in (0, 1]");
        last = part;
    }
    out.viable.validity += " " + scenario.source + " " + site.source;
    for (const auto& member : community.members) {
        const auto& line = member.lineage;
        const auto found = scenario.forms.find(line.form);
        if (found == scenario.forms.end())
            return absent(Status::Missing,"No growth assumptions for " + line.id);
        const auto& form = found->second;
        if (!positive(form.crownRadiusRatio) || !positive(form.stemRadiusRatio) ||
            !fraction(form.frontalFraction) || !fraction(form.crownLeverRatio) || !positive(form.crownDrag))
            return absent(Status::Unsupported,"Invalid growth geometry for " + line.id);
        const auto first = out.trials.size();
        double shortest = line.potentialHeightM;
        for (double part : scenario.heightFractions) {
            auto& stage = out.trials.emplace_back(trial(community.point,line,site,scenario,form,
                                                        part * line.potentialHeightM));
            const auto& answer = stage.check.supported;
            if (answer.resolutionM)
                out.viable.resolutionM = std::max(out.viable.resolutionM.value_or(0.),*answer.resolutionM);
            // One unresolved trial leaves the tallest viable stage unknown.
            if (answer.status != Status::Available) return absent(answer.status,answer.value.none);
            if (answer.value.number) shortest = std::min(shortest,stage.plant.heightM);
        }
        for (size_t i = out.trials.size(); i > first; --i) {
            const auto& stage = out.trials[i-1];
            if (!stage.check.supported.value.number) continue;
            out.shapes.push_back({line.id,line.form,line.stratum,member.fraction,
                                  stage.plant.heightM,stage.crownRadiusM,*stage.check.budget,
                                  line.form == Form::Tuft ? 1. : meanAreaRatio(shortest/stage.plant.heightM)});
            break;
        }
    }
    out.viable.value.number = double(out.shapes.size());
    return out;
}

double woodyHeight(const GrowthReport& report, const GrowthShape& shape, const std::string& rootId) {
    if (rootId.empty() || shape.form == Form::Tuft || report.viable.status != graph::Status::Available)
        throw std::invalid_argument("Supply a woody growth shape and root ID from a resolved site");
    double shortest = shape.heightM;
    for (const auto& trial : report.trials)
        if (trial.check.lineageId == shape.lineageId && trial.check.supported.value.is()
            && trial.check.supported.value.number == 1)
            shortest = std::min(shortest,trial.plant.heightM);

    // Illustrative size distribution. Favour established crowns, with
    // smaller individuals down to 30% of the local maximum. Under trial()
    // similarity, lift and flow loss scale as h, wind and stem strength
    // as h³ and anchorage as h². Shrinking a passing plant is safe.
    const auto key = graph::keyed(woodyHeightRevision,"life.woodyHeight");
    const double u = double(graph::keyed(key,rootId) >> 11) * 0x1p-53;
    return std::max(shortest,shape.heightM*(1.-sizeRange*u*u*u));
}
} // namespace botanist
