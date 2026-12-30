#pragma once
#include <cstdint>
#include <optional>
#include <string_view>

namespace life::plantae {

inline constexpr int recipeRevision = 1;

enum class Soil { Rock, Sand, Loam, Clay };
enum class Spectrum { RedRich, Daylight, GreenRich, BlueRich };
enum class Pigment { Chlorophyll, Amber, Plum, Obsidian };
enum class Extension { Upright, Rhizome, Runner, Twining };
enum class Reproduction { None, Flowers, Berries, Nuts };

// Explicit reference controls from plantae/catalog.json. Defaults describe
// the laboratory specimen only. Hosts must resolve their own inputs first.
struct Recipe {
    std::uint32_t seed = 1729;
    double tilt = 23.44, latitude = 45, orbit = 90; // degrees
    double deciduous = 0, dieback = 0, retention = 75; // percent
    double wetness = 55, temp = 22; // 0..100, Celsius
    Soil soil = Soil::Loam;
    double pressure = 101, oxygen = 21, co2 = 420; // kPa, volume %, ppm
    double light = 900; // micromoles of photons per square metre per second
    Spectrum spectrum = Spectrum::Daylight;
    double storage = 0;
    Extension extension = Extension::Upright;
    Reproduction reproduction = Reproduction::None;
    double stature = 3; // metres
    double habit = 72, forks = 68, spread = 64, support = 66, blade = 78;
    Pigment pigment = Pigment::Chlorophyll;

    bool operator==(const Recipe&) const = default;
};

struct Resources {
    double transmission = 1; // fraction of incident light reaching this plant
    double waterDelta = 0;   // additive change in fractional supply
};

struct Season {
    double daylight, temp, rest, activity, loss, transition; // hours, Celsius, fractions
    bool autumn;
    std::string_view state;
};

struct Expression {
    Season season;
    double submerged, warmth, pCO2Pa, pO2KPa, gas, match;
    // Structure uses historical resources where supplied.
    double structuralWater, shade, potentialEnergy;
    double habit, wood, storage, succulent, bottle, spread, blade;
    double reach, lift, branch, width; // reach in metres
    // Current resources and active energy after rest and dieback.
    double water, usable, energy;
};

// Throw std::invalid_argument on unsupported controls. No implicit conversions
// from a host site's physical measurements or assumptions about establishment.
void validate(const Recipe&);
Expression express(const Recipe&, Resources current = {},
                   std::optional<Resources> history = {});

} // namespace life::plantae
