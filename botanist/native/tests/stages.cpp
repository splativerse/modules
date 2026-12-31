#include <botanist/stages.h>
#include <algorithm>
#include <cmath>
#include <iostream>
#include <limits>
#include <set>
#include <stdexcept>
using namespace botanist;
using graph::Status;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

int main() try {
    graph::Point site{"garden",{0,0,0},55,4,2,"reality","3"};
    auto pool = Pool::generate("garden","1",42);
    pool.lineages.resize(4);
    const Form forms[]{Form::Tuft,Form::Pole,Form::Compact,Form::Branching};
    for (int i=0;i<4;++i) {
        auto& member = pool.lineages[i];
        member.form = forms[i];
        member.stratum = i ? Stratum::Canopy : Stratum::Ground;
        member.potentialHeightM = i ? 60 : 1;
        member.moisture = .5;
        member.temperatureK = 290;
        member.spatialKey = 1; // All four local forms share a reachable patch.
    }
    Site base{Occupancy::Established,"Test community",290.,.5,300.,1.,2.};
    const auto mix = sample(pool,site,base);
    CHECK(mix.members.size()==4);
    GrowthSite weather{"Illustrative test case",800000.,9.81,1.2,0.,0.};
    weather.gasDensityKgM3.resolutionM = 1000;
    const auto assumptions = exampleGrowthScenario();
    const auto result = resolveGrowth(mix,weather,assumptions);
    CHECK(result.site.source==weather.source && result.site.gravityMps2.value.number==9.81);
    CHECK(result.viable.status==Status::Available && result.viable.value.number==4);
    CHECK(result.viable.resolutionM==1000 && result.shapes.size()==4 && result.trials.size()==24);
    for (size_t i=0;i<4;++i) {
        const auto& m = mix.members[i];
        const auto& s = result.shapes[i];
        CHECK(s.lineageId==m.lineage.id && s.form==m.lineage.form && s.stratum==m.lineage.stratum);
        CHECK(s.fraction==m.fraction && s.heightM<=m.lineage.potentialHeightM);
        CHECK(s.crownRadiusM==s.heightM*assumptions.forms.at(s.form).crownRadiusRatio);
        CHECK(s.budget.remainingPa>=0 && s.budget.stemRemainingNm>=0 && s.budget.anchorageRemainingNm>=0);
        double tallest = 0;
        for (const auto& t : result.trials) if (t.check.lineageId==s.lineageId) {
            CHECK(t.check.point.frame=="garden" && t.check.point.seconds==55);
            CHECK(t.check.budget && t.plant.loads.size()==2);
            const auto repeated = screenGrowth(mix.point,m.lineage,weather,t.plant);
            CHECK(t.check.supported.value.number==repeated.supported.value.number);
            CHECK(t.check.budget->remainingPa==repeated.budget->remainingPa);
            CHECK((t.check.supported.value.number==1)==t.exclusions.empty());
            if (t.check.supported.value.number) tallest = t.plant.heightM;
        }
        CHECK(s.heightM==tallest);
        if (s.form==Form::Branching) {
            CHECK(s.heightM==30);
            CHECK(std::abs(s.budget.flowLossPa - 40*30*std::pow(.16/.012,2))<1e-6);
        }
    }

    auto low = weather;
    low.gravityMps2 = 1.;
    const auto reduced = resolveGrowth(mix,low,assumptions);
    CHECK(reduced.shapes.size()==4);
    for (const auto& shape : reduced.shapes)
        if (shape.form==Form::Branching) CHECK(shape.heightM==60);
    auto gust = weather;
    gust.gustMps = 30.;
    const auto exposed = resolveGrowth(mix,gust,assumptions);
    bool limited = false;
    for (const auto& t : exposed.trials)
        if (t.check.budget->anchorageRemainingNm<0) limited = true;
    CHECK(limited);
    for (const auto& shape : exposed.shapes)
        if (shape.form==Form::Branching) CHECK(shape.heightM<30);

    // Re-screen individual sizes using the actual growth equations, under
    // changing gravity, wind, water pressure and inherited height limits.
    for (const auto* report : {&result, &reduced, &exposed}) {
        for (const auto& shape : report->shapes) {
            if (shape.form==Form::Tuft) continue;
            std::set<double> heights;
            double projected = 0;
            auto one = mix;
            std::erase_if(one.members,[&](const Member& m){return m.lineage.id!=shape.lineageId;});
            for (int i=0; i<256; ++i) {
                const auto id = "root/"+std::to_string(i);
                const auto h = woodyHeight(*report,shape,id);
                CHECK(h>=.3*shape.heightM && h<=shape.heightM);
                CHECK(woodyHeight(*report,shape,id)==h);
                heights.insert(h);
                projected += (h/shape.heightM)*(h/shape.heightM);
                auto individual = assumptions;
                individual.heightFractions = {h/one.members.at(0).lineage.potentialHeightM};
                const auto sized = resolveGrowth(one,report->site,individual);
                CHECK(sized.shapes.size()==1 && sized.shapes[0].crownRadiusM<=shape.crownRadiusM);
                CHECK(woodyHeight(sized,sized.shapes[0],id)==sized.shapes[0].heightM);
                CHECK(sized.shapes[0].meanAreaRatio==1.);
            }
            const double shortest = assumptions.heightFractions.front()*one.members[0].lineage.potentialHeightM;
            CHECK(std::abs(projected/256-shape.meanAreaRatio)<.08);
            CHECK(*heights.begin()>=shortest);
            CHECK(*heights.rbegin()>.98*shape.heightM);
            if (shortest<.3*shape.heightM) {
                CHECK(heights.size()>200 && *heights.begin()<.5*shape.heightM);
                CHECK(std::abs(shape.meanAreaRatio-.72)<1e-9);
                CHECK(projected/256>.64 && projected/256<.80);
            }
        }
    }
    // A weaker pressure budget removes tall forms without redistributing their cover.
    auto small = weather;
    small.availablePa = 125000.;
    const auto shortOnly = resolveGrowth(mix,small,assumptions);
    CHECK(shortOnly.shapes.size()==1 && shortOnly.shapes.front().form==Form::Tuft);
    for (const auto& m : mix.members)
        if (m.lineage.form==Form::Tuft) CHECK(shortOnly.shapes.front().fraction==m.fraction);
    auto fragile = assumptions;
    fragile.stemStrengthPa = 0;
    const auto broken = resolveGrowth(mix,gust,fragile);
    CHECK(broken.viable.value.number==0 && broken.shapes.empty());
    for (const auto& t : broken.trials)
        CHECK(!t.exclusions.empty() && t.check.budget->stemRemainingNm<0);
    weather.availablePa = 0.;
    const auto dry = resolveGrowth(mix,weather,assumptions);
    CHECK(dry.viable.status==Status::Available && dry.viable.value.number==0);
    CHECK(!dry.trials.front().exclusions.empty());
    weather.gustMps = graph::Observation::absent(Status::Unknown,"no local gust data");
    const auto unknown = resolveGrowth(mix,weather,assumptions);
    CHECK(unknown.viable.status==Status::Unknown && unknown.shapes.empty());
    CHECK(!unknown.trials.front().check.budget && !unknown.trials.front().exclusions.empty());
    auto invalid = assumptions;
    invalid.heightFractions = {.5,.2};
    CHECK(resolveGrowth(mix,low,invalid).viable.status==Status::Unsupported);
    invalid = assumptions;
    invalid.forms.erase(Form::Pole);
    CHECK(resolveGrowth(mix,low,invalid).viable.status==Status::Missing);
    invalid = assumptions;
    invalid.reservePa = std::numeric_limits<double>::quiet_NaN();
    CHECK(resolveGrowth(mix,low,invalid).viable.status==Status::Unsupported);

    base.occupancy = Occupancy::Unknown;
    CHECK(resolveGrowth(sample(pool,site,base),{},{}).viable.status==Status::Unknown);
    base.occupancy = Occupancy::Sterile;
    const auto empty = resolveGrowth(sample({},site,base),{},{});
    CHECK(empty.viable.status==Status::Available && empty.viable.value.number==0 && empty.trials.empty());
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
