#pragma once
#include <plantae/morphology.h>
#include <string_view>

namespace plantae::surface {

// A surface can add representations of the same lineage without adding
// species or changing the local population. Empty detail is the base mesh.
inline constexpr int morphologyRevision = 3;
inline constexpr int habitatMorphologyRevision = 4;
enum class Pieces { Omit, Include };
// Conditional morphology draw for eligible established roots, never a season forecast.
struct FloweringDecision {
    unsigned draw, threshold;
    static constexpr unsigned bins = 64;
    bool passes() const { return draw < threshold; }
};
std::optional<FloweringDecision> floweringDecision(const Entity&, int revision = morphologyRevision);

struct Shape : Prototype {
    std::string_view detail;
    std::string modelKey() const {
        return detail.empty() ? lineageId : lineageId + "/" + std::string(detail);
    }
};
std::vector<Shape> palette(const Lineage&, int revision = morphologyRevision, Pieces = Pieces::Omit);
std::optional<Shape> select(const Entity&, int revision = morphologyRevision, Pieces = Pieces::Omit);

} // namespace plantae::surface
