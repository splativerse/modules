#pragma once
#include <botanist/growth.h>
#include <map>

namespace botanist {

// Ratios refer to total height. Crown drag uses the frontal area as a
// fraction of the crown's circular plan area.
struct GrowthForm {
    double crownRadiusRatio, stemRadiusRatio;
    double frontalFraction, crownLeverRatio, crownDrag;
};

struct GrowthScenario {
    std::string source;
    std::vector<double> heightFractions; // increasing fractions of the inherited height
    double liquidDensityKgM3, flowM3sPerM2; // flow per square metre of crown plan
    double resistancePaSPerM2, reservePa;  // resistance coefficient times height / stem area
    double stemStrengthPa, stemDrag, anchorageNmPerM2; // anchorage per square metre of crown plan
    std::map<Form,GrowthForm> forms;
};
GrowthScenario exampleGrowthScenario();

struct GrowthShape {
    std::string lineageId;
    Form form;
    Stratum stratum;
    double fraction; // original projected cover in this stratum
    double heightM, crownRadiusM;
    Budget budget;
    // Mean plan area over supported sizes, relative to the mature crown.
    double meanAreaRatio = 1.;
};
struct GrowthTrial {
    Plant plant;
    double crownRadiusM;
    GrowthCheck check;
    std::vector<std::string> exclusions;
};
struct GrowthReport {
    graph::Observation viable; // count of lineages with at least one passing stage
    std::vector<GrowthShape> shapes; // tallest passing trial per member, in community order
    std::vector<GrowthTrial> trials; // includes failed stages and missing budgets
    GrowthSite site; // measured or assumed loads used for all trials
};

// A static design screen at the community contact. The caller supplies
// conditions for that same footprint. No age, history or placement implied.
GrowthReport resolveGrowth(const Community&, const GrowthSite&, const GrowthScenario&);

// Use a woody shape from resolveGrowth and a stable root ID. Scale the
// entire plant uniformly from this report's tested proportions.
inline constexpr int woodyHeightRevision = 1;
double woodyHeight(const GrowthReport&, const GrowthShape&, const std::string& rootId);

} // namespace botanist
