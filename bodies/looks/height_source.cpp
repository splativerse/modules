#include "looks.h"
#include "ground.h"
#include "../sample/frames.h"
#include "../sample/patch.h"
#include <QJsonDocument>
#include <QCryptographicHash>
#include <stdexcept>

namespace looks {
// Bind the same provider the inspector uses. Only the immutable recipe and
// its identity cross into the scene, never an executable path or a camera.
Survey heightSource(const QJsonArray& bodies, const QJsonObject& kept, const QJsonObject& body, double seconds, const QJsonArray& anchor, bool targeted, bool preview) {
    auto module = frames::world();
    graph::Providers providers;
    patch::Selection selection;
    selection.names.emplace("planet");
    if (!qEnvironmentVariableIsEmpty("SPLATIVERSE_TERRAIN_SESSION") &&
        qEnvironmentVariableIsEmpty("SPLATIVERSE_PLANET_PROFILE"))
        selection.approach.insert("site",targeted ? QJsonValue(anchor) : QJsonValue(QJsonValue::Null));
    if (preview && !selection.approach.isEmpty()) selection.approach.insert("preview",true);
    QJsonObject shoreline;
    selection.install(module,providers,shoreline);
    // Preserve stated and kept inputs. Replay generated draws at the
    // inspector's full precision instead of freezing the printed values.
    std::string source;
    if (!kept.isEmpty()) source=QJsonDocument(kept).toJson(QJsonDocument::Compact).toStdString()+"\n";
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
    const auto raw = qgetenv("SPLATIVERSE_PLANET_PROFILE");
    const auto profile = QJsonDocument::fromJson(raw).object();
    const bool generated = raw.isEmpty() || profile["forcing"]=="body";
    const bool weather = !preview && (generated || profile.contains("forcing"));
    // Inspect conditions first so an unsupported atmosphere does not
    // require building all the height pages. This also caches the surface.
    QJsonObject details;
    if (weather) {
        const auto conditions = sample.inspect(id,"planet.conditions");
        if (!conditions.value.is() || !conditions.value.whole)
            return {{}, {}, "planet.conditions unavailable: " + QString::fromStdString(conditions.value.none)};
        patch::describe(details,"planet.conditions",conditions.value);
    }
    const auto hit = sample.inspect(id,"planet.surface");
    if (!hit.value.is() || !hit.value.whole)
        return {{}, {}, "planet.surface unavailable: " + QString::fromStdString(hit.value.none)};
    QJsonObject record;
    patch::describe(record,"planet.surface",hit.value);
    const auto offer = record["patch"].toObject();
    QJsonObject grid;
    const auto recipe=offer["recipe"].toObject();
    const double share=generated ? std::round(100*seaFraction(body).value_or(-1))/100. : seaFraction(body).value_or(-1);
    if (recipe["coverage"].toInt(-1)/100. != share)
        throw std::invalid_argument("planet.surface sea coverage differs from host");
    if (weather) {
        const auto field=details["patch"].toObject();
        grid=patch::invoke(offer["owner"].toString().toULongLong(),
                           {{"op","conditions"},{"forcing",field["forcing"]},{"recipe",offer["recipe"]},{"up",offer["up"]},
                            {"seconds",seconds},{"anchor",anchor}})["grid"].toObject();
        if (grid.contains("seaIce"))
            grid["iceReflectance"]=QJsonArray{iceReflectance[0],iceReflectance[1],iceReflectance[2]};
        if (field["terrain"]!=offer["terrain"] || grid.isEmpty() || field["revision"]!=grid["revision"])
            throw std::invalid_argument("planet.conditions and surface snapshot disagree");
    }
    // A requested bank study is a distinct signed ground resource.
    // Weather stays on the regional terrain, independent of this local cut.
    if (!preview && profile["bankSection"].toObject()["export"].toBool()) {
        if (!profile.contains("recipe") || !profile["bankSection"].toObject().contains("cell"))
            return {{}, {}, "Bank export requires an explicit terrain recipe and channel cell"};
        const auto event=sample.inspect(id,"planet.runoff");
        if (!event.value.is() || !event.value.whole)
            return {{}, {}, "planet.runoff unavailable: " + QString::fromStdString(event.value.none)};
        QJsonObject water;
        patch::describe(water,"planet.runoff",event.value);
        const auto runoff=water["patch"].toObject();
        const auto bank=runoff["bank"].toObject();
        const auto source=bank["heightSource"].toObject();
        if (source["banks"].toObject()["base"]!=offer["terrain"] ||
            source["recipe"]!=offer["recipe"] || source["owner"]!=offer["owner"])
            return {{}, {}, "Bank export and terrain survey disagree"};
        if (grid.isEmpty() || runoff["weather"]!=grid["revision"] || !bank["currents"].isArray())
            return {{}, {}, "Current and weather snapshots disagree"};
        if (!bank["currents"].toArray().isEmpty()) {
            const auto bytes=QJsonDocument(source).toJson(QJsonDocument::Compact);
            grid["currentHeight"]=QString::fromLatin1(QCryptographicHash::hash(bytes,QCryptographicHash::Sha256).toHex());
            grid["currents"]=bank["currents"];
        }
        return {source,grid,{}};
    }
    return {{{"owner",offer["owner"]},{"revision",offer["revision"]},
            {"terrain",offer["terrain"]},{"recipe",offer["recipe"]}},grid,{}};
}
}
