#include <botanist/lineage.h>
#include <set>
#include <stdexcept>

int main() {
    const auto a = botanist::Pool::generate("habitat","1",42);
    const auto b = botanist::Pool::generate("habitat","1",42);
    const auto c = botanist::Pool::generate("other","1",42);
    if (a.id != b.id || a.id == c.id || a.lineages.empty() || a.lineages.size()!=b.lineages.size()) return 1;
    std::set<std::string> seen;
    for (size_t i=0; i<a.lineages.size(); ++i) {
        const auto& l=a.lineages[i];
        if (!seen.insert(l.id).second || l.id!=b.lineages[i].id ||
            l.spatialKey!=b.lineages[i].spatialKey || l.potentialHeightM<=0) return 1;
    }
    try { botanist::Pool::generate("","1",42); }
    catch (const std::invalid_argument&) { return 0; }
    return 1;
}
