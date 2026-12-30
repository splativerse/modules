#pragma once
#include <life/plantae_growth.h>

namespace life::plantae::detail {

// Internal geometry inputs only. This transient skeleton carries no
// physiological observations and must not escape as a growth result.
Snapshot herbSkeleton(const std::string& lineageId);

} // namespace life::plantae::detail
