// Shared bridge for graph queries and regional terrain measurements.
#include "patch.h"
#include "frames.h"
#include "../system/physics.h"
#include <QJsonArray>
#include <QJsonDocument>
#include <cmath>
#include <memory>
#include <numbers>

extern "C" char* patch_evaluate(std::uint64_t seed, const char* request);
extern "C" void patch_release(char*);

namespace patch {
namespace {
using namespace graph;
constexpr auto stones = "lithos.fragments", growth = "plantae.flower-height",
               roots = "botanist.established", finish = "materia.ground-roughness";
constexpr auto moisture = "bodies.soil-moisture", cover = "life.cover",
               mineral = "bodies.shore-fragment-area", wet = "ray.terrain.wet-share";

QJsonObject detail(const Value& v) {
    return *std::static_pointer_cast<const QJsonObject>(v.whole);
}

// The graph caches every input for this request. Missing evidence propagates
// with its status. It never becomes a dry site or a measured zero.
Observation evaluate(Sample& s, Entry& host, const std::string& op, bool useStones, bool community,
                     bool geology) {
    if (s.point.radius != 0.5)
        return Observation::absent(Status::Unsupported,"One metre patch requires a 0.5 m survey radius");
    const auto site = frames::radialSite(s,host);
    if (!site.value.is()) return site;
    const auto& ll = site.value.list;
    // Equivalent meridians must share seeds, including both poles.
    const auto lat = std::llround(ll.at(0)*1e8), lon = std::llround(ll.at(1)*1e8);
    const auto key = std::to_string(lat) + "/" + std::to_string(
        std::abs(lat)==9000000000LL ? 0LL : lon==18000000000LL ? -lon : lon);
    const auto seed = keyed(keyed(host.seed,key),op);
    QJsonObject request{{"op",QString::fromStdString(op)}};
    QJsonArray reads;
    double resolution = 1;
    auto read = [&](const char* name) -> const Value& {
        const auto& input = s.inspect(host.id,name);
        if (!input.value.is()) throw frames::Unavailable(input.status,name + std::string(": ") + input.value.none);
        reads.append(name);
        if (input.resolutionM) resolution = std::max(resolution,*input.resolutionM);
        return input.value;
    };
    if (op == "lithos") {
        const auto& area = read(mineral).list;
        request["mineral"] = std::clamp((area.at(0)+area.at(1)+area.at(2))/(0.25*std::numbers::pi),0.,1.);
        // The dry shore model rejects wet neighbours. Surface wetness is
        // independent of soil and is available even in a build without Life.
        request["moisture"] = read(wet).number;
        if (geology) {
            const auto& surface = read("planet.surface");
            request["materials"] = dryMaterials(surface);
            request["bank"] = siteRelief(surface).value("bank");
        }
    } else if (op=="community") {
        const auto& state=s.graph.get(host,"biosphere");
        if (!state.is() || (state.text!="established" && state.text!="sterile"))
            return Observation::absent(Status::Unknown,"Unknown biosphere");
        const double liquid=read("bodies.land-liquid").number;
        const bool active=liquid>0 && state.text=="established";
        request["established"]=state.text=="established";
        request["liquid"]=liquid;
        if (active) request["temperature_k"]=read("bodies.land-temperature").number;
        request["rooting"]=read("bodies.soil-rooting").number;
        request["light"]=active ? read("bodies.land-light").number : 0.;
        request["moisture"]=active ? read(moisture).number : 0.;
    } else if (community && (op=="plantae" || op=="tallgrass")) {
        const auto& stand=read("botanist.community");
        if (stand.number<=0) return Observation::absent(Status::Inapplicable,"No viable ground cover");
        request["moisture"]=detail(stand)["cover"].toObject()["vigour"];
    } else {
        request["moisture"] = read(moisture).number;
        if (op == "sward") {
            const auto& population = read(cover).list;
            request["ground"] = population.at(0);
            request["canopy"] = population.at(1);
        } else if (op == "plantae") {
            if (read(cover).list.at(0) <= 0 || read("life.growth").number <= 0)
                return Observation::absent(Status::Inapplicable,"No viable ground cover");
        } else if (op == "botanist") {
            const auto envelope = detail(read(growth))["growth"].toObject();
            request["tuft"] = envelope["tuft_radius_m"];
            request["flower"] = envelope["flower_radius_m"];
            request["density"] = read(cover).list.at(0);
            QJsonArray obstacles;
            if (useStones) {
                const auto rows = detail(read(stones))["decisions"].toArray();
                for (const auto& row : rows) {
                    const auto d = row.toObject();
                    if (d["admitted"].toBool()) obstacles.append(QJsonArray{d["x"],d["y"],d["radius_m"]});
                }
            }
            request["obstacles"] = obstacles;
        }
    }
    auto result = invoke(seed,request);
    const auto scalar = result.take("value");
    result["seed"] = QString::number(seed);
    result["reads"] = reads;
    result["inputs"] = request;
    result["latitudeDeg"] = ll[0];
    result["longitudeDeg"] = ll[1];
    Observation answer(scalar.toDouble());
    answer.value.whole = std::make_shared<const QJsonObject>(result);
    answer.resolutionM = resolution;
    answer.validity = "Pilot 1 m square, x east and y north from southwest corner. Centre survey disk, regional inputs retain their coarser filter.";
    return answer;
}
} // namespace

QJsonObject siteRelief(const graph::Value& surface) {
    return detail(surface)["siteRelief"].toObject();
}

QJsonArray dryMaterials(const graph::Value& surface) {
    const auto weights=detail(surface)["dryMaterials"].toArray();
    if (weights.size()!=4) throw frames::Unavailable(Status::Missing,"Missing Planet substrate weights");
    return weights;
}

QJsonObject invoke(std::uint64_t seed, const QJsonObject& request) {
    const auto payload = QJsonDocument(request).toJson(QJsonDocument::Compact);
    std::unique_ptr<char,decltype(&patch_release)> response(patch_evaluate(seed,payload.constData()),patch_release);
    if (!response) throw std::runtime_error("Invalid Rust patch request for " + request["op"].toString().toStdString());
    auto result = QJsonDocument::fromJson(response.get()).object();
    if (result.value("error").isString()) throw std::invalid_argument(result["error"].toString().toStdString());
    if (!result["value"].isDouble()) throw std::runtime_error("Invalid Rust patch response");
    return result;
}

QJsonObject finishProfile() {
    const auto text=qgetenv("SPLATIVERSE_MINERAL_FINISH");
    if (text.isEmpty()) return {};
    auto doc=QJsonDocument::fromJson(text);
    if (!doc.isObject()) throw std::invalid_argument("Expected a mineral finish JSON object");
    return doc.object();
}

void registerFinish(graph::Module& module, graph::Providers& providers, QJsonObject profile) {
    using R = graph::Requirement;
    module.extend("mineral-finish.patch",{{R::Property,"planet","ground-color",""}},[](auto& graph) {
        graph.registerCapabilities("lithos.granite",{{"pbr-tile",{"1","metres","unorm8"}}});
    });
    providers.add({"lithos.granite","1",stars::Planet,[profile](Sample& sample, Entry& host) {
        const auto& color = sample.graph.get(host,"ground-color");
        if (!color.is() || color.list.size()!=3)
            return Observation::absent(Status::Inapplicable,"No mineral ground colour");
        QJsonArray rgb;
        for (double c:color.list) rgb.append(c);
        const QJsonObject inputs{{"op","mineralfinish"},{"reflectance",rgb},{"profile",profile}};
        auto result=invoke(host.seed,inputs);
        Observation answer(result.take("value").toDouble());
        result["seed"]=QString::number(host.seed);
        result["inputs"]=inputs;
        result["reads"]=QJsonArray{"ground-color"};
        answer.value.whole=std::make_shared<const QJsonObject>(result);
        answer.validity="Body-wide exposed granite reference. Profile moisture and exposure are stated inputs.";
        return answer;
    },true,true,"1","Dry Lithos source with optional Materia wetting before map detail"});
}

bool Selection::accept(std::string_view arg) {
    if (!arg.starts_with("--with=")) return false;
    const auto op = arg.substr(7);
#ifdef BODIES_HAS_SHADERS
    if (op=="shaders" || op.starts_with("shader-")) return names.emplace(op).second;
#endif
    if (op!="planet" && op!="mineral-finish" && op!="community" && op!="tallgrass" && op!="lithos" && op!="plantae" && op!="botanist" && op!="materia" && op!="sward" && op!="ground-window" && op!="ground-layers" && op!="ground-founders") return false;
    return names.emplace(op).second;
}

void Selection::install(graph::Module& module, graph::Providers& providers, QJsonObject& shoreline,
                        const WindowGrid* grid) const {
    using R = graph::Requirement;
#ifdef BODIES_HAS_SHADERS
    // Register compute capabilities even on a headless graph. A stage can
    // be present without a local placement provider or a compatible GPU.
    std::set<std::string> requested;
    for (const auto& name : names)
        if (name.starts_with("shader-")) requested.emplace(name.substr(7));
    const bool all = names.contains("shaders");
    if (all || !requested.empty()) {
        if (all && !requested.empty()) throw std::invalid_argument("Select shaders or individual shader providers");
        const auto catalogue = invoke(0,{{"op","shaders"}})["catalogue"].toObject();
        const auto entries = catalogue["providers"].toArray();
        if (entries.isEmpty()) throw std::invalid_argument("No compiled shader providers");
        for (const auto& item : entries) {
            const auto entry = item.toObject();
            const auto owner = entry["owner"].toString().toStdString();
            if (!all && !requested.erase(owner)) continue;
            const auto id = owner+".compute";
            graph::Module::Forms forms;
            forms["compute"] = {catalogue["format"].toString().toStdString(),
                                entry["kernel"].toString().toStdString(),entry["output"].toString().toStdString()};
            for (const auto& stage : entry["stages"].toArray()) {
                const auto s = stage.toObject();
                forms["spirv."+s["name"].toString().toStdString()] = {
                    s["target"].toString().toStdString(),s["sha256"].toString().toStdString()};
            }
            module.extend(id,{},[&](auto& graph){ graph.registerCapabilities(id,std::move(forms)); });
        }
        if (!requested.empty()) throw std::invalid_argument("Unknown shader provider "+*requested.begin());
    }
#endif
    if (names.contains("planet")) {
        // A named profile restricts the graph to one body. Without one,
        // resolve the inputs of each requested host independently.
        // A worker must replay the signed recipe even if its environment changes.
        const auto pinned = grid ? grid->terrain : QJsonObject{};
        const auto raw = pinned.isEmpty() ? qgetenv("SPLATIVERSE_PLANET_PROFILE") : QByteArray{};
        const auto profile = !pinned.isEmpty() ? pinned : raw.isEmpty() ? QJsonObject{{"forcing","body"}}
                                           : QJsonDocument::fromJson(raw).object();
        const auto body = profile["body"].toString().toStdString();
        const auto recipe = profile["recipe"].toObject();
        const bool fromBody = profile["forcing"] == "body";
        const bool survey = fromBody && !profile.contains("recipe");
        const auto relief = profile.value("reliefModel");
        if (!relief.isUndefined() && (!survey || relief.isNull()))
            throw std::invalid_argument("reliefModel requires a body survey");
        if ((!raw.isEmpty() && body.empty()) || (!survey && recipe.isEmpty()))
            throw std::invalid_argument("SPLATIVERSE_PLANET_PROFILE needs a body and recipe or body forcing");
        std::vector<R> terrainNeeds{{R::Property,"planet","radius","earth"}};
        if (survey) {
            terrainNeeds.push_back({R::Property,"planet","ground"});
            terrainNeeds.push_back({R::Property,"planet","sea"});
        }
        module.extend("planet.terrain",terrainNeeds,[](auto& graph){
            graph.registerCapabilities("planet.surface",{{"cube-heights",{"1","metres","65x65"}},
                {"dry-materials",{"1","volcanic","basement","sediment","ice","unorm8"}}});
        });
        providers.add({"planet.surface","m",stars::Planet,[body,recipe,survey,pinned,relief,approach=this->approach](Sample& sample,Entry& host) {
            if (!body.empty() && body!=host.id) return Observation::absent(Status::Inapplicable,"Outside selected terrain body");
            const auto& radius=sample.graph.get(host,"radius");
            if (!radius.is()) return Observation::absent(Status::Unknown,radius.none);
            const double metres=radius.number*stars::physics::earthRadius;
            auto request=recipe;
            QJsonArray reads{"radius"};
            if (survey) {
                const auto& ground=sample.graph.get(host,"ground");
                if (!ground.is()) return Observation::absent(Status::Unknown,ground.none);
                if (ground.text!="yes") return Observation::absent(Status::Inapplicable,"No solid surface");
                const auto& sea=sample.graph.get(host,"sea");
                if (!sea.is()) return Observation::absent(Status::Unknown,sea.none);
                if (!(sea.number>0 && sea.number<1))
                    return Observation::absent(Status::Unsupported,"Plate survey requires a partial sea");
                request={{"radius_km",metres/1000.},{"sea",sea.number}};
                if (!relief.isUndefined()) request.insert("relief_model",relief);
                if (!approach.isEmpty()) request.insert("approach",approach);
                reads.append("ground");
                reads.append("sea");
            } else {
                // Replaying a prepared recipe in the inspector must use the
                // same whole-metre datum as Planet::from_body and the worker.
                const auto model=recipe["reliefModel"].toObject();
                const bool prepared=model.contains("prepared-v1") || model.contains("joined-v1") || model.contains("mosaic-v1");
                const double datum=prepared || !pinned.isEmpty() ? std::round(metres) : metres;
                if (std::abs(datum-recipe["radiusKm"].toDouble()*1000.)>0.01)
                    return Observation::absent(Status::Unsupported,"Planet radius differs from the selected recipe");
            }
            const auto site = frames::radialSite(sample,host);
            if (!site.value.is()) return site;
            const auto& ll = site.value.list;
            const double rad=std::numbers::pi/180, lat=ll[0]*rad, lon=ll[1]*rad;
            const double r=std::abs(ll[0])==90 ? 0 : std::cos(lat);
            const QJsonArray up{r*std::sin(lon),std::sin(lat),r*std::cos(lon)};
            QJsonObject result;
            try {
                result=invoke(host.seed,{{"op","planet"},{"recipe",request},{"up",up},
                                         {"footprint_m",2*sample.point.radius},{"contact",pinned.value("contact")}});
            } catch (const std::invalid_argument& e) {
                if (!survey) throw;
                return Observation::absent(Status::Unsupported,e.what());
            }
            if (!pinned.isEmpty() && (pinned["terrain"]!=result["terrain"] ||
                pinned["owner"]!=result["owner"] || pinned["revision"]!=result["revision"]))
                return Observation::absent(Status::Unsupported,"Planet substrate differs from terrain snapshot");
            Observation answer(result.take("value").toDouble());
            result["body"]=QString::fromStdString(host.id);
            result["reads"]=reads;
            answer.value.whole=std::make_shared<const QJsonObject>(result);
            answer.validity="Body-fixed plate elevation relative to liquid datum. Footprint diameter filters fine relief.";
            return answer;
        },true,true,"1","Planet Lab plate terrain on the selected body"});
        // Drainage is queried explicitly. Region workers and Navigator
        // portraits never need a flood to resolve ordinary point heights.
        const auto requested=profile.value("course");
        if (!requested.isUndefined() && !requested.isBool())
            throw std::invalid_argument("Expected a generated course switch");
        const bool course=regionalCourse || requested.toBool();
        const auto drainage=course && !profile.contains("watershed") ? QJsonValue(true) : profile.value("watershed");
        if (course && (!drainage.toBool() || !profile.contains("forcing")))
            throw std::invalid_argument("A generated course requires weather and regional drainage");
        if (!drainage.isUndefined() && !drainage.isBool() && !drainage.isArray())
            throw std::invalid_argument("Expected watershed switch or survey cells");
        const bool watershed=drainage.isArray() || drainage.toBool();
        const auto channel=profile.value("channel");
        if (!channel.isUndefined() && (!channel.isBool() || (channel.toBool() && !watershed)))
            throw std::invalid_argument("Channel sampling requires a watershed and a boolean switch");
        if (watershed) {
            module.extend("planet.drainage",{{R::Capability,"planet.surface","cube-heights",{},{"1","metres","65x65"}}},[](auto& graph){
                graph.registerCapabilities("planet.watershed",{{"potential-overflow",{"1","body","D8"}}});
            });
            providers.add({"planet.watershed","m2",stars::Planet,[drainage,channel](Sample& sample,Entry& host) {
                const auto& surface=sample.inspect(host.id,"planet.surface");
                if (!surface.value.is()) return surface;
                const auto survey=detail(surface.value);
                QJsonObject result;
                try {
                    result=invoke(host.seed,{{"op","planet"},{"recipe",survey["recipe"]},
                        {"up",survey["up"]},{"footprint_m",survey["footprintM"]},{"watershed",drainage},{"channel",channel.toBool()}});
                } catch (const std::invalid_argument& e) {
                    return Observation::absent(Status::Unsupported,e.what());
                }
                if (result["terrain"]!=survey["terrain"] || result["owner"]!=survey["owner"] ||
                    result["revision"]!=survey["revision"] || !result["watershed"].isObject())
                    return Observation::absent(Status::Unsupported,"Watershed and surface revisions differ");
                auto record=result["watershed"].toObject();
                if (channel.toBool()) record["channel"]=result["channel"];
                record["terrain"]=survey["terrain"];
                record["revision"]=result["drainageRevision"];
                record["owner"]=survey["owner"];
                record["body"]=QString::fromStdString(host.id);
                record["reads"]=QJsonArray{"planet.surface"};
                Observation answer(record["areaM2"].toDouble());
                answer.value.whole=std::make_shared<const QJsonObject>(record);
                answer.validity="Contributing land area at the body mesh cell under potential overflow.";
                return answer;
            },true,true,"1","Potential surface drainage on the selected body"});
        }
        if (profile.contains("forcing")) {
            const auto forcing=profile["forcing"].toObject();
            if (!fromBody && forcing.isEmpty())
                throw std::invalid_argument("Expected planet forcing parameters or body");
            std::vector<R> needs{{R::Capability,"planet.surface","cube-heights",{},{"1","metres","65x65"}}};
            if (fromBody) {
                for (auto key : {"ground","air","sea","sea-of","sea-phase","settled","cloud"})
                    needs.push_back({R::Property,"planet",key});
                needs.insert(needs.end(), {{R::Property,"planet","gravity","m/s2"},
                    {R::Property,"planet","climate-pressure","bar"},{R::Property,"planet","warmth","K"},
                    {R::Property,"planet","day","hour"},{R::Property,"planet","tilt","degree"}});
            }
            module.extend("planet.weather",needs,[](auto& graph){
                graph.registerCapabilities("planet.conditions",{{"weather-grid",{"2","body","128x65"}}});
            });
            providers.add({"planet.conditions","1",stars::Planet,[body,fromBody,forcing,recipe](Sample& sample,Entry& host) {
                if (!body.empty() && body!=host.id) return Observation::absent(Status::Inapplicable,"Outside selected weather body");
                auto source=forcing;
                QJsonArray reads{"planet.surface"};
                if (fromBody) {
                    const auto read=[&](const char* key) -> const Value& {
                        reads.append(key);
                        return sample.graph.get(host,key);
                    };
                    const auto& ground=read("ground");
                    if (!ground.is()) return Observation::absent(Status::Unknown,ground.none);
                    if (ground.text!="yes") return Observation::absent(Status::Inapplicable,"Envelope has no solid surface");
                    const auto& air=read("air");
                    if (!air.is()) return Observation::absent(Status::Unknown,air.none);
                    if (air.text=="lost" || air.text=="frozen")
                        return Observation::absent(Status::Inapplicable,"No active atmosphere");
                    if (air.text!="can stay") return Observation::absent(Status::Unsupported,"Unrecognized atmosphere");
                    const auto& sea=read("sea");
                    if (sea.is() && sea.number==0) return Observation::absent(Status::Unsupported,"Dry surface has no liquid supply");
                    const auto& medium=read("sea-of");
                    if (!medium.is()) return Observation::absent(Status::Unknown,medium.none);
                    if (medium.text!="water") return Observation::absent(Status::Unsupported,"Unsupported condensate: "+medium.text);
                    if (!sea.is()) return Observation::absent(Status::Unknown,sea.none);
                    if (!recipe.isEmpty() && std::round(100*sea.number)!=recipe["coverage"].toInt(-1))
                        return Observation::absent(Status::Unsupported,"Sea coverage differs from the selected recipe");
                    const auto& phase=read("sea-phase");
                    if (!phase.is()) return Observation::absent(Status::Unknown,phase.none);
                    if (phase.text!="liquid") return Observation::absent(Status::Unsupported,"Sea is not liquid: "+phase.text);
                    const auto& settled=read("settled");
                    if (!settled.is()) return Observation::absent(Status::Unknown,settled.none);
                    if (settled.text!="yes") return Observation::absent(Status::Unknown,"Unsettled climate");
                    QJsonObject inputs;
                    for (const auto& [key,field] : {std::pair{"gravity","gravity"},{"climate-pressure","pressureBar"},
                             {"warmth","warmthK"},{"day","dayHours"},{"tilt","tiltDeg"}}) {
                        const auto& v=read(key);
                        if (!v.is()) return Observation::absent(Status::Unknown,v.none);
                        inputs[field]=v.number;
                    }
                    source={{"body",inputs}};
                    // Zero is an optical constraint. Keep the survey, wind and
                    // reservoir independent of whether condensate can form.
                    const auto& cloud=read("cloud");
                    if (cloud.is() && cloud.number==0) source["clear"]=true;
                }
                const auto& surface=sample.inspect(host.id,"planet.surface");
                if (!surface.value.is()) return surface;
                const auto survey=detail(surface.value);
                QJsonObject result;
                try {
                    result=invoke(host.seed,{{"op","conditions"},{"forcing",source},{"recipe",survey["recipe"]},
                                             {"up",survey["up"]},{"seconds",sample.point.seconds}});
                } catch (const std::invalid_argument& e) {
                    if (!fromBody) throw;
                    return Observation::absent(Status::Unsupported,e.what());
                }
                Observation answer(result.take("value").toDouble());
                result["body"]=QString::fromStdString(host.id);
                result["reads"]=reads;
                answer.value.whole=std::make_shared<const QJsonObject>(result);
                answer.validity="Parcel optical depth, point sample on the selected terrain.";
                return answer;
            },true,true,"1","Planet Lab water and air on the selected body"});
        }
        const auto widths=profile.value("channelWidthsM");
        if (!widths.isUndefined() && (!widths.isObject() || !watershed || !profile.contains("forcing")))
            throw std::invalid_argument("Channel widths require a watershed, weather and an object keyed by cell");
        const auto section=profile.value("bankSection");
        if (!section.isUndefined() && (!section.isObject() || widths.toObject().isEmpty()))
            throw std::invalid_argument("A bank section requires channel widths and a station");
        if (watershed && profile.contains("forcing")) {
            module.extend("planet.runoff",{
                {R::Capability,"planet.surface","cube-heights",{},{"1","metres","65x65"}},
                {R::Capability,"planet.watershed","potential-overflow",{},{"1","body","D8"}},
                {R::Capability,"planet.conditions","weather-grid",{},{"2","body","128x65"}}
            },[](auto& graph){
                graph.registerCapabilities("planet.runoff",{{"water-event",{"2","body","m3/s"}}});
            });
            providers.add({"planet.runoff","m3/s",stars::Planet,[drainage,widths,section,course](Sample& sample,Entry& host) {
                const auto& route=sample.inspect(host.id,"planet.watershed");
                if (!route.value.is()) return route;
                const auto& air=sample.inspect(host.id,"planet.conditions");
                if (!air.value.is()) return air;
                const auto& surface=sample.inspect(host.id,"planet.surface");
                if (!surface.value.is()) return surface;
                const auto survey=detail(surface.value), catchment=detail(route.value), weather=detail(air.value);
                if (survey["terrain"]!=weather["terrain"] || survey["terrain"]!=catchment["terrain"])
                    return Observation::absent(Status::Unsupported,"Runoff inputs have different terrain");
                QJsonObject result;
                try {
                    QJsonObject event{{"widths",widths.toObject()},{"forcing",weather["forcing"]},{"tick",weather["tick"]},{"revision",weather["revision"]}};
                    if (course) event["course"]=true;
                    if (!section.isUndefined()) event["section"]=section;
                    result=invoke(host.seed,{{"op","planet"},{"recipe",survey["recipe"]},
                        {"up",survey["up"]},{"footprint_m",survey["footprintM"]},{"watershed",drainage},{"water",event}});
                } catch (const std::invalid_argument& e) {
                    return Observation::absent(Status::Unsupported,e.what());
                }
                auto record=result["runoff"].toObject();
                const auto reach=record["reach"].toObject();
                if (result["drainageRevision"]!=catchment["revision"] || result["terrain"]!=survey["terrain"] ||
                    record["weather"]!=weather["revision"] || reach["cell"]!=catchment["cell"] ||
                    !reach["dischargeM3S"].isDouble())
                    return Observation::absent(Status::Unsupported,"Runoff inputs and result differ");
                record["terrain"]=survey["terrain"];
                record["drainage"]=catchment["revision"];
                record["owner"]=survey["owner"];
                record["body"]=QString::fromStdString(host.id);
                record["reads"]=QJsonArray{"planet.surface","planet.watershed","planet.conditions"};
                Observation answer(reach["dischargeM3S"].toDouble());
                answer.value.whole=std::make_shared<const QJsonObject>(record);
                answer.validity="Estimated event discharge for one weather interval on an initially dry catchment.";
                return answer;
            },true,true,"2","Catchment runoff from water precipitation"});
        }
    }
    if (names.contains("mineral-finish")) registerFinish(module,providers,finishProfile());
    const bool community=names.contains("community");
    const bool occupied = names.contains("lithos");
    const bool geology = occupied && names.contains("planet");
    auto add = [&](std::string op, const char* name, const char* unit, const char* method,
                   std::vector<std::pair<std::string,std::string>> inputs) {
        if (!names.contains(op)) return;
        std::vector<R> needs{{R::Node,"planet"}};
        const bool layers = op=="ground-layers" || op=="ground-founders";
        if (geology && (op=="lithos" || op=="ground-window" || layers))
            needs.push_back({R::Capability,"planet.surface","dry-materials",{},
                             {"1","volcanic","basement","sediment","ice","unorm8"}});
        if (layers) {
            needs.push_back({R::Edge,"planet","scene"});
            needs.push_back({R::Property,"scene","latitude","degree"});
            needs.push_back({R::Property,"scene","longitude","degree"});
            needs.push_back({R::Property,"scene","height","m"});
            needs.push_back({R::Property,"scene","ground-radius","m"});
        }
        if (op=="community") needs.push_back({R::Property,"planet","biosphere"});
        if (op=="botanist" && occupied) inputs.emplace_back(stones,"1");
        for (const auto& [source,units] : inputs) {
            const auto* rule = providers.find(source);
            if (!rule || rule->unit != units || !(rule->kinds & stars::Planet) || !rule->footprints)
                throw std::invalid_argument(op + " requires " + source + " [" + units + "]");
            if (!module.supports(source,"observation"))
                module.registerCapabilities(source,{{"observation",{units.empty() ? "unitless" : units}}});
            needs.push_back({R::Capability,source,"observation",{}, {units.empty() ? "unitless" : units}});
        }
        module.extend(op+".patch",needs,[](auto&){});
        const bool plants = community || names.contains("botanist");
        const bool substrate = geology && (op=="lithos" || op=="botanist" || op=="ground-window" || layers);
        providers.add({name,unit,stars::Planet,[op,occupied,community,plants,layers,grid,geology,&providers,&shoreline](Sample& s, Entry& host) {
            try {
                if (op=="ground-window" || layers)
                    return window(s,host,providers,shoreline,occupied,plants,layers,op=="ground-layers",
                                  grid);
                return evaluate(s,host,op,occupied,community,geology);
            } catch (const frames::Unavailable& why) {
                return Observation::absent(why.status,why.what());
            }
        },true,true,(op=="community" || (community && layers)) ? "3" : substrate ? "2" : "1",method});
    };
    if (community && (names.contains("botanist") || names.contains("sward") || names.contains("ground-window")))
        throw std::invalid_argument("Select one ground community");
    add("community","botanist.community","1","Grass and woody occupancy before regional or local sampling",
        {{"bodies.land-liquid","1"},{"bodies.land-temperature","K"},{"bodies.land-light","W/m2"},{"bodies.soil-rooting","1"},{moisture,"1"}});
    add("lithos",stones,"1",geology ? "Surveyed fragments weighted by exposed Planet rock" :
        "Admitted granite reference fragments from surveyed dry area",{{mineral,"m2"},{wet,""}});
    if (community)
        add("plantae",growth,"m","Potential flowering height from the resolved community",{{"botanist.community","1"}});
    else add("plantae",growth,"m","Potential flowering shoot height using a meadow reference",{{moisture,"1"},{cover,"1"},{"life.growth","1"}});
    if (names.contains("tallgrass") && (!community || names.contains("plantae")))
        throw std::invalid_argument("Tallgrass requires community and replaces the default Plantae envelope");
    add("tallgrass",growth,"m","Potential long-stemmed bloom height in tall grass",{{"botanist.community","1"}});
    add("botanist",roots,"1","Established meadow bases after ground competition",{{moisture,"1"},{cover,"1"},{growth,"m"}});
    add("sward","botanist.sward","1","Mature grass trial density and vigour under canopy",{{moisture,"1"},{cover,"1"}});
    add("materia",finish,"1","Reference ground roughness under seasonal wetting",{{moisture,"1"}});
    if (names.contains("ground-layers") && names.contains("ground-founders"))
        throw std::invalid_argument("select one ground detail profile");
    if (names.contains("ground-window") || names.contains("ground-layers") || names.contains("ground-founders")) {
        std::vector<std::pair<std::string,std::string>> inputs;
        if (occupied) inputs = {{mineral,"m2"},{wet,""}};
        if (names.contains("botanist"))
            inputs.insert(inputs.end(),{{moisture,"1"},{cover,"1"},{"life.growth","1"}});
        if (community) {
            inputs.emplace_back("botanist.community","1");
            if (!occupied) inputs.emplace_back(wet,"");
            if (names.contains("tallgrass")) inputs.emplace_back(growth,"m");
            inputs.emplace_back("bodies.land-liquid","1");
        }
        if (inputs.empty()) throw std::invalid_argument("ground-window requires lithos or botanist");
        add("ground-window","ground.occupied","1","Admitted centres in a body-fixed disk",inputs);
        if (names.contains("botanist")) inputs.emplace_back("bodies.land-liquid","1");
        if (names.contains("sward") && names.contains("botanist")) inputs.emplace_back("botanist.sward","1");
        add("ground-founders","ground.layers","1","Occupied ground before short grass",inputs);
        add("ground-layers","ground.layers","1","Occupied ground with short grass",inputs);
    }
}

void describe(QJsonObject& out, const std::string& name, const graph::Value& v) {
    if (v.whole && (name=="planet.conditions" || name=="planet.watershed" || name=="planet.runoff" || name=="planet.surface" || name=="lithos.granite" || name==stones || name==growth || name==roots || name==finish || name=="botanist.community" || name=="botanist.sward" || name=="ground.occupied" || name=="ground.layers"))
        out["patch"] = detail(v);
}
} // namespace patch
