#pragma once
#include <plantae/plantae_growth.h>

namespace plantae::detail {

// Internal geometry inputs only. This transient skeleton carries no
// physiological observations and must not escape as a growth result.
Snapshot herbSkeleton(const std::string& lineageId);

} // namespace plantae::detail
