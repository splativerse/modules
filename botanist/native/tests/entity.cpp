#include <botanist/entity.h>
#include <iostream>
#include <limits>
#include <stdexcept>

using namespace botanist;
using graph::Status;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

static void rejects(auto fn) {
    try { fn(); } catch (const std::invalid_argument&) { return; }
    throw std::runtime_error("Expected invalid argument");
}

int main() try {
    graph::Module m;
    m.program = "test";
    m.root = "station";
    m.kinds = {{1,"station",{{2,"rooms","room"}}},{2,"habitat"}};
    m.there = "present";
    m.order = "rank";
    m.rules = {{"rooms","",1,"Two rooms",[](graph::Ask&){return 2.;}},
               {"present","",2,"Present",[](graph::Ask&){return 1.;}},
               {"rank","",2,"First",[](graph::Ask&){return 1.;}}};
    graph::Graph g(m,42);
    const auto& rooms = g.children(g.root());
    const auto& room = rooms.at(0)->id;
    const auto& other = rooms.at(1)->id;
    const graph::Point at{room,{1,2,3},-7,4,2,"garden","1"};
    const Entity root{"grass","sedge","",Form::Tuft,Stratum::Ground,1.,2.,0.,.34,false};
    const Entity shoot{"shoot","sedge","grass",Form::Tuft,Stratum::Ground,1.1,2.3,359.,.24,true};
    const Entity tree{"tree","oak","",Form::Branching,Stratum::Canopy,-1.,1.,30.,9.,false};
    auto patch = std::make_shared<const Population>(at,"local",std::vector{shoot,tree,root});
    CHECK(patch->find("grass")==&patch->entities().at(2) && !patch->find("absent"));
    CHECK(patch->find(patch->find("shoot")->parentId)==patch->find("grass"));
    CHECK(patch->find("shoot")->dense && patch->poolId=="local");
    const Population reordered(at,"local",{root,shoot,tree});
    CHECK(reordered.find("grass")->heightM==patch->find("grass")->heightM);

    graph::Providers registry;
    CHECK(graph::Sample(g,registry,at).inspect(room,"life.population").status==Status::Missing);
    rejects([&]{ registerPopulation(registry,2,nullptr); });
    registerPopulation(registry,2,patch);
    rejects([&]{ registerPopulation(registry,2,patch); });
    graph::Sample request(g,registry,at);
    const auto& result = request.inspect(room,"life.population");
    CHECK(result.status==Status::Available && result.value.number==3 && result.resolutionM==2);
    CHECK(result.value.whole==patch);
    CHECK(request.inspect(other,"life.population").status==Status::Unsupported);
    CHECK(request.inspect(m.root,"life.population").status==Status::Inapplicable);
    auto mismatch = [&](auto change) {
        auto p = at;
        change(p);
        graph::Sample query(g,registry,p);
        const auto& r = query.inspect(room,"life.population");
        CHECK(r.status==Status::Unsupported && !r.value.whole && !r.value.is());
    };
    mismatch([&](auto& p){ p.frame=other; });
    mismatch([](auto& p){ p.metres[1]++; });
    mismatch([](auto& p){ p.seconds++; });
    mismatch([](auto& p){ p.radius++; });
    mismatch([](auto& p){ p.resolutionM.reset(); });
    mismatch([](auto& p){ p.reality="other"; });
    mismatch([](auto& p){ p.revision="2"; });

    graph::Providers empty;
    registerPopulation(empty,2,std::make_shared<const Population>(at,"local",std::vector<Entity>{}));
    graph::Sample bare(g,empty,at);
    const auto& zero = bare.inspect(room,"life.population");
    CHECK(zero.status==Status::Available && zero.value.number==0 && zero.value.whole);

    // The primary lives in a neighbour and contributes no second record.
    const ExternalParents links{{root.id,{other,root.lineageId,root.form,root.stratum}}};
    graph::Providers border;
    const auto copied = [&] {
        const Population source(at,"local",{shoot},links);
        return std::make_shared<const Population>(source);
    }();
    registerPopulation(border,2,copied);
    graph::Sample edge(g,border,at);
    const auto& one = edge.inspect(room,"life.population");
    CHECK(one.value.whole==copied && one.value.number==1);
    const auto* child = copied->find(shoot.id);
    CHECK(child && !copied->find(child->parentId));
    CHECK(copied->externalParents.at(child->parentId).owner==other);
    CHECK(patch->find(child->parentId)->lineageId==child->lineageId);
    rejects([&]{ Population(at,"local",{root,shoot},links); });
    auto badLink = [&](auto change) {
        auto altered = links;
        change(altered.at(root.id));
        rejects([&]{ Population(at,"local",{shoot},altered); });
    };
    badLink([](auto& p){ p.owner.clear(); });
    badLink([](auto& p){ p.lineageId="other"; });
    badLink([](auto& p){ p.form=Form::Pole; });
    badLink([](auto& p){ p.stratum=Stratum::Canopy; });

    rejects([&]{ Population(at,"",{}); });
    rejects([&]{ auto p=at; p.reality.clear(); Population(p,"local",{}); });
    rejects([&]{ Population(at,"local",{root,root}); });
    rejects([&]{ Population(at,"local",{shoot}); });
    auto invalid = [&](auto change) {
        auto e = shoot;
        change(e);
        rejects([&]{ Population(at,"local",{root,e}); });
    };
    invalid([](auto& e){ e.id.clear(); });
    invalid([](auto& e){ e.lineageId.clear(); });
    invalid([](auto& e){ e.parentId=e.id; });
    invalid([](auto& e){ e.lineageId="other"; });
    invalid([](auto& e){ e.form=Form::Pole; });
    invalid([](auto& e){ e.stratum=Stratum::Canopy; });
    invalid([](auto& e){ e.heightM=0.; });
    invalid([](auto& e){ e.heightM=std::numeric_limits<double>::infinity(); });
    invalid([](auto& e){ e.turnDeg=360.; });
    invalid([](auto& e){ e.northM=std::numeric_limits<double>::quiet_NaN(); });
    return 0;
} catch (const std::exception& e) {
    std::cerr << e.what() << '\n';
    return 1;
}
