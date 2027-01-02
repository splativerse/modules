// looks as a program: reads bodies as `system` prints them, and says for each one
// that was asked about what Ray needs to show it. One JSON object on a line.
#include "looks.h"
#include "attachments.h"
#include "ground.h"
#include "../modules/surface/plates.h"
#include "sheet.h"
#include "debris.h"
#include "fragments.h"
#include "stream.h"
#ifdef BODIES_HAS_PLACEMENT
#include "patch.h"
#include <QFileInfo>
#endif
#include "../modules/debris/sample.h"
#include "crossing.h"
#include "../modules/surface/wind.h"
#include "sky.h"
#include "../system/stars.h"
#include "../modules/surface/surface.h"
#include "../modules/surface/thermal.h"
#include "../modules/surface/gas.h"
#include "../modules/surface/directional.h"
#include "scene/scene.h"
#include <algorithm>
#include <iostream>
#include <stdexcept>
#include <QCommandLineParser>
#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QLocale>
#include <QDateTime>
#ifdef QT_GUI_LIB
#include <QImage>
#endif
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QSaveFile>
#include <cmath>
#include <cstdio>

namespace {
QByteArray line(const QJsonObject& o) { return QJsonDocument(o).toJson(QJsonDocument::Compact) + "\n"; }
#ifdef QT_GUI_LIB
bool keep(const QString& path, const QByteArray& data) {
    QSaveFile to(path);
    return to.open(QIODevice::WriteOnly) && to.write(data) == data.size() && to.commit();
}

// The map of a body, or the strip of a ring, that `plate` draws. Its name comes from what is in
// it, so a scene is another one only if a map is. A second file has that name by what was asked,
// so the next run need not draw it again.
looks::Map mapOf(const QString& plate, const QDir& maps, const QJsonArray& bodies, const QString& of, int wide) {
    QByteArray data; // of the body, of what it circles, of its rings and of the star
    QString around;
    int high = wide / 2;
    for (const auto& b : bodies) {
        const auto body = b.toObject();
        if (body["id"] != of) continue;
        around = body["parent"].toString();
        if (body["kind"] == "ring") high = 4;
    }
    looks::Map map{{}};
    const auto valid = [&](const QByteArray& png) {
        const auto image = QImage::fromData(png, "PNG");
        if (image.size() != QSize(wide,high)) return false;
        bool ok = false;
        const auto frequency = image.text("bandFrequency").toDouble(&ok);
        if (ok && std::isfinite(frequency) && frequency >= 0) {
            map.metadata["bandFrequency"] = frequency;
            map.metadata["approximation"] = image.text("guessed").left(160);
        }
        return true;
    };
    for (const auto& v : bodies) {
        const auto b = v.toObject();
        if (b["id"] == of || b["kind"] == "star" || (b["kind"] == "ring" && (b["parent"] == of || b["parent"] == around)) || b["id"] == around) data += line(b);
    }
    const auto name = [](const QByteArray& of) { return QString::fromLatin1(QCryptographicHash::hash(of, QCryptographicHash::Sha1).toHex().left(12)); };
    // A rebuilt generator can change the map even with identical graph inputs.
    const auto revision = QByteArray::number(QFileInfo(plate).lastModified().toMSecsSinceEpoch());
    const auto asked = maps.absoluteFilePath("asked-" + name(plate.toUtf8() + revision + data + of.toUtf8() + QByteArray::number(wide)));

    if (QFile before(asked); before.open(QIODevice::ReadOnly)) {
        QFile cached(QString::fromUtf8(before.readAll()));
        if (cached.open(QIODevice::ReadOnly) && valid(cached.readAll())) {
            map.file = cached.fileName();
            return map;
        }
    }
    QProcess run;
    run.start(plate, {"--surface-map", of, QString::number(wide)});
    if (!run.waitForStarted(3000)) return {{}, "generator unavailable"};
    run.write(data), run.closeWriteChannel();
    if (!run.waitForFinished(10000)) {
        run.kill();
        run.waitForFinished();
        return {{}, "generator timed out"};
    }
    if (run.exitStatus() != QProcess::NormalExit || run.exitCode()) return {{}, "generator failed"};
    const auto png = run.readAllStandardOutput();
    if (!valid(png)) return {{}, "invalid PNG"};
    const auto file = maps.absoluteFilePath("map-" + name(png) + ".png");
    if (!keep(file, png)) return {{}, "map write failed"};
    keep(asked, file.toUtf8());
    map.file = file;
    return map;
}
#endif
} // namespace

// The producer owns the meaning of a form. Only this adapter needs to
// understand which combinations of fields the landscape template uses.
static void configure(graph::Module& graph, const QString& declarations, looks::Wish& wish) {
    auto forms = graph::readForms(declarations.toUtf8().constData());
    if (forms.empty()) {
        wish.adapters = {surface::omitGravity, surface::omitSeaWind};
        return;
    }
    graph.registerCapabilities("ray", std::move(forms));
    const auto has = [&](const char* form, const char* field) {
        return graph.supports("ray", form, {field});
    };
    wish.sky = has("distant", "light") && graph.supports("ray", "far-lights");
    wish.skyPreview = wish.sky && has("far-lights","epoch-axes");
    wish.motionPreview = wish.skyPreview && has("distant","epoch-spheres");
    wish.pictures = has("distant", "picture");
    wish.rings = has("distant", "rings");
    wish.space = wish.sky && has("planet", "ground");
    wish.guides = has("distant", "track") && has("distant", "focus");
    wish.air = has("planet", "air");
    wish.zeroCover = has("planet", "cover-zero");
    wish.fullSea = has("planet", "sea") && has("planet", "sea-full");
    wish.seaMaterial = surface::registerSeaMaterial(graph);
    wish.solidFacets = surface::registerSolidFacets(graph);
    if (wish.air) wish.airColumn = surface::registerAirColumn(graph);
    wish.heightMap = surface::registerHeightMap(graph);
    wish.bare = has("planet", "bare") && has("planet", "ice");
    wish.radius = surface::registerRadius(graph);
    wish.seaRadius = surface::registerSeaRadius(graph);
    wish.iceRadius = surface::registerIceRadius(graph);
    wish.localSolid = has("local-solid", "box");
    wish.thermal = surface::registerThermal(graph);
    wish.bareResource = has("include", "planet/bare.inc");
    wish.toward = has("sun", "toward");
    wish.epoch = graph.supports("ray", "epoch");
    wish.gas = surface::registerGas(graph);
    wish.directionalCheck = surface::registerDirectional(graph);
    wish.pairPreview = wish.directionalCheck && has("directional", "epoch-lights");
    if (wish.space && wish.guides && wish.epoch && has("distant","epoch-focus")) {
        using Need = graph::Requirement;
        std::vector<Need> needs{
            {Need::Capability,"ray","distant",{},{"light","focus","track","epoch-focus"}},
            {Need::Capability,"ray","planet",{},{"ground"}},
            {Need::Capability,"ray","far-lights"}, {Need::Capability,"ray","epoch"},
            {Need::Edge,"star","planet"}, {Need::Edge,"planet","moon"}
        };
        for (auto kind : {"planet","moon"}) {
            needs.push_back({Need::Property,kind,"radius","earth"});
            needs.push_back({Need::Property,kind,"day","hour"});
            needs.push_back({Need::Property,kind,"tilt","degree"});
        }
        graph.extend("bodies.ray.focus.preview",needs,[](auto&) {});
        wish.focusPreview = true;
    }
    wish.adapters.push_back(graph.supports("ray", "surface-gravity") ? surface::registerGravity(graph) : surface::omitGravity);
    wish.adapters.push_back(surface::registerSeaWind(graph));
}

int main(int argc, char** argv) {
    QCoreApplication app(argc, argv);
    if (argc == 3 && app.arguments().at(1) == "--surface-worker")
        return looks::surfaceWorker(app.arguments().at(2));
    QCommandLineParser options;
    options.setApplicationDescription("Reads the bodies of a system, one JSON object on a line, and prints for each body what Ray needs to show it.");
    options.addHelpOption();
    options.addPositionalArgument("body", "The bodies to look at, by their id. All of them if none is named.", "[body ...]");
    options.addOptions({{"crossing", "Build a neighborhood passage to the named star.", "seed"}, {"scenes", "The folder scenes of Ray.", "folder"}, {"quick", "Only whether one can go there, and where to. Without the scene."},
                        {"preview-only", "With --quick --epoch, prepare renderer bindings only for this body (- for none).", "id"},
                        {"preview-sheet", "With --preview-only ID, supply atmospheric layers for a mapped focus in this folder.", "folder"},
                        {"ray-forms", "Register the forms advertised by the selected Ray.", "forms"},
                        {"life-entity", "Inspect an established plant by ID in the surveyed patch.", "id"},
                        {"epoch", "Evaluate a paused physical snapshot in seconds from the generated epoch.", "seconds"},
                        {"schema", "Show the system schema and registered rendering adapters, then exit."},
                        {"can", "What this Ray can draw, as a list with commas: sky (other bodies and stars), bare (ground of one color, and a frozen sea), air (a planet without air), toward (a sun along the axes of the planet).", "words"},
                        {"place", "Where somebody wants to go. The hour can depend on it.", "name"},
                        {"at", "Or any place, in degrees north and east, on the ground or with ,orbit high above it.", "latitude,longitude[,orbit]"},
                        {"plate", "The program that draws maps of the bodies in the sky. Without it each has one color.", "file"},
                        {"maps", "The folder for these maps.", "folder"}});
    options.process(app);
    const auto fail = [](const QString& why) { return std::fprintf(stderr, "%s\n", qPrintable(why)), 1; };
    std::optional<double> epoch;
    if (options.isSet("epoch")) {
        bool ok = false;
        epoch = options.value("epoch").toDouble(&ok);
        if (!ok || !std::isfinite(*epoch) || std::abs(*epoch) > 1e12)
            return fail("Use --epoch with finite seconds between -1e12 and 1e12.");
    }
    const auto preview = options.value("preview-only");
    if (options.isSet("preview-only") && (!options.isSet("quick") || !epoch || preview.isEmpty()))
        return fail("Use --preview-only ID with --quick and --epoch.");
    const auto sheetMaps = options.value("preview-sheet");
    const auto place = options.value("place");
    if (options.isSet("preview-sheet") && (preview.isEmpty() || preview == "-" || sheetMaps.isEmpty() ||
        !QDir(sheetMaps).exists() || options.isSet("plate") || options.isSet("maps") ||
        options.isSet("crossing") || options.isSet("at") || (!place.isEmpty() && place != "orbit" && place != "globe")))
        return fail("Use --preview-sheet FOLDER with --preview-only ID for an already mapped focus.");
    bool beltView = false;
    looks::Layers layers;
    auto fragments = looks::Fragments::Unsupported;
    bool stream = false, signedHeights = false, fieldSky = false;
#ifdef BODIES_HAS_HEIGHT_SOURCE
    bool scaledHeights = false, weatherGrid = false, regionalIce = false, currents = false;
    bool surveyStream = false, clearHeights = false, groundFinish = false;
#ifdef BODIES_HAS_PLACEMENT
    bool surveyDetail = false;
#endif
#endif
    looks::StreamFeatures features;
#ifdef BODIES_HAS_PLACEMENT
    auto scatter = looks::Scatter::Unsupported;
    bool material = false;
#endif
    looks::Wish wish;
    if (options.isSet("ray-forms") && options.isSet("can")) return fail("Choose either --ray-forms or --can.");
    {
        auto module = stars::systems();
        try {
            configure(module, options.value("ray-forms"), wish);
            fieldSky = module.supports("ray","planet",{"cloud-field-v1","cover-zero"});
            layers = looks::registerLayers(module);
            beltView = looks::registerDebris(module);
            fragments = looks::registerFragments(module);
            stream = module.supports("ray","planet",{"scatter-v1","scatter-layered","scatter-prototypes","scatter-stream"})
                && !qEnvironmentVariableIsEmpty("SPLATIVERSE_REGION_WORKER");
#ifdef BODIES_HAS_HEIGHT_SOURCE
            weatherGrid = module.supports("ray","planet",{"weather-grid-v2"});
            currents = module.supports("ray","planet",{"weather-currents-v1"});
            regionalIce = module.supports("ray","planet",{"weather-sea-ice-v1"});
            scaledHeights = module.supports("ray","planet",{"height-source-radius-v1"});
            groundFinish = module.supports("ray","planet",{"height-source-finish-v1"});
            clearHeights = module.supports("ray","planet",{"height-source-clear-v1"});
            surveyStream = stream && module.supports("ray","planet",{"height-source-stream-v1"});
#ifdef BODIES_HAS_PLACEMENT
#ifdef BODIES_HAS_PATCH
            surveyDetail = module.supports("ray","planet",{"height-source-detail-v1"});
#endif
#endif
#endif
            signedHeights = module.supports("ray","planet",{"height-source-v1"});
            features.finish = stream && module.supports("ray","planet",{"ground-finish-v1"});
            features.solid = stream && module.supports("ray","planet",{"scatter-solid-stream"});
            features.detail = stream && module.supports("ray","planet",{"scatter-detail-v1"});
            features.spectrum = stream && module.supports("ray","planet",{"scatter-spectrum-v1"}) &&
                qEnvironmentVariable("RAY_SHAPE_DETAIL","1").toInt()==1;
            features.pieces = stream && module.supports("ray","planet",{"scatter-pieces-v1"});
            features.aggregate = features.pieces && module.supports("ray","planet",{"scatter-aggregate-v1"});
#ifdef BODIES_HAS_PLACEMENT
            material = module.supports("ray","planet",{"surface-mix"});
            if (module.supports("ray","planet",{"scatter-v1"}))
                scatter = module.supports("ray","planet",{"scatter-v1","scatter-sample"})
                    ? looks::Scatter::Sample : looks::Scatter::Strict;
            if (scatter == looks::Scatter::Sample && qEnvironmentVariable("SPLATIVERSE_UNDERGROWTH") != "0"
                && QFileInfo::exists(options.value("scenes") + "/planet/layered.inc")
                && module.supports("ray","planet",{"scatter-v1","scatter-layered"}))
                scatter = looks::Scatter::Layered;
            if (scatter == looks::Scatter::Layered && qEnvironmentVariable("SPLATIVERSE_UNDERGROWTH") != "open") {
                if (module.supports("ray","planet",{"scatter-v1","scatter-prototypes"}))
                    scatter = looks::Scatter::Provider;
                else if (QFileInfo::exists(options.value("scenes") + "/planet/meadow.inc")
                         && module.supports("ray","planet",{"scatter-v1","scatter-meadow"}))
                    scatter = looks::Scatter::Meadow;
            }
#endif
        } catch (const std::exception& error) {
            return fail(QString::fromUtf8(error.what()));
        }
        if (options.isSet("schema")) {
            std::cout << graph::schemaOf(module);
            return 0;
        }
    }
    const auto stamp = [&](QJsonObject& out) {
        if (!epoch) return;
        out["epochSeconds"] = *epoch;
        out["epochBound"] = wish.epoch;
        if (!out.contains("scene")) return;
        if (wish.epoch) out["scene"] = "(epoch " + QString::number(*epoch, 'f', QLocale::FloatingPointShortest) +
                                        ")\n" + out["scene"].toString();
        else {
            auto notes = out["said"].toArray();
            notes.append("Ray has no epoch form. Local simulation time remains independent.");
            out["said"] = notes;
        }
    };
    if (options.isSet("crossing")) {
        bool ok = false;
        const auto seed = options.value("crossing").toULongLong(&ok);
        const auto ids = options.positionalArguments();
        if (!ok || ids.size() != 1) return fail("Use --crossing SEED STAR.");
        auto view = looks::crossing(seed,ids.first());
        if (view.isEmpty()) return fail("Unknown destination star.");
        stamp(view);
        std::cout << line(view).constData();
        return 0;
    }
    if (!options.isSet("scenes")) return fail("looks needs --scenes, the folder scenes of Ray.");
    wish.names = options.isSet("quick"), wish.place = place;
    for (const auto& word : options.value("can").split(',', Qt::SkipEmptyParts)) {
        if (word == "sky") wish.sky = true;
        else if (word == "bare") wish.bare = true;
        else if (word == "air") wish.air = true;
        else if (word == "toward") wish.toward = true;
        else return fail("--can knows sky, bare, air and toward, and not " + word + ".");
    }
    if (options.isSet("at")) {
        const auto parts = options.value("at").split(',');
        bool north = false, east = false;
        looks::Wish::At at{parts.value(0).toDouble(&north), parts.value(1).toDouble(&east), parts.size() == 3};
        if (!north || !east || std::abs(at.latitude) > 90 || std::abs(at.longitude) > 180 || parts.size() > 3 || (at.orbit && parts[2] != "orbit")) return fail("--at takes latitude,longitude in degrees, or latitude,longitude,orbit.");
        wish.at = at;
    }
    if (options.isSet("plate") != options.isSet("maps")) return fail("--plate and --maps go together: the program, and the folder for its maps.");
    QFile input;
    if (!input.open(stdin, QIODevice::ReadOnly)) return fail(input.errorString());
    QJsonArray bodies, reservations;
    QJsonObject kept;
    QStringList all;
    int number = 0;
    for (const auto& text : input.readAll().split('\n')) {
        ++number;
        if (text.trimmed().isEmpty()) continue;
        QJsonParseError wrong;
        const auto one = QJsonDocument::fromJson(text, &wrong).object();
        if (wrong.error != QJsonParseError::NoError) return fail(QString("Line %1 is no JSON: %2.").arg(number).arg(wrong.errorString()));
        if (!one.contains("id")) {
            if (one.contains("kept")) kept = one;
            continue;
        }
        // A footprint belongs to its host's worker, never the sky catalogue.
        if (one["kind"] == "scene" && one.contains("ground-radius")) {
            reservations.append(one);
            continue;
        }
        bodies << one, all << one["id"].toString();
    }
    if (options.isSet("plate")) {
        wish.maps = options.value("maps");
#ifdef QT_GUI_LIB
        wish.map = [&](const QString& id, int wide) { return mapOf(options.value("plate"), QDir(options.value("maps")), bodies, id, wide); };
#else
        wish.map = [](const QString&, int) -> looks::Map { return {{}, "PNG decoder unavailable"}; };
#endif
    }
    std::optional<sky::Snapshot> snapshot;
    if (epoch) {
        try {
            wish.snapshot = &snapshot.emplace(bodies, *epoch);
        } catch (const std::exception& e) {
            return fail(QString::fromUtf8(e.what()));
        }
    }
    QHash<QString,QJsonObject> catalogue;
    for (const auto v : bodies) catalogue.insert(v.toObject()["id"].toString(),v.toObject());
    const auto profile = qgetenv("SPLATIVERSE_PLANET_PROFILE");
    const auto selection = QJsonDocument::fromJson(profile).object();
    const auto host = selection["body"].toString();
    if (!profile.isEmpty() && host.isEmpty()) return fail("Planet profile needs a body");
    const auto asked = options.positionalArguments();
    for (const auto& id : asked.isEmpty() ? all : asked) {
        wish.summary = !preview.isEmpty() && preview != id;
        QJsonObject out{{"id", id}};
        const auto body = catalogue.value(id);
        if (!wish.names) {
            wish.layers = [&,body](double radiusM, QJsonObject& record, QStringList& notices) {
                return looks::layers(bodies, kept, body, radiusM, epoch, layers, wish.maps, record, notices);
            };
        }
        wish.surveyRadiusM = wish.surveySeaPercent = 0;
        wish.surveyStream = false;
        // Field-aware renderers should never invent local clouds when a
        // partial installation or a terrain-only survey supplies no sky.
        wish.omitUnsupportedClouds = fieldSky;
        wish.heightRevision.clear();
        wish.weatherRevision.clear();
        QJsonObject files;
        const bool local = !wish.names && !wish.summary && wish.place != "globe" && wish.place != "moons";
        const bool selected = !host.isEmpty() && host == id;
        bool automatic = false;
#ifdef BODIES_HAS_HEIGHT_SOURCE
        // The live stream must use the same terrain as the renderer.
        // A surveyed river carries both its signed bed and the water mask to the worker.
        const bool bodyRelief = selected && selection["forcing"] == "body"
            && selection.contains("reliefModel") && !selection.contains("recipe");
        const bool banks = selected && selection["forcing"]=="body" && selection.contains("recipe")
            && selection["bankSection"].toObject()["export"].toBool()
            && !qEnvironmentVariableIsEmpty("SPLATIVERSE_SURFACE_PROFILE");
        automatic = local && (profile.isEmpty() || bodyRelief || banks) && !qEnvironmentVariableIsEmpty("SPLATIVERSE_HEIGHT_PROVIDER")
            && body["kind"] == "planet" && body["ground"].toObject()["value"] == "yes";
        // A named assembly is surveyed against a particular plate surface.
        // Changing that datum would drop the anchor advertised by --quick.
        if (automatic && profile.isEmpty() && !wish.at && !place.isEmpty()) {
            const auto seed = catalogue.value(body["parent"].toString())["seed"].toInteger(-1);
            const auto terrain = surface::plateSea(looks::seaFraction(body)).terrain();
            for (const auto& anchor : looks::attachments(seed, terrain, id)) {
                if (anchor.id == place) {
                    automatic = false;
                    break;
                }
            }
        }
#ifdef BODIES_HAS_PLACEMENT
        if (automatic && !surveyStream) {
            out["weatherFallback"] = "Placement requires a worker and height-source-stream-v1";
            automatic = false;
        }
        if (automatic && !qEnvironmentVariableIsEmpty("SPLATIVERSE_SURFACE_PROFILE")
            && !(surveyDetail && features.detail)) {
            out["weatherFallback"] = "The requested surface profile needs height-source-detail-v1 and scatter-detail-v1";
            automatic = false;
        }
#endif
        if (automatic && !(signedHeights && scaledHeights && weatherGrid && regionalIce && wish.bare)) {
            out["weatherFallback"] = "Renderer lacks layered body survey support";
            automatic = false;
        }
#endif
        if (local && (selected || automatic)) {
            if (!signedHeights) return fail("Planet profile requires Ray height-source-v1");
#ifdef BODIES_HAS_HEIGHT_SOURCE
            try {
                const auto anchor=QJsonArray{wish.at ? wish.at->latitude : 0.,wish.at ? wish.at->longitude : 0.};
                const bool allowClear = automatic && !selected && clearHeights && wish.zeroCover;
                const bool finish = automatic && !selected && groundFinish && surveyStream &&
                    body["biosphere"].toObject()["value"]!="established" && looks::groundOf(body)==looks::Ground::Sea &&
                    body["sea-of"].toObject()["value"]=="water" && qEnvironmentVariableIsEmpty("SPLATIVERSE_SURFACE_PROFILE");
                const bool course = finish && currents && wish.at;
                const auto survey = looks::heightSource(bodies,kept,body,epoch.value_or(0),anchor,bool(wish.at),false,allowClear,course);
                if (!survey.course.isEmpty()) out["course"]=survey.course;
                if (!survey.unavailable.isEmpty()) {
                    if (selected) return fail(survey.unavailable);
                    out["weatherFallback"] = survey.unavailable;
                    // A global climate fraction alone cannot supply a cloud
                    // field or identify its condensate on another world.
                    wish.omitUnsupportedClouds = wish.zeroCover;
                } else {
                    auto offer = survey.height;
                    if (finish && offer["recipe"].toObject()["reliefModel"]=="geologic-v1")
                        offer["finish"]="regolith-v1";
                    const auto& grid = survey.grid;
                    if (!survey.weatherFallback.isEmpty()) {
                        out["weatherFallback"] = survey.weatherFallback;
                        wish.omitUnsupportedClouds = true;
                    }
                    const auto recipe = offer["recipe"].toObject();
                    const double metres = recipe["radiusKm"].toDouble() * 1000.;
#ifdef BODIES_HAS_PLACEMENT
                    wish.surveyStream = automatic;
#else
                    // A mineral worker needs no population provider. Never
                    // enable stock plants for an established but unsupported host.
                    wish.surveyStream = automatic && surveyStream && features.solid &&
                        body["biosphere"].toObject()["value"] != "established";
#endif
                    wish.surveySeaPercent = recipe["coverage"].toInt();
                    if (metres != surface::terrainRadiusM) {
                        if (!scaledHeights || (grid.isEmpty() && !allowClear))
                            return fail("Scaled planet survey requires Ray height-source-radius-v1 and layered weather");
                        if (!(metres >= 100000 && metres <= 20000000 && std::abs(metres - std::round(metres)) <= 1e-6))
                            return fail("Planet survey needs a radius in whole metres between 100000 and 20000000");
                        wish.surveyRadiusM = int(std::round(metres));
                    }
                    if (!grid.isEmpty()) {
                        if (!weatherGrid) return fail("Planet weather requires Ray weather-grid-v2");
                        if (grid.contains("currents") && !currents)
                            return fail("Planet currents require Ray weather-currents-v1");
                        if (grid.contains("seaIce") && !regionalIce)
                            return fail("Planet reservoir requires Ray weather-sea-ice-v1");
                        const auto bytes=QJsonDocument(grid).toJson(QJsonDocument::Compact);
                        wish.weatherRevision=QString::fromLatin1(QCryptographicHash::hash(bytes,QCryptographicHash::Sha256).toHex());
                        files["planet.conditions"]=QString::fromUtf8(bytes);
                        out["weatherSource"]=grid["revision"];
                    }
                    const auto bytes = QJsonDocument(offer).toJson(QJsonDocument::Compact);
                    wish.heightRevision = QString::fromLatin1(QCryptographicHash::hash(bytes,QCryptographicHash::Sha256).toHex());
                    files["planet.height"] = QString::fromUtf8(bytes);
                    out["heightSource"] = offer;
                }
            } catch (const std::exception& error) {
                return fail(QString::fromUtf8(error.what()));
            }
#else
            return fail("Planet profile requires the Rust terrain provider");
#endif
        }
        auto made = [&] {
            if (body["kind"] != "belt") return looks::scene(bodies, id, options.value("scenes"), wish);
            const auto star = catalogue.value(body["parent"].toString());
            auto distribution = debris::sample(body,star,epoch.value_or(0));
            out["debris"] = distribution;
            return looks::debrisView(body,star,distribution,wish,beltView);
        }();
        if (!qgetenv("SPLATIVERSE_MINERAL_FINISH").isEmpty())
            out["groundFinish"] = QJsonObject{{"status","fallback"},{"reason",
                qgetenv("SPLATIVERSE_MINERAL_FINISH")=="off" ? "Offer disabled" :
                !stream ? "No surface stream" : !features.finish ? "No ground-finish-v1" : "No eligible mineral source"}};
        if (made.refused.isEmpty() && !wish.names && stream && (wish.heightRevision.isEmpty() || wish.surveyStream)) {
            const auto surveyFiles = files;
            try {
                // A kept catalogue's drawn values are authoritative. Leave
                // generated catalogues unmarked to replay full-precision draws.
                auto rows = bodies;
                if (made.populationSeaPercent && !kept.isEmpty()) rows.prepend(kept);
                for (const auto row : reservations)
                    if (row.toObject().value("parent") == id) rows.append(row);
                looks::attachStream(rows,body,epoch.value_or(0),features,made,files,out);
                if (made.populationSeaPercent && !out.contains("surfaceStream"))
                    throw std::runtime_error("No population provider in this build");
            } catch (const std::exception& error) {
                files = surveyFiles;
                const auto reason = QString::fromUtf8(error.what());
                out["surfaceStream"] = QJsonObject{{"status","unavailable"},{"reason",reason}};
                if (made.populationSeaPercent) {
                    auto fallback = wish;
                    fallback.suppressVegetation = true;
                    made = looks::scene(bodies,id,options.value("scenes"),fallback);
                }
                const auto notice = "Surface provider unavailable. " + reason;
                if (made.refused.isEmpty()) made.said << notice;
                else made.refused += " " + notice;
            }
        }
        if (out.contains("weatherFallback"))
            made.said << "Local weather fallback. " + out["weatherFallback"].toString();
        if (!made.refused.isEmpty()) out["refused"] = made.refused;
        else {
            auto places = looks::places(made.text);
            if (!made.home) places.removeAll("home");
            if (!made.terrain.isEmpty() && !wish.at) places.removeAll("there"); // internal approach view
            if (wish.names && wish.space) {
                if (!wish.summary && wish.focusPreview && wish.snapshot && wish.snapshot->axes.contains(id)) {
                    double radiusM = 0;
                    const auto frame = looks::previewFocus(bodies,id,wish,&radiusM);
                    if (!frame.isEmpty()) out["previewFocus"] = frame;
                    if (!frame.isEmpty() && !sheetMaps.isEmpty()) {
                        // The caller confirms the loaded focus has a base map.
                        // Only the layer images belong in the preview directory.
                        QJsonObject record{{"actual","map"}};
                        QStringList notices;
                        looks::layers(bodies,kept,body,radiusM,epoch,layers,sheetMaps,record,notices);
                        if (record.contains("sheet")) out["previewSheet"] = record["sheet"];
                        if (record.contains("veil")) out["previewVeil"] = record["veil"];
                    }
                }
                if (made.home && sky::canFrame(bodies, id, false, wish.snapshot)) places << "globe";
                if (wish.guides && !places.contains("moons") && sky::canFrame(bodies, id, true, wish.snapshot)) places << "moons";
            }
            out["ground"] = made.ground, out["places"] = QJsonArray::fromStringList(places);
            if (made.home) {
                QJsonObject notes;
                const auto note = made.ground == "continuous sea" ? "complete sea on Earth-size sphere" :
                    made.terrain.value("continuousSea").toBool() ? "complete sea at the body's radius" :
                    made.terrain.value("radiusExplicit").toBool() ? "generated relief at the body's radius" :
                    !made.terrain.isEmpty() ? "generated relief on Earth-size sphere" :
                    wish.names && wish.heightMap && made.ground == "mountains" ? "terrain resolved on visit" : "substitute terrain";
                for (const auto& place : places)
                    if (place != "globe" && place != "moons") notes[place] = note;
                out["placeNotes"] = notes;
            }
            out["illumination"] = made.illumination;
            if (!made.previewLights.isEmpty()) out["previewLights"] = made.previewLights;
            if (!wish.names) {
                if (!made.terrain.isEmpty()) out["terrain"] = made.terrain;
                if (!made.directionalLights.isEmpty()) out["directionalLights"] = made.directionalLights;
                if (!made.render.isEmpty()) out["render"] = made.render;
                if (!stream && wish.heightRevision.isEmpty()) {
                    looks::attachFragments(bodies,body,epoch.value_or(0),fragments,made,files,out);
#ifdef BODIES_HAS_PLACEMENT
                    looks::attachPatch(bodies,body,epoch.value_or(0),scatter,material,made,files,out,options.value("life-entity"));
#endif
                }
                if (made.populationSeaPercent && !out.contains("scatter") && !out.contains("surfaceStream"))
                    made.said << "Life is established. Vegetation uses Ray's legacy preview until local placement is available.";
                out["scene"] = made.text, out["said"] = QJsonArray::fromStringList(made.said);
                if (!made.snow.isEmpty()) files[looks::snowFile] = made.snow;
                if (!made.lights.isEmpty()) files[looks::lightsFile] = made.lights;
                out["files"] = files;
                if (const auto& s = made.stand) {
                    QJsonObject stand{{"planet", s->planet}, {"latitude", s->latitude}, {"longitude", s->longitude}, {"heading", s->heading}, {"pitch", s->pitch}};
                    if (s->height) stand["height"] = *s->height;
                    out["stand"] = stand;
                }
            }
        }
        if (snapshot) {
            const auto position = snapshot->place(id);
            if (!position.isEmpty()) out["place"] = position;
            stamp(out);
        }
        std::printf("%s", line(out).constData());
    }
    return 0;
}
