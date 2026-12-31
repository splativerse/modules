#include <botanist/growth.h>
#include <iostream>
#include <limits>
#include <stdexcept>
using namespace botanist;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

int main() try {
    const graph::Point point{"habitat",{0,0,0},0,4,2,"example","1"};
    const auto line = Pool::generate("garden","1",42).lineages[8];
    const Plant plant{20,1000,.00001,1.e9,5000,10000,9000,{{2,1,10},{4,1,15}}};
    const GrowthSite base{"Design cases",250000.,10.,1.,5.,10.};
    auto test = [&](const GrowthSite& site){ return screenGrowth(point,line,site,plant); };
    auto original = test(base);
    CHECK(original.supported.value.number == 1);
    CHECK(original.budget->liftPa == 200000);
    CHECK(original.budget->flowLossPa == 10000);
    CHECK(original.budget->remainingPa == 35000);
    CHECK(original.budget->steadyNm == 1000 && original.budget->gustNm == 4000);
    CHECK(original.budget->stemRemainingNm == 6000 && original.budget->anchorageRemainingNm == 5000);

    auto constrained = base;
    constrained.availablePa = 150000.;
    CHECK(test(constrained).budget->remainingPa == -65000);
    CHECK(test(constrained).supported.value.number == 0);
    constrained.gravityMps2 = 5.;
    CHECK(test(constrained).budget->remainingPa == 35000 && test(constrained).supported.value.number == 1);
    constrained.availablePa = 0.;
    CHECK(test(constrained).supported.value.number == 0);

    auto dense = base;
    dense.gasDensityKgM3 = 2.4;
    CHECK(test(dense).budget->stemRemainingNm == 400 && test(dense).budget->anchorageRemainingNm == -600);
    CHECK(test(dense).supported.value.number == 0);
    auto gust = base;
    gust.gustMps = 20.;
    CHECK(test(gust).budget->steadyNm == 1000 && test(gust).budget->gustNm == 16000);
    CHECK(test(gust).supported.value.number == 0);

    auto pole = plant;
    pole.loads.resize(1);
    const auto sheltered = screenGrowth(point,line,gust,pole);
    CHECK(sheltered.supported.value.number == 1 && sheltered.budget->gustNm == 4000);
    pole.resistancePaSM3 = 1.e10;
    CHECK(screenGrowth(point,line,gust,pole).budget->remainingPa < 0);
    pole.loads[0].leverM = 21;
    CHECK(screenGrowth(point,line,gust,pole).supported.status == graph::Status::Unsupported);

    gust.gustMps = graph::Observation::absent(graph::Status::Unknown,"gusts unmeasured");
    CHECK(test(gust).supported.status == graph::Status::Unknown && !test(gust).budget);
    CHECK(test({}).supported.status == graph::Status::Missing);
    const auto rejects = [&](graph::Point invalid) {
        try {screenGrowth(invalid,line,base,plant); CHECK(false);}
        catch (const std::invalid_argument&) {}
    };
    auto invalid = point;
    invalid.frame.clear();
    rejects(invalid);
    invalid = point;
    invalid.revision.clear();
    rejects(invalid);
    invalid = point;
    invalid.resolutionM = 0.;
    rejects(invalid);
    invalid = point;
    invalid.metres[0] = std::numeric_limits<double>::infinity();
    rejects(invalid);
    invalid = point;
    invalid.seconds = std::numeric_limits<double>::quiet_NaN();
    rejects(invalid);
    invalid = point;
    invalid.radius = -1.;
    rejects(invalid);
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
