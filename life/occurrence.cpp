#include <life/occurrence.h>
#include <cmath>
#include <set>
#include <stdexcept>

namespace life {
namespace {
using graph::Ask, graph::Value;
bool scalar(const Value& v) {
    return v.is() && !v.isText && v.list.empty() && std::isfinite(v.number);
}

Value draw(Ask& a, const OccurrenceBinding& binding) {
    const auto& world = a.value(binding.worldId.c_str());
    const auto& key = a.value(binding.generatorKey.c_str());
    for (auto field : {&world,&key}) {
        if (!field->is() || !field->isText || !field->list.empty() || field->text.empty())
            return Value::nothing("Need a canonical world identity and generator key as text");
    }
    const auto stream = graph::keyed(occurrenceRevision,"life.occurrence");
    const auto bits = graph::keyed(graph::keyed(stream,key.text),world.text);
    // Six decimal places survive graph serialization. The largest draw is
    // 0.999999 so even a draw near the upper endpoint passes a fraction of 1.
    return double(bits % 1000000) / 1000000.;
}

struct Decision {Value outcome; std::string reason;};
Decision decide(Ask& a, const OccurrenceBinding& binding) {
    const auto& eligible = a.value(binding.eligible.c_str());
    const auto& age = a.value(binding.ageGyr.c_str());
    const auto& roll = a.value("biosphere-draw");
    const auto& minimum = a.value("biosphere-min-age");
    const auto& fraction = a.value("biosphere-fraction");
    const auto unknown = [](const std::string& why) {return Decision{Value::nothing(why),why};};
    if (!scalar(eligible) || (eligible.number != 0 && eligible.number != 1))
        return unknown("Climate eligibility must be 0 or 1" + (eligible.is() ? std::string{} : ". " + eligible.none));
    if (!scalar(age) || age.number < 0) return unknown("Missing or invalid world age in Gyr");
    if (!scalar(roll) || roll.number < 0 || roll.number >= 1)
        return unknown(roll.is() ? "Invalid scenario draw" : roll.none);
    if (!scalar(minimum) || minimum.number < 0 || !scalar(fraction) || fraction.number < 0 || fraction.number > 1)
        return unknown("Invalid occurrence scenario");
    if (!eligible.number) return {"sterile","Climate excluded by this scenario"};
    if (age.number < minimum.number) return {"sterile","World younger than the scenario minimum age"};
    if (roll.number >= fraction.number) return {"sterile","Eligible world outside the scenario fraction"};
    return {"established","Eligible world inside the scenario fraction"};
}
} // namespace

void registerOccurrence(graph::Module& module, const OccurrenceBinding& binding, Scenario scenario) {
    if (!std::isfinite(scenario.fraction) || scenario.fraction < 0 || scenario.fraction > 1 ||
        !std::isfinite(scenario.minimumAgeGyr) || scenario.minimumAgeGyr < 0)
        throw std::invalid_argument("life.occurrence needs an explicit fraction in [0,1] and nonnegative minimum age in Gyr");
    const std::set<std::string> inputs{binding.worldId,binding.generatorKey,binding.eligible,binding.ageGyr};
    if (binding.parentKind.empty() || binding.worldKind.empty() || inputs.size() != 4 || inputs.count(""))
        throw std::invalid_argument("life.occurrence needs a parent and world kind and four distinct world properties");
    using R = graph::Requirement;
    const auto& world = binding.worldKind;
    module.extend("life.occurrence",{{R::Node,world},{R::Edge,binding.parentKind,world},
        {R::Property,world,binding.worldId},{R::Property,world,binding.generatorKey},
        {R::Property,world,binding.eligible},{R::Property,world,binding.ageGyr,"Gyr"}},
        [&](graph::Module& m) {
            graph::Kinds worlds = 0;
            for (const auto& kind : m.kinds) if (kind.name == world) worlds = kind.bit;
            const auto rule = [&](const char* name, const char* unit, const char* method, auto work) {
                m.rules.push_back({name,unit,worlds,method,work,{},binding.part});
            };
            rule("biosphere-revision","","Life occurrence algorithm revision",[](Ask&) {return occurrenceRevision;});
            rule("biosphere-fraction","","Scenario fraction of eligible mature worlds with life",
                 [scenario](Ask&) {return scenario.fraction;});
            rule("biosphere-min-age","Gyr","Scenario minimum age for establishment",
                 [scenario](Ask&) {return scenario.minimumAgeGyr;});
            rule("biosphere-draw","","Deterministic scenario draw from canonical generator key and world identity",
                 [binding](Ask& a) {return draw(a,binding);});
            rule("biosphere","","Scenario occupancy from climate eligibility, age and draw below fraction",
                 [binding](Ask& a) {
                     auto decision = decide(a,binding);
                     a.say(decision.reason);
                     return decision.outcome;
                 });
            rule("biosphere-reason","","Reason for scenario occupancy",
                 [binding](Ask& a) -> Value {
                     if (a.stated("biosphere")) return "Occupancy supplied directly by host";
                     return decide(a,binding).reason;
                 });
        });
}
} // namespace life
