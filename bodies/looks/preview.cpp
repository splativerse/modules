#include "preview.h"
#include "looks.h"
#include "ground.h"
#include "../sample/patch.h"
#include <QDebug>

namespace looks {
Preview preview(const QJsonArray& bodies, const QJsonObject& kept, const QJsonObject& body) {
    const auto sea = seaFraction(body);
    if (qEnvironmentVariableIsEmpty("SPLATIVERSE_HEIGHT_PROVIDER") ||
        body["kind"] != "planet" || body["ground"].toObject()["value"] != "yes" ||
        !sea || !(*sea > 0 && *sea < 1)) return {};
    try {
        // Only called in the standalone portrait and map processes. A
        // transient reader can retry after eviction without pinning a save.
        qunsetenv("SPLATIVERSE_TERRAIN_LEASE");
        const auto source = heightSource(bodies, kept, body, 0, {}, false, true);
        if (!source.unavailable.isEmpty()) {
            qWarning().noquote() << source.unavailable;
            return {};
        }
        const auto recipe = source.height["recipe"].toObject();
        const auto grid = patch::invoke(source.height["owner"].toString().toULongLong(),
                                        {{"op","preview"},{"recipe",recipe}});
        const auto values = grid["heightM"].toArray();
        const int n = grid["width"].toInt();
        if (n < 4 || n > 512 || n % 2 || values.size() != n * (n/2+1) ||
            grid["terrain"] != source.height["terrain"])
            throw std::invalid_argument("Invalid Planet preview grid");
        Preview out{grid["terrain"].toString().toStdString(), n, recipe["radiusKm"].toDouble()*1000., {}};
        out.heightM.reserve(values.size());
        for (const auto value : values) out.heightM.push_back(float(value.toDouble()));
        return out;
    } catch (const std::exception& error) {
        qWarning() << "Planet preview unavailable:" << error.what();
        return {};
    }
}
}
