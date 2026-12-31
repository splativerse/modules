#pragma once
// Borrowed data only. See native/src/biosphere.rs. Never retain caller storage.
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
extern "C" {
double life_draw(Text key, Text world);
Outcome life_decide(bool eligible, double age, double minimum, double share, double draw);
}
}
