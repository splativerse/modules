#include <botanist/community.h>
#include <botanist/placement.h>
#include <cmath>
#include <iostream>
#include <stdexcept>
using namespace botanist;
using graph::Status, graph::Observation;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

static bool same(const Community& a, const Community& b) {
    if (a.poolId != b.poolId || a.members.size() != b.members.size() ||
        a.cover.value.list != b.cover.value.list || a.exclusions != b.exclusions) return false;
    for (size_t i = 0; i < a.members.size(); ++i)
        if (a.members[i].lineage.id != b.members[i].lineage.id ||
            a.members[i].lineage.potentialHeightM != b.members[i].lineage.potentialHeightM ||
            a.members[i].fraction != b.members[i].fraction) return false;
    return true;
}

// An authored room can supply the entire chain without planet properties.
// Use two climate observations on the same floor and revisit the first.
static void habitatPlacement() {
    graph::Module m;
    m.program = "test";
    m.root = "station";
    m.kinds = {{1,"station",{{2,"rooms","room"}}},{2,"habitat"}};
    m.there = "present";
    m.order = "rank";
    m.rules = {{"rooms","",1,"One room",[](graph::Ask&){return 1.;}},
               {"present","",2,"Present",[](graph::Ask&){return 1.;}},
               {"rank","",2,"First",[](graph::Ask&){return 1.;}}};
    graph::Graph g(m,42);
    const auto room = g.children(g.root()).front()->id;
    const auto pool = std::make_shared<Pool>(Pool::generate("garden","1",42));
    graph::Providers registry;
    registerCommunity(registry,2,[&](auto&,auto&){return pool;},[](graph::Sample& s,auto&) {
        const double seasonalLight = s.point.seconds == 0 ? 180. : 0.;
        return Site{Occupancy::Established,"Room observations",294.,.65,seasonalLight,.8,2.};
    });
    graph::Point at{room,{0,0,0},0,4,2,"example","1"};
    auto roots = [&](double seconds) {
        at.seconds = seconds;
        graph::Sample request(g,registry,at);
        const auto cover = std::static_pointer_cast<const Community>(request.get(room,"life.cover").whole);
        CHECK(cover && cover->poolId == pool->id && cover->point.seconds == seconds && cover->point.frame == room);
        const GrowthSite loads{"Room loads",800000.,9.81,1.2,2.,5.};
        const auto growth = resolveGrowth(*cover,loads,exampleGrowthScenario());
        return place(growth,"garden/floor/0/0",cover->patchWidthM(),6,13);
    };
    const auto first = roots(0);
    CHECK(!first.empty() && roots(86400).empty());
    const auto back = roots(0);
    CHECK(first.size() == back.size());
    for (size_t i=0; i<first.size(); ++i)
        CHECK(first[i].id==back[i].id && first[i].eastM==back[i].eastM &&
              first[i].northM==back[i].northM && first[i].turnDeg==back[i].turnDeg);
    at.frame = m.root;
    graph::Sample outside(g,registry,at);
    CHECK(outside.inspect(m.root,"life.cover").status == Status::Inapplicable);
    CHECK(outside.inspect(room,"life.cover").status == Status::Unsupported);
}

int main() try {
    habitatPlacement();
    const auto pool = Pool::generate("garden","1",42);
    const graph::Point point{"habitat",{0,0,0},0,4,2,"example","1"};
    const Site habitat{Occupancy::Established,"Test garden",294.,.65,180.,.8,2.};
    const auto a = sample(pool,point,habitat);
    CHECK(a.cover.status == Status::Available && !a.cover.uncertainty);
    CHECK(a.poolId == "life-1-14862763889736697544");
    CHECK(a.members.size() > 2 && !a.exclusions.empty());
    CHECK(std::abs(a.cover.value.list[0] - .6808346862) < 1e-8);
    CHECK(std::abs(a.cover.value.list[1] - .3959475761) < 1e-8);
    CHECK(a.members[0].fraction > a.members[1].fraction);
    CHECK(Pool::generate("garden","2",42).id != pool.id);
    CHECK(Pool::generate("garden","1",43).id != pool.id);
    const auto b = sample(Pool::generate("second","1",42),point,habitat);
    CHECK(a.poolId != b.poolId && a.cover.value.list != b.cover.value.list);
    CHECK(!b.members.empty() && a.members.front().lineage.id != b.members.front().lineage.id);

    // A fixed habitat can have a single supplied species.
    Pool fixed{"resident",{a.members.front().lineage}};
    const auto resident = sample(fixed,point,habitat);
    CHECK(resident.members.size() == 1 && resident.members[0].lineage.id == fixed.lineages[0].id);
    fixed.lineages.push_back(fixed.lineages.front());
    const auto duplicate = sample(fixed,point,habitat);
    CHECK(duplicate.cover.status == Status::Unsupported && duplicate.members.empty());
    CHECK(duplicate.cover.value.none.find("duplicate") != std::string::npos);
    fixed.lineages.pop_back();
    fixed.lineages.front().moisture = 3;
    CHECK(sample(fixed,point,habitat).cover.status == Status::Unsupported);
    auto invalid = point;
    invalid.radius = -1;
    try { sample(pool,invalid,habitat); CHECK(false); }
    catch (const std::invalid_argument&) {}

    // Bare rock, clearing, woodland and wet margin. Revisit in reverse at another epoch.
    auto rock=habitat, clearing=habitat, margin=habitat;
    rock.rooting = 0.;
    clearing.moisture = .18;
    margin.moisture = .94;
    const std::array<Site,4> sites{rock,clearing,habitat,margin};
    std::vector<Community> walk;
    for (int i=0; i<4; ++i) {
        auto q = point;
        q.metres[0] = 16*(i-2);
        walk.push_back(sample(pool,q,sites[i]));
    }
    CHECK(walk.front().members.empty() && !walk.front().exclusions.empty());
    CHECK(walk[1].cover.value.list[1] < walk[2].cover.value.list[1]);
    CHECK(!walk.back().members.empty());
    for (int i=3; i>=0; --i) {
        auto q = walk[i].point;
        q.seconds = -60.*i;
        CHECK(same(walk[i],sample(Pool::generate("garden","1",42),q,sites[i])));
    }
    auto other = point;
    other.metres[0] = 25000;
    CHECK(a.cover.value.list != sample(pool,other,habitat).cover.value.list);
    other = point;
    other.radius = 32;
    auto broad = sample(pool,other,habitat);
    CHECK(!same(a,broad) && broad.cover.resolutionM == 2.);
    auto wide = point;
    wide.resolutionM = 64.;
    const auto filtered = sample(pool,wide,habitat);
    CHECK(same(broad,filtered) && filtered.cover.resolutionM == 64.);
    CHECK(filtered.patchWidthM() == 64. && filtered.point.radius == 4.);

    // One 10-degree climate band, two contacts 8 m apart. Input support
    // remains coarse while modeled variation follows the requested disk.
    auto coarse = habitat;
    coarse.resolutionM = 64.;
    coarse.temperatureK.resolutionM = 1'100'000.;
    coarse.temperatureK.uncertainty = 3.;
    const auto local = sample(pool,point,coarse);
    CHECK(same(a,local) && local.patchWidthM() == 8.);
    CHECK(local.cover.resolutionM == 1'100'000. && !local.cover.uncertainty);
    CHECK(local.site.temperatureK.uncertainty == 3. && local.site.resolutionM == 64.);
    CHECK(local.cover.validity.find("assumed uniform") != std::string::npos);
    auto nearby = point;
    nearby.metres[0] = 8;
    const auto adjacent = sample(pool,nearby,coarse);
    CHECK(same(adjacent,sample(pool,nearby,habitat)));
    CHECK(std::abs(adjacent.cover.value.list[0] - local.cover.value.list[0]) > .01);
    CHECK(same(filtered,sample(pool,wide,coarse)));

    Site s;
    CHECK(sample(pool,point,s).cover.status == Status::Unknown);
    s.occupancy = Occupancy::Established;
    s.source = "Incomplete";
    CHECK(sample(pool,point,s).cover.status == Status::Missing);
    s = habitat;
    s.moisture = Observation::absent(Status::Unknown,"unmeasured");
    CHECK(sample(pool,point,s).cover.status == Status::Unknown);
    s.moisture = Observation::absent(Status::Inapplicable,"no substrate");
    CHECK(sample(pool,point,s).cover.status == Status::Inapplicable);
    s.moisture = -1.;
    CHECK(sample(pool,point,s).cover.status == Status::Unsupported);
    s.moisture = 0.;
    CHECK(sample(pool,point,s).cover.value.list == std::vector<double>({0,0}));
    s.occupancy = Occupancy::Sterile;
    const auto sterile = sample({},point,s);
    CHECK(sterile.cover.status == Status::Available && sterile.members.empty());
    CHECK(sterile.cover.value.list == std::vector<double>({0,0}));

    graph::Module m;
    m.program = "test";
    m.root = "habitat";
    m.kinds.push_back({1,"habitat"});
    graph::Graph graph(m,42);
    graph::Providers registry;
    CHECK(graph::Sample(graph,registry,point).inspect(m.root,"life.cover").status == Status::Missing);
    int pools=0, samples=0;
    auto source = [&](auto&,auto&) {++pools; return std::make_shared<Pool>(pool);};
    auto conditions = [&](graph::Sample& r,auto&) {++samples; CHECK(r.point.radius == 4); return habitat;};
    registerCommunity(registry,1,source,conditions);
    CHECK(registry.find("life.pool")->revision == "2");
    for (auto name : {"life.cover","life.ground-dominant","life.canopy-dominant"})
        CHECK(registry.find(name)->revision == "2");
    graph::Sample request(graph,registry,point);
    CHECK(request.get(m.root,"life.ground-dominant").text == a.members[0].lineage.id);
    CHECK(request.get(m.root,"life.canopy-dominant").text == a.members[1].lineage.id);
    CHECK(request.get(m.root,"life.pool").text == a.poolId);
    CHECK(request.get(m.root,"life.cover").list == a.cover.value.list);
    CHECK(samples == 1 && pools == 1);

    graph::Providers barren;
    registerCommunity(barren,1,[](auto&,auto&){return nullptr;},[&](auto&,auto&){return s;});
    graph::Sample island(graph,barren,point);
    CHECK(island.inspect(m.root,"life.pool").status == Status::Missing);
    CHECK(island.inspect(m.root,"life.cover").status == Status::Available);
    CHECK(island.inspect(m.root,"life.ground-dominant").status == Status::Inapplicable);

    graph::Providers conflict;
    conflict.add(*registry.find("life.canopy-dominant"));
    try {registerCommunity(conflict,1,source,conditions); CHECK(false);}
    catch (const std::invalid_argument&) {}
    CHECK(conflict.registered().size() == 1);
    try {registerCommunity(conflict,1,{},conditions); CHECK(false);}
    catch (const std::invalid_argument&) {}
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
