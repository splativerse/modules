#pragma once
#include <botanist/stages.h>
#include <cstddef>
#include <span>
#include <string_view>

namespace botanist {

struct Placement {
    std::string id; // stable across ordering, budgets and repeat visits
    std::size_t shape; // index into the supplied GrowthReport::shapes only
    double eastM, northM; // along the two local patch axes from cell centre, within [-width/2, width/2)
    double turnDeg; // local patch rotation in [0,360)
};

// One square in a fixed metric grid. Supply a stable world-scoped cell ID.
// An unavailable growth report is an error. A known zero yields no roots.
// Revision 3 sizes woody candidates by mean projected area. Revision 2
// used the mature crown. Both retain revision 1 keys.
inline constexpr int placementRevision = 3;
// Revision 4 reserves growing space in proportion to local canopy cover.
// These are placement assumptions, independent of the visual palette.
inline constexpr int habitatPlacementRevision = 4;
struct CanopyDemand {
    double cover = 0, expected = 0;
    int limit = 0, admitted = 0;
};
inline constexpr double stemGapM = .10;
std::vector<Placement> place(const GrowthReport& growth, const std::string& cellId,
                             double widthM, int canopyLimit, int groundLimit,
                             int revision = placementRevision, CanopyDemand* demand = nullptr);

// Ground disk reserved by an established plant against other occupants.
// Revision 1 uses the illustrative growth scenario. Independent of crown
// cover, establishment spacing, the visual palette and delivery limits.
inline constexpr int basalContactRevision = 1;
double basalRadiusM(Form form, double heightM);

// Optional screen for a primary tuft or shoot. Sample the local area
// fraction of penetrable fine soil at that candidate's own position.
inline constexpr int tuftEstablishmentRevision = 1;
struct TuftDecision {
    double probability, draw;
    bool passes() const { return draw < probability; }
};
TuftDecision tuftDecision(double fineFraction, const std::string& candidateId);
bool establishTuft(double fineFraction, const std::string& candidateId);

// Supply established primary roots in one metric frame, including neighbours
// within stemGapM. Each true flag excludes the corresponding input before
// spread. All original roots compete, even those excluded by another root.
inline constexpr int rootContactRevision = 1;
struct RootContact {
    std::string_view id;
    Stratum stratum;
    double eastM, northM;
};
std::vector<bool> excludedRoots(std::span<const RootContact> roots);

// Supply all primary stems in one local metric frame, including those
// of neighbouring cells. Only viable tufts with positive cover spread.
struct Stem {
    std::string id;
    double eastM, northM;
    double tuftHeightM, fraction; // zero for obstacles
    // Rotate the stem's original dispersal axes into this patch. One
    // quarter turn maps (x,y) to (-y,x). Poses already use patch axes.
    unsigned quarterTurns = 0;
};
struct Shoot {
    std::string id;
    std::size_t parent;
    double eastM, northM, heightM, turnDeg;
};
std::vector<Shoot> spread(const std::vector<Stem>& stems, double widthM, std::size_t limit);

// Stand revision 1. The local frame and pool key must stay fixed as
// the observer moves. The input height is the tallest supported stage.
struct Stand {
    double heightM;
    bool dense;
};
Stand stand(const Shoot& shoot, const std::string& patchId, double viableHeightM, double groundCover);

} // namespace botanist
