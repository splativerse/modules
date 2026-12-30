#include <life/plantae.h>
#include <algorithm>
#include <cmath>
#include <numbers>
#include <numeric>
#include <stdexcept>

namespace life::plantae {
namespace {

void check(double value, double low, double high, const char* field) {
    if (!(value >= low && value <= high)) throw std::invalid_argument(field);
}

double unit(double x) { return std::clamp(x, 0., 1.); }
double mix(double a, double b, double t) { return a + t * (b - a); }

Season season(const Recipe& p) {
    constexpr double rad = std::numbers::pi / 180;
    const double lat = p.latitude * rad, phase = p.orbit * rad;
    const double tilt = std::sin(p.tilt * rad);
    const double decl = std::asin(tilt * std::sin(phase));
    const double a = std::sin(lat) * std::sin(decl);
    const double b = std::cos(lat) * std::cos(decl);
    const double amplitude = std::abs(std::sin(lat)) * tilt;
    Season s{};
    s.daylight = b < 1e-12
        ? (std::abs(a) < 1e-12 ? 12 : a > 0 ? 24 : 0)
        : (24 / std::numbers::pi) * std::acos(std::clamp(-a / b, -1., 1.));
    s.temp = p.temp - 32 * (amplitude - a);
    s.rest = std::max(unit((11.75 - s.daylight) / 3), unit((9 - s.temp) / 8));
    s.autumn = std::cos(phase) * std::sin(lat) < 0;
    s.transition = unit(amplitude * 4) * unit(1 - std::abs(s.daylight - 12) / 3.5);
    s.loss = p.deciduous / 100 * std::max(s.rest, s.transition * (s.autumn ? .29 : .52));
    s.activity = (1 - s.rest) * (1 - p.dieback / 100);
    if (p.dieback == 100) s.state = "Standing dead";
    else if (s.rest == 1) s.state = "Dormant";
    else if (p.dieback > 0) s.state = "Partial dieback";
    else if (s.transition > .4 && p.deciduous > 0) s.state = s.autumn ? "Senescing" : "Leafing out";
    else if (s.rest > 0) s.state = s.autumn ? "Slowing" : "Waking";
    else s.state = "Active";
    return s;
}

// Four photon bands in catalog order, from 400 to 750 nm.
constexpr double spectra[][4] = {
    {.08, .14, .43, .35}, {.27, .30, .31, .12}, {.15, .64, .16, .05}, {.67, .22, .09, .02}
};
constexpr double responses[][4] = {
    {.87, .46, 1, .12}, {1, .84, .30, .05}, {.55, 1, .62, .10}, {.37, .48, .94, .83}
};
constexpr double substrates[] = {.41, .57, 1, .79};

} // namespace

void validate(const Recipe& p) {
    check(p.tilt, 0, 90, "tilt");
    check(p.latitude, -90, 90, "latitude");
    check(p.orbit, 0, 359, "orbit");
    check(p.deciduous, 0, 100, "deciduous");
    check(p.dieback, 0, 100, "dieback");
    check(p.retention, 0, 100, "retention");
    check(p.wetness, 0, 100, "wetness");
    check(p.temp, -5, 40, "temp");
    check(int(p.soil), 0, int(Soil::Clay), "soil");
    check(p.pressure, 30, 180, "pressure");
    check(p.oxygen, 2, 38, "oxygen");
    check(p.co2, 100, 2400, "co2");
    check(p.light, 10, 2000, "light");
    check(int(p.spectrum), 0, int(Spectrum::BlueRich), "spectrum");
    check(p.storage, 0, 100, "storage");
    check(int(p.extension), 0, int(Extension::Twining), "extension");
    check(int(p.reproduction), 0, int(Reproduction::Nuts), "reproduction");
    check(p.stature, .025, 100, "stature");
    check(p.habit, 0, 100, "habit");
    check(p.forks, 0, 100, "forks");
    check(p.spread, 0, 100, "spread");
    check(p.support, 0, 100, "support");
    check(p.blade, 0, 100, "blade");
    check(int(p.pigment), 0, int(Pigment::Obsidian), "pigment");
}

Expression express(const Recipe& p, Resources current, std::optional<Resources> history) {
    validate(p);
    Expression e{};
    e.season = season(p);
    e.submerged = unit((p.wetness - 75) / 25);
    const double supply = unit(p.wetness / 55 * substrates[int(p.soil)]);
    const double deviation = (p.temp - mix(23, 15, e.submerged)) / 20;
    e.warmth = std::exp(-deviation * deviation);
    e.pCO2Pa = p.pressure * p.co2 / 1000;
    e.pO2KPa = p.pressure * p.oxygen / 100;
    const double carbon = std::max(0., e.pCO2Pa - .21 * e.pO2KPa * std::exp(.04 * (p.temp - 25)));
    const double air = carbon / (carbon + 17 + .65 * e.pO2KPa) * e.pO2KPa / (e.pO2KPa + 1.5);
    e.gas = mix(air, .54, e.submerged);
    const auto& bands = spectra[int(p.spectrum)];
    e.match = std::inner_product(bands, bands + 4, responses[int(p.pigment)], 0.);

    struct Uptake { double water, usable, irradiance, energy; };
    const auto uptake = [&](Resources site) {
        check(site.transmission, 0, 1, "transmission");
        if (!std::isfinite(site.waterDelta)) throw std::invalid_argument("waterDelta");
        const double water = mix(unit(supply + site.waterDelta), 1, e.submerged);
        const double usable = e.match * p.light * site.transmission;
        const double light = usable / (usable + 310);
        const double energy = unit(1.57 * std::sqrt(e.gas * light * e.warmth) * (.17 + .83 * water));
        return Uptake{water, usable, light, energy};
    };
    const auto structure = uptake(history.value_or(current));
    e.structuralWater = structure.water;
    e.shade = 1 - structure.irradiance;
    e.potentialEnergy = structure.energy;
    e.habit = p.habit / 100;
    const double support = p.support / 100;
    e.wood = support * (1 - e.submerged);
    e.storage = p.storage / 100 * (1 - e.submerged);
    e.succulent = e.storage * unit((.8 - support) * 2);
    e.bottle = e.storage * unit((support - .52) * 2.5);
    e.spread = p.spread / 100;
    e.blade = p.blade / 100;
    e.reach = p.stature * (.12 + .88 * structure.energy) * (1 - .18 * e.submerged);
    e.lift = mix(.05 + .95 * e.habit, .9, e.submerged);
    e.branch = p.forks / 100 * (.38 + .62 * structure.energy) * (1 - .45 * e.submerged);
    e.width = e.blade * (.47 + .53 * structure.water) * (1.17 - .29 * structure.irradiance);

    const auto now = history ? uptake(current) : structure;
    e.water = now.water;
    e.usable = now.usable;
    e.energy = now.energy * e.season.activity;
    return e;
}

} // namespace life::plantae
