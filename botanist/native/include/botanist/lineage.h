#pragma once
#include <sample.h>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace botanist {

enum class Occupancy { Unknown, Sterile, Established };
enum class Stratum { Ground, Canopy };
enum class Form { Tuft, Pole, Compact, Branching };
const char* nameOf(Form);
const char* nameOf(Stratum);

struct Lineage {
    std::string id;
    Stratum stratum;
    Form form;
    double temperatureK, moisture, lightHalfWm2, potentialHeightM, prevalence;
    std::uint64_t spatialKey;
};

struct Pool {
    std::string id;
    std::vector<Lineage> lineages;

    // The caller supplies a canonical world key. Never pass a camera or tile identity.
    static Pool generate(const std::string& worldId, const std::string& revision, std::uint64_t seed);
};

} // namespace botanist
