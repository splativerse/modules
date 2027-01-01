#include "ground.h"
#include "../sample/frames.h"
#include "../sample/patch.h"
#include <QJsonDocument>
#include <stdexcept>

namespace looks {
// Bind the same provider the inspector uses. Only the immutable recipe and
// its identity cross into the scene, never an executable path or a camera.
QJsonObject heightSource(const QJsonArray& bodies, const QJsonObject& body, double seconds) {
    auto module = frames::world();
    graph::Providers providers;
    patch::Selection selection;
    selection.names.emplace("planet");
    QJsonObject shoreline;
    selection.install(module,providers,shoreline);
    auto source = graph::keeping(module,"height snapshot");
    for (auto value : bodies) {
        auto row = value.toObject();
        row.remove("neighborhood");
        source += QJsonDocument(row).toJson(QJsonDocument::Compact).toStdString()+"\n";
    }
    auto data = graph::fromLines(module,source);
    graph::Graph world(module,data.seed,std::move(data.statements),data.kept);
    world.parts.insert("climate");
    const auto id = body["id"].toString().toStdString();
    graph::Sample sample(world,providers,graph::Point{id,{0,0,1},seconds,0});
    const auto hit = sample.inspect(id,"planet.surface");
    if (!hit.value.is() || !hit.value.whole)
        throw std::invalid_argument("planet.surface unavailable: "+hit.value.none);
    QJsonObject record;
    patch::describe(record,"planet.surface",hit.value);
    const auto offer = record["patch"].toObject();
    if (offer["recipe"].toObject()["coverage"].toInt(-1)/100. != seaFraction(body).value_or(-1))
        throw std::invalid_argument("planet.surface sea coverage differs from host");
    return {{"owner",offer["owner"]},{"revision",offer["revision"]},
            {"terrain",offer["terrain"]},{"recipe",offer["recipe"]}};
}
}
