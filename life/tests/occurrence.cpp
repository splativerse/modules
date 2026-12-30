#include <life/occurrence.h>
#include <iostream>
#include <stdexcept>
using graph::Module, graph::Ask, graph::Value;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

namespace {
const life::OccurrenceBinding binding{"collection","world","world-id","key","eligible","age","life"};
const life::Scenario scenario{.5,1.};

Module host() {
    Module m;
    m.program = "fixture";
    m.root = "garden";
    m.kinds = {{1,"collection",{{2,"count","w"}}},{2,"world"}};
    m.there = "present";
    m.order = "rank";
    m.rules = {
        {"count","",1,"One site",[](Ask&){return 1.;}},
        {"present","",2,"Present",[](Ask&){return 1.;}},
        {"rank","",2,"First",[](Ask&){return 1.;}},
        {"world-id","",2,"Canonical identity",[](Ask& a) {return std::to_string(a.self().parent->seed);}},
        {"key","",2,"Generator",[](Ask&) {return "universe/42/r1";}},
        {"eligible","",2,"Same climate eligibility for all worlds",[](Ask&) {return 1.;}},
        {"age","Gyr",2,"Same age for all worlds",[](Ask&) {return 5.;}}
    };
    return m;
}
void rejects(Module module, life::OccurrenceBinding input, life::Scenario config) {
    const size_t before = module.rules.size();
    try { life::registerOccurrence(module,input,config); CHECK(false); }
    catch (const std::invalid_argument&) {}
    CHECK(module.rules.size() == before && module.extensions.empty());
}
Value read(const Module& module, std::uint64_t seed, const char* name,
           std::map<std::string, Value> values = {}) {
    graph::Graph g(module,seed);
    auto& world = *g.children(g.root()).front();
    world.stated = std::move(values);
    return g.get(world,name);
}
}

int main() try {
    Module m = host();
    CHECK(!m.rule(2,"biosphere"));
    auto broken = m;
    broken.kinds[0].growths.clear();
    rejects(broken,binding,scenario);
    broken = m;
    broken.rules.back().unit = "s";
    rejects(broken,binding,scenario);
    auto missing = binding;
    missing.eligible = "absent";
    rejects(m,missing,scenario);
    rejects(m,{},scenario);
    rejects(m,binding,{});
    rejects(m,binding,{1.1,0});
    rejects(m,binding,{.1,-1});

    life::registerOccurrence(m,binding,scenario);
    CHECK(m.extensions.count("life.occurrence") && m.rule(2,"biosphere")->part == "life");
    CHECK(graph::schemaOf(m).find("biosphere-revision") != std::string::npos);
    CHECK(read(m,1,"biosphere-revision").number == 1);
    CHECK(read(m,1,"biosphere-min-age").number == 1);
    CHECK(read(m,1,"biosphere-fraction").number == .5);
    CHECK(!m.rule(1,"biosphere"));
    for (const Value& invalid : {Value::nothing("unmeasured"),Value("yes"),Value(.5),Value(-1.),
                                 Value(std::vector<double>{1}),Value(std::numeric_limits<double>::quiet_NaN())}) {
        auto result = read(m,1,"biosphere",{{"eligible",invalid}});
        CHECK(!result.is() && !result.none.empty());
        CHECK(read(m,1,"biosphere-reason",{{"eligible",invalid}}).text == result.none);
    }
    CHECK(!read(m,1,"biosphere",{{"age",-1.}}).is());
    CHECK(!read(m,1,"biosphere",{{"world-id",Value::nothing("unbound")}}).is());
    CHECK(!read(m,1,"biosphere",{{"key",42.}}).is());

    auto sterile = host(), full = host();
    life::registerOccurrence(sterile,binding,{0.,1.});
    life::registerOccurrence(full,binding,{1.,1.});
    CHECK(read(full,1,"biosphere",{{"eligible",0.}}).text == "sterile");
    CHECK(read(full,1,"biosphere",{{"age",.9}}).text == "sterile");
    CHECK(read(full,1,"biosphere",{{"age",1.}}).text == "established");
    CHECK(read(full,1,"biosphere",{{"biosphere","sterile"}}).text == "sterile");
    CHECK(read(full,1,"biosphere-reason",{{"biosphere","sterile"}}).text.find("host") != std::string::npos);

    auto rediscovered = host();
    rediscovered.kinds[0].growths[0].letter = "renamed";
    life::registerOccurrence(rediscovered,binding,scenario);
    int established = 0;
    constexpr int count = 128;
    for (int seed=1; seed<=count; ++seed) {
        const auto roll = read(m,seed,"biosphere-draw").number;
        const auto state = read(m,seed,"biosphere").text;
        CHECK(roll >= 0 && roll < 1);
        CHECK(state == (roll < scenario.fraction ? "established" : "sterile"));
        CHECK(read(rediscovered,seed,"biosphere").text == state);
        CHECK(read(rediscovered,seed,"biosphere-draw").number == roll);
        CHECK(read(sterile,seed,"biosphere").text == "sterile");
        CHECK(read(full,seed,"biosphere").text == "established");
        CHECK(read(full,seed,"biosphere-draw").number == roll);
        established += state == "established";
    }
    CHECK(established == 66); // revision 1 fixture, with 62 equally eligible sterile controls
    CHECK(read(m,1,"biosphere-draw",{{"key","universe/42/r2"}}).number != read(m,1,"biosphere-draw").number);

    // Exercise the same bounded graph search as a host, including query rediscovery.
    m.tells = {"world-id","biosphere-draw","biosphere-reason"};
    const auto query = graph::queryOf(m,"biosphere=established");
    const auto rows = graph::search(m,{query},{},count,{},count);
    CHECK(rows.find("\"bodies\":" + std::to_string(established) + ",") != std::string::npos);
    CHECK(rows.find("\"biosphere\":\"established\"") != std::string::npos);
    CHECK(rows == graph::search(m,{query},{},count,{},count));
    std::cout << established << " established of " << count << " eligible worlds\n";
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
