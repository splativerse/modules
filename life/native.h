#pragma once
// Borrowed data only. See native/src/habitat.rs. Never retain caller storage.
#include <array>
#include <cstdint>
#include <string>

namespace life::native {
struct Text {
    const char* data;
    std::size_t size;
    Text(const std::string& value) : data(value.data()), size(value.size()) {}
};
enum class Outcome : std::uint32_t { Excluded, Young, Outside, Established };
struct Traits {
    std::uint64_t spatialKey;
    double temperatureK, moisture, lightHalfWm2, potentialHeightM, prevalence;
    std::uint32_t form;
    bool canopy;
};
struct Site {
    std::array<double,3> metres;
    double widthM, temperatureK, moisture, lightWm2, rooting;
};
struct Species {
    Text id;
    std::uint64_t spatialKey;
    double temperatureK, moisture, lightHalfWm2, prevalence;
    bool canopy;
};
enum class Reason : std::uint32_t { Present, Temperature, Moisture, Region, ZeroWeight, NoLight, NoWater, NoRoots };
struct Member { std::size_t index; double fraction; Reason reason; };
struct Cover { double ground, canopy; Reason limit; };
extern "C" {
double life_draw(Text key, Text world);
Outcome life_decide(bool eligible, double age, double minimum, double share, double draw);
std::uint64_t life_pool_key(std::uint64_t seed, Text world, Text revision);
std::size_t life_pool_size();
Traits life_lineage(std::uint64_t key, std::size_t index);
Cover botanist_cover(Site, const Species*, std::size_t, Member*);
}
}
