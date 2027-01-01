#pragma once
#include <algorithm>
#include <cmath>
#include <string>
#include <vector>
class QJsonArray;
class QJsonObject;

namespace looks {
// South to north including the poles, starting at longitude -180.
struct Preview {
    std::string terrain;
    int width = 0;
    double radiusM = 0;
    std::vector<float> heightM;

    explicit operator bool() const { return width > 0; }
    double metres(double lat, double lon) const {
        const double u = (lon / 360 + .5) * width;
        const double v = std::clamp((lat / 360 + .25) * width, 0., width * .5);
        const int x = (int(std::floor(u)) % width + width) % width;
        const int y = std::min(int(v), width / 2 - 1);
        const auto row = [&](int j) {
            const float* a = heightM.data() + j * width;
            return a[x] + (a[(x + 1) % width] - a[x]) * (u - std::floor(u));
        };
        const double south = row(y);
        return south + (row(y + 1) - south) * (v - y);
    }
};
Preview preview(const QJsonArray&, const QJsonObject& kept, const QJsonObject& body);
}
