#include "plantae_input.h"
#include <cmath>
#include <limits>

using namespace life::plantae;

static void rejected(Recipe p, Resources now = {}, std::optional<Resources> history = {}) {
    try { express(p, now, history); }
    catch (const std::invalid_argument&) { return; }
    throw std::runtime_error("invalid input accepted");
}

static void checkExpression() {
    CHECK(recipeRevision == 1);
    const auto standard = express({});
    CHECK(std::abs(standard.reach - 2.799391200144356) < 1e-12);
    CHECK(std::abs(standard.energy - .9240118182364986) < 1e-12);
    CHECK(std::abs(standard.season.daylight - 15.425892413189418) < 1e-12);
    CHECK(standard.season.state == "Active");
    const auto shaded = express({}, {0, -1}, Resources{});
    CHECK(shaded.energy == 0 && shaded.water == 0 && shaded.usable == 0);
    CHECK(shaded.reach == standard.reach && shaded.width == standard.width);
    CHECK(shaded.branch == standard.branch && shaded.potentialEnergy == standard.energy);
    CHECK(express({}, {0, -1}).reach < shaded.reach);
    const auto submerged = express({.wetness=100, .storage=100}, {1, -1});
    CHECK(submerged.wood == 0 && submerged.storage == 0 && submerged.water == 1);
    CHECK(submerged.gas == .54);
    CHECK(express({.latitude=90, .orbit=90}).season.daylight == 24);
    CHECK(express({.latitude=-90, .orbit=90}).season.daylight == 0);
    CHECK(express({.latitude=90, .orbit=180}).season.daylight == 12);
    const auto dormant = express({.orbit=270, .deciduous=100});
    CHECK(dormant.season.state == "Dormant" && dormant.energy == 0 && dormant.season.loss == 1);
    CHECK(dormant.reach == standard.reach);
    CHECK(express({.orbit=270, .dieback=100}).season.state == "Standing dead");
    CHECK(express({.temp=5}).season.state == "Waking");
    CHECK(express({.orbit=270, .temp=23}).season.state == "Dormant");
    CHECK(express({.tilt=0, .orbit=180, .temp=5}).season.state == "Slowing");

    const double nan = std::numeric_limits<double>::quiet_NaN();
    for (auto field : {&Recipe::tilt, &Recipe::latitude, &Recipe::orbit, &Recipe::deciduous,
                       &Recipe::dieback, &Recipe::retention, &Recipe::wetness, &Recipe::temp,
                       &Recipe::pressure, &Recipe::oxygen, &Recipe::co2, &Recipe::light,
                       &Recipe::storage, &Recipe::stature, &Recipe::habit, &Recipe::forks,
                       &Recipe::spread, &Recipe::support, &Recipe::blade}) {
        Recipe p;
        p.*field = nan;
        rejected(p);
    }
    rejected({.orbit=360});
    rejected({.stature=.024});
    rejected({.pressure=181});
    rejected({.soil=Soil(-1)});
    rejected({.spectrum=Spectrum(4)});
    rejected({.pigment=Pigment(4)});
    rejected({.extension=Extension(4)});
    rejected({.reproduction=Reproduction(4)});
    rejected({}, {1.01});
    rejected({}, {1, nan});
    rejected({}, {}, Resources{-1});
}

int main(int argc, char**) try {
    checkExpression();
    if (argc > 1) replay([](const Recipe& p) {
        const auto e = express(p);
        std::cout << e.reach << ' ' << e.energy << ' ' << e.season.daylight << ' '
                  << e.season.state << '\n';
    });
    return 0;
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
}
