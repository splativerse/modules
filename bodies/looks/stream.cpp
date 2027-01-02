#include "stream.h"
#include "fragments.h"
#include "mineral_regions.h"
#include "ground.h"
#include "../modules/surface/plates.h"
#include <substrate/shore.h>
#include <substrate/placement.h>
#include "../system/physics.h"
#ifdef BODIES_HAS_HEIGHT_SOURCE
#include "../sample/patch.h"
#include "../sample/cube_grid.h"
#endif
#ifdef BODIES_HAS_PATCH
#include "ground_window.h"
#endif
#ifdef BODIES_HAS_PLACEMENT
#include "prototypes.h"
#include <plantae/surface.h>
#include "delivery.h"
#include "../sample/region_population.h"
#include "../sample/frames.h"
#include "../system/biosphere.h"
#include "../system/stars.h"
#endif
#include <algorithm>
#include <QCryptographicHash>
#include <QFile>
#include "region_records.h"
#include <QJsonDocument>
#include <iostream>
#include <cmath>
#include <algorithm>
#include <unordered_map>

namespace looks {
namespace {
QString hash(const QByteArray& data) {
    return QString::fromLatin1(QCryptographicHash::hash(data,QCryptographicHash::Sha256).toHex());
}

#ifdef BODIES_HAS_PLACEMENT
// Serialize the mesh library once when publishing the scene. Workers
// verify the pool-bound table against Plantae before accepting requests.
Prototypes shapesFor(const botanist::Pool& pool,QJsonObject& input,bool pieces) {
    Prototypes resources;
    QJsonArray palette;
    const bool habitat = qgetenv("SPLATIVERSE_SURFACE_PROFILE")=="habitat-v1";
    const int revision = habitat ? plantae::surface::habitatMorphologyRevision : plantae::surface::morphologyRevision;
    const auto mode = pieces ? plantae::surface::Pieces::Include : plantae::surface::Pieces::Omit;
    QJsonObject foliage;
    for (const auto& l : pool.lineages) {
        if (l.stratum==botanist::Stratum::Canopy)
            foliage[QString::fromStdString(l.id)]=QString::fromLatin1(plantae::foliageName(l.id,l.form));
        for (const auto& spec : plantae::surface::palette(l,revision,mode)) {
            const auto model=resources.add(spec,spec.modelKey());
            palette.append(QJsonArray{QString::fromStdString(l.id),model.variant,model.name,model.height});
        }
    }
    input["foliage"]=foliage;
    input["pool"]=QString::fromStdString(pool.id);
    input["morphologyRevision"]=revision;
    input["lineageRevision"]=2;
    input["plantaeRevision"]=plantae::fieldRevision;
    input["placementRevision"]=habitat
        ? botanist::habitatPlacementRevision : botanist::placementRevision;
    input["palette"]=palette;
    return resources;
}

struct Shapes {
    std::map<std::string,std::array<Model,4>> variants;
    std::map<std::string,double> legacyBaseRatio;
    bool legacy;
    int placementRevision, morphologyRevision;
    Shapes(const botanist::Pool& pool,const QJsonObject& input)
        : legacy(!input.contains("palette") && !input.contains("morphologyRevision")),
          placementRevision(input.contains("placementRevision") ? input["placementRevision"].toInt() : 2),
          morphologyRevision(legacy ? plantae::morphologyRevision : input["morphologyRevision"].toInt()) {
        if (input.contains("lineageRevision") && input["lineageRevision"]!=2)
            throw std::runtime_error("Unrecognized lineage revision");
        if (input.contains("plantaeRevision") && input["plantaeRevision"]!=plantae::fieldRevision)
            throw std::runtime_error("Unrecognized Plantae revision");
        if (placementRevision!=2 && placementRevision!=botanist::placementRevision &&
            placementRevision!=botanist::habitatPlacementRevision)
            throw std::runtime_error("Unrecognized surface placement revision");
        if (input["pool"].toString()!=QString::fromStdString(pool.id))
            throw std::runtime_error("Surface resource belongs to a different species pool");
        if (morphologyRevision!=plantae::morphologyRevision && morphologyRevision!=plantae::surface::morphologyRevision &&
            morphologyRevision!=plantae::surface::habitatMorphologyRevision)
            throw std::runtime_error("Unrecognized surface morphology");
        const auto palette=input["palette"].toArray();
        int i=0;
        for (const auto& l : pool.lineages) {
            if (legacy && l.form!=botanist::Form::Tuft) continue;
            for (const auto& spec : plantae::surface::palette(l,morphologyRevision)) {
                const auto key=spec.modelKey();
                const auto name=modelName(key);
                const auto v=spec.variant;
                // First-generation streams used these measured tuft tops
                // and stock woody models. No geometry is needed to replay.
                double height=(v&2) ? .80f : .34f;
                if (!legacy) {
                    const auto row=palette.at(i++).toArray();
                    height=row.at(3).toDouble();
                    if (row.size()!=4 || row.at(0).toString()!=QString::fromStdString(l.id) ||
                        row.at(1).toInt(-1)!=int(v) || row.at(2).toString()!=name || !(height>0 && height<=54))
                        throw std::runtime_error("Invalid surface palette entry");
                    // The scale denominator must match the mesh bound to
                    // this variant. Discard the geometry after this check.
                    const auto geometry=spec.generate(l.id,v);
                    if (std::abs(height-geometry.heightM)>1e-6)
                        throw std::runtime_error("Surface palette height differs from its prototype");
                    // Only archived mixed resources measured the mesh for clearance.
                    if (input.contains("plateFragments") && !input.contains("basalContactRevision") &&
                        geometry.trunkRadiusM>0) {
                        auto& radius=legacyBaseRatio[l.id];
                        for (const auto& vertex : geometry.vertices) if (vertex[1]<=0)
                            radius=std::max(radius,std::hypot(vertex[0],vertex[2])/height);
                    }
                }
                variants[key].at(v)={name,int(v),height,0.,QString::fromStdString(std::string(spec.detail))};
            }
        }
        if (i!=palette.size() || i>64) throw std::runtime_error("Invalid surface palette size");
    }
    Model model(const botanist::Entity& e) const {
        if (!legacy || e.form==botanist::Form::Tuft)
            if (const auto spec=plantae::surface::select(e,morphologyRevision))
                return variants.at(spec->modelKey()).at(spec->variant);
        return stock(e.form,e.heightM,e.lineageId);
    }
};

struct Habitat {
    graph::Module module = stars::withBiosphere();
#ifdef BODIES_HAS_PATCH
    GroundWindow ground;
    std::optional<land::Community> community;
#endif
    std::unique_ptr<graph::Graph> world;
    graph::Entry* host = nullptr;
    bool ownerHalo, rootContact, basalContact, bodyPopulation;
    std::string reality, revision;
    double seconds;
    botanist::Pool pool;
    std::unique_ptr<MineralRegions> minerals;
    std::vector<frames::GroundDisk> reservations;

    explicit Habitat(const QJsonObject& input, bool finish=false)
        : ownerHalo(input.contains("vertexHalo")), rootContact(input.contains("rootContactRevision")),
          basalContact(input.contains("basalContactRevision")), seconds(input["seconds"].toDouble()) {
        if (basalContact && (!input.contains("plateFragments") ||
                             input["basalContactRevision"]!=botanist::basalContactRevision))
            throw std::runtime_error("Unrecognized basal contact revision");
        if (input["version"].toInt()!=1 || !input["seconds"].isDouble())
            throw std::runtime_error("Unknown surface resource");
        if (rootContact && input["rootContactRevision"]!=botanist::rootContactRevision)
            throw std::runtime_error("Unrecognized root contact revision");
        if (ownerHalo && input["vertexHalo"]!=1)
            throw std::runtime_error("Unrecognized vertex halo revision");
#ifdef BODIES_HAS_PATCH
        if (input.contains("groundProfile")) {
            auto terrain=input["groundSurvey"].toObject();
            if (!terrain.isEmpty()) {
                const auto bytes=QJsonDocument(terrain).toJson(QJsonDocument::Compact);
                const auto digest=QCryptographicHash::hash(bytes,QCryptographicHash::Sha256).toHex();
                if (input["heightSource"]!=QString::fromLatin1(digest))
                    throw std::invalid_argument("Ground survey differs from terrain snapshot");
            }
            if (terrain.contains("banks")) terrain["contact"]=input["contact"];
            ground.install(module,input["groundProfile"].toObject(),
                input.contains("heightSource") ? input["referenceRadiusM"].toDouble() : surface::terrainRadiusM,
                terrain);
        }
        if (input.contains("standRevision")) {
            const int revision=input["standRevision"].toInt();
            const bool shoots=(revision==1 || revision==3) && !input.contains("canopyPalette") &&
                input["groundProfile"].toObject()["modules"].toArray().contains("bodies.sward");
            if (!shoots && ((revision!=1 && !(revision==2 && ground.tallgrass())) || input["canopyPalette"]!=1))
                throw std::invalid_argument("Unknown stand revision or missing placement palette");
        }
#endif
        QByteArray lines;
        bool companions=false;
        for (const auto value : input["catalogue"].toArray()) {
            const auto row = value.toObject();
            companions |= row.contains("companion-candidates");
            lines += QJsonDocument(row).toJson(QJsonDocument::Compact)+'\n';
        }
        if (input.contains("groundReservations") && !input.contains("groundProfile"))
            module=frames::world(std::move(module));
        auto source = graph::fromLines(module,lines.toStdString());
        reality = std::to_string(source.seed);
        revision = input["heightSource"].toString("1").toStdString();
        bodyPopulation=input.contains("populationRevision");
        if (bodyPopulation && input["populationRevision"]!=1)
            throw std::invalid_argument("Unknown population revision");
        world = std::make_unique<graph::Graph>(module,source.seed,std::move(source.statements),source.kept);
        world->parts.insert("climate");
        world->parts.insert("biosphere");
        if (companions) world->parts.insert("companions");
        host = world->find(input["body"].toString().toStdString());
        if (!host || !world->there(*host) || host->kind != stars::Planet ||
            world->get(*host,"biosphere").text != "established" ||
            world->get(*host,"biosphere-key").text != input["key"].toString().toStdString())
            throw std::runtime_error("Unconfirmed surface host");
        if (input.contains("groundReservations") || input.contains("groundProfile"))
            reservations=frames::groundDisks(*world,*host);
        pool = botanist::Pool::generate(host->id,"1",host->seed);
#ifdef BODIES_HAS_PATCH
        if (input.contains("canopyPalette")) {
            if (input["canopyPalette"]!=1 ||
                !input["groundProfile"].toObject()["modules"].toArray().contains("bodies.community"))
                throw std::invalid_argument("Canopy palette requires community placement");
            std::erase_if(pool.lineages,[](const auto& l){ return l.stratum!=botanist::Stratum::Canopy; });
        }
        community=ground.community(pool);
        if (input.contains("detailModels"))
            ground.models(input["detailModels"].toObject(),input.value("standRevision").toInt(),bodyPopulation ? "1" : revision);
#endif
        if (input.contains("plateFragments")) minerals = std::make_unique<MineralRegions>(input,finish);
    }
};

double scalar(const QJsonValue& value) {
    if (!value.isDouble() || !std::isfinite(value.toDouble())) throw std::runtime_error("Invalid surface sample");
    return value.toDouble();
}

land::RegionTrace traceRequest(const QJsonObject& request) {
    const auto q=request["explain"].toObject();
    if (!request["facts"].toBool() || !q.contains("limit"))
        throw std::runtime_error("Expected facts and a bounded explanation");
    land::RegionTrace trace{scalar(q["x"]),scalar(q["z"]),scalar(q["radius"]),q["limit"].toInt(-1)};
    if (q.contains("clip")) {
        const auto rect=q["clip"].toArray();
        if (rect.size()!=4) throw std::runtime_error("Expected four clip coordinates");
        for (int i=0;i<4;++i) trace.clip[i]=scalar(rect[i]);
    }
    return trace;
}

QJsonObject explainPopulation(const land::RegionTrace& trace, const botanist::Population& census,
                              const Habitat& habitat, const Shapes& shapes) {
    const bool community=habitat.module.extensions.contains("community.patch");
    QJsonArray decisions;
    for (const auto& d : trace.decisions) {
        const auto* entity=census.find(d.id);
        if (bool(entity)!=(d.outcome=="established"))
            throw std::runtime_error("Placement decision disagrees with registered population");
        QJsonObject row{{"id",QString::fromStdString(d.id)},{"cell",d.cell},
                        {"lineageId",QString::fromStdString(d.lineage)},{"rooting",d.rooting},
                        {"nominalXZ",QJsonArray{d.x,d.z}},{"outcome",QString::fromStdString(d.outcome)}};
        if (!d.parent.empty()) row["parentId"]=QString::fromStdString(d.parent);
        if (d.fraction) row["coverFraction"]=*d.fraction;
        if (d.ceilingM) row["growthCeilingM"]=*d.ceilingM;
        if (d.fine) {
            const auto test=botanist::tuftDecision(*d.fine,d.id);
            row["soil"]=QJsonObject{{"fineFraction",*d.fine},{"draw",test.draw},
                                    {"probability",test.probability},{"passed",test.passes()}};
        }
        if (entity) {
            row["heightM"]=entity->heightM;
            row["form"]=botanist::nameOf(entity->form);
            row["stratum"]=botanist::nameOf(entity->stratum);
            if (auto f=community ? std::nullopt : plantae::surface::floweringDecision(*entity,shapes.morphologyRevision))
                row["floweringHabit"]=QJsonObject{{"draw",int(f->draw)},{"threshold",int(f->threshold)},
                                                  {"bins",int(f->bins)},{"passed",f->passes()}};
        }
        decisions.append(row);
    }
    return {{"version",1},{"provider",community ? "botanist.population" : "life.population"},{"pool",QString::fromStdString(census.poolId)},
            {"body",QString::fromStdString(habitat.host->id)},{"seconds",habitat.seconds},
            {"reality",QString::fromStdString(habitat.reality)},{"revision",QString::fromStdString(habitat.revision)},
            {"placementRevision",community ? 1 : shapes.placementRevision},{"morphologyRevision",shapes.morphologyRevision},
            {"tuftEstablishmentRevision",community ? QJsonValue::Undefined : QJsonValue(botanist::tuftEstablishmentRevision)},
            {"considered",trace.considered},{"decisions",decisions},
            {"status",trace.considered>trace.limit ? "truncated" : "complete"}};
}

QJsonObject resolve(Habitat& h, const Shapes& shapes, const QJsonObject& request) {
    const auto home = request["home"].toArray();
    if (home.size()!=3) throw std::runtime_error("Expected face and two region indices");
    land::Region region{home[0].toInt(-1), home[1].toInt(-1), home[2].toInt(-1),scalar(request["radiusM"]),{}};
    region.reservations = h.reservations;
    region.rootContact = h.rootContact;
    region.bodyPopulation = h.bodyPopulation;
    region.inspectCanopy = request["inspectCanopy"].toBool();
    region.placementRevision = shapes.placementRevision;
    region.ownerHalo = h.ownerHalo;
#ifdef BODIES_HAS_PATCH
    if (h.community) region.community=&*h.community;
#endif
    const auto cells = request["cells"].toArray();
    if (cells.size()!=64) throw std::runtime_error("Expected 64 surface samples");
    auto measurement = [](const QJsonArray& c) -> land::RegionCell {
        if (c.size()!=7) throw std::runtime_error("Expected direction, heights, grade and wet share");
        return {{scalar(c[0]),scalar(c[1]),scalar(c[2])},scalar(c[3]),scalar(c[4]),scalar(c[5]),scalar(c[6])};
    };
    for (int i=0;i<64;++i) region.cells[i] = measurement(cells[i].toArray());
    if (request.contains("halo")) {
        const auto halo = request["halo"].toArray();
        if (halo.size()!=36) throw std::runtime_error("Expected 36 neighbouring surface samples");
        auto& border = region.halo.emplace();
        for (int i=0;i<36;++i) border[i] = measurement(halo[i].toArray());
    }
    if (request.contains("surveyLevel")) {
        region.surveyLevel=request["surveyLevel"].toInt(-1);
        if (region.surveyLevel < 1 || request["facts"].toBool())
            throw std::runtime_error("A canopy survey provides estimates only");
    }
    const bool woodyOnly=request["woodyOnly"].toBool();
#ifdef BODIES_HAS_PATCH
    region.surveyCover=woodyOnly && h.ground.tufts() && request["coverV1"].toBool();
#endif
    std::optional<land::RegionTrace> trace;
    if (request.contains("explain")) trace=traceRequest(request);
    const auto page = land::resolveRegion(*h.world,*h.host,region,h.reality,h.revision,h.seconds,
                                          woodyOnly,trace ? &*trace : nullptr);
    if (!woodyOnly && (!page.population || page.population->poolId!=h.pool.id))
        throw std::runtime_error("Missing or mismatched regional population");
#ifdef BODIES_HAS_PATCH
    QJsonObject detail;
    if (request.contains("detail")) {
        if (woodyOnly || region.surveyLevel || !region.halo || trace || request.contains("groundWindow")
            || !request["facts"].toBool())
            throw std::invalid_argument("Surface detail requires a full page with facts and halo");
        detail=h.ground.draw(*h.world,*h.host,region,h.seconds,request["detail"].toArray());
    }
    if (request.contains("groundWindow")) {
        if (woodyOnly || !region.halo || trace || !request["facts"].toBool())
            throw std::invalid_argument("Ground inspection requires a full page with facts and halo");
        return {{"home",home},{"groundWindow",h.ground.inspect(*h.world,*h.host,region,h.seconds,
                                                               request["groundWindow"].toObject())}};
    }
#else
    if (request.contains("groundWindow") || request.contains("detail")) throw std::invalid_argument("Ground providers unavailable");
#endif
    // An inspector can stop at the registered census. It needs neither
    // fragment placement nor the records and materials used for drawing.
    if (trace && request["explain"].toObject()["only"].toBool())
        return {{"home",home},{"explanation",explainPopulation(*trace,*page.population,h,shapes)}};
    const auto& members=page.entities();
    QByteArray grid;
    auto encode = [](double v){ return char(std::lround(255*std::clamp(v,0.,1.))); };
    for (int i=0;i<64;++i) {
        grid.append(encode(page.fines[i]));
        grid.append(encode(woodyOnly ? 0. : page.mat[i]));
    }
    RegionRecords records;
    const bool facts=request["facts"].toBool();
    std::unordered_map<std::string_view,quint8> labels;
    std::map<QString,quint8> detailLabels;
    std::unordered_map<std::string_view,quint16> roots;
    if (facts) {
        records.beginFacts("land.population/1",{"heightM"});
        if (region.community)
            labels.emplace("plantae.perennial",records.label({{"lineageId","plantae.perennial"},{"form","tuft"},{"stratum","ground"}}));
        for (const auto& l : h.pool.lineages)
            labels.emplace(l.id,records.label({{"lineageId",QString::fromStdString(l.id)},
                                               {"form",botanist::nameOf(l.form)},{"stratum",botanist::nameOf(l.stratum)}}));
    }
    if (h.minerals && !region.surveyLevel && !woodyOnly) {
        // Reserve the contacts of all established stems before limiting
        // delivery. A hidden shoot should still exclude a stone.
        GroundOccupancy occupied;
        occupied.fines=page.fines;
        occupied.mat=page.mat;
        for (const auto& e : members) {
            const double x=e.eastM, z=-e.northM;
            double radius;
            if (region.community) radius=region.community->contact(e);
            else if (h.basalContact) radius=botanist::basalRadiusM(e.form,e.heightM);
            else {
                const auto found=shapes.legacyBaseRatio.find(e.lineageId);
                radius=found==shapes.legacyBaseRatio.end() ? .04 : found->second*e.heightM;
            }
            // Reserve physical contact in the same chart units as the mineral search.
            radius*=surface::terrainRadiusM/region.radiusM;
            for (int j=std::max(0,int((z-radius)/16));j<=std::min(7,int((z+radius)/16));++j)
                for (int i=std::max(0,int((x-radius)/16));i<=std::min(7,int((x+radius)/16));++i)
                    occupied.roots[8*j+i].push_back({x,z,radius});
        }
        h.minerals->append(request,records,grid,&occupied);
    }
    int limited = 0;
    const auto* draws=&members;
#ifdef BODIES_HAS_PATCH
    GroundWindow::Groups groups;
    QJsonObject deliveredGroups;
    if (!woodyOnly && h.ground.stands()) {
        groups=h.ground.group(region,page,request["placementAudit"].toBool());
        if (!groups.variants.empty()) draws=&groups.draws;
    }
    if (!detail.isEmpty()) {
        detail=h.ground.append(detail,request["detail"].toArray(),groups,records,limited,request["placementAudit"].toBool());
        QJsonArray registered;
        for (const auto& [id,forms] : h.module.capabilities)
            if (forms.contains("compute")) registered.append(QString::fromStdString(id));
        if (!registered.isEmpty()) detail["registeredCompute"]=registered;
        if (region.community) detail["populationProvider"]=QStringLiteral("botanist.population");
    }
#endif
    const auto omitted=deliver(*draws,records.size(),[&](const botanist::Entity& e) {
        auto model = [&]{
#ifdef BODIES_HAS_PATCH
            if (e.form==botanist::Form::Tuft) {
                if (auto it=groups.variants.find(e.id); it!=groups.variants.end()) {
                    // Oversized pages can omit secondary groups during delivery.
                    if (!groups.links.isEmpty()) {
                        const auto id=QString::fromStdString(e.id);
                        deliveredGroups[id]=groups.links.value(id);
                    }
                    return Model{"ground-stand",it->second,h.ground.height("stand",it->second),0.,"plantae.stand"};
                }
                if (region.community) {
                    const int variant=graph::keyed(1,e.id)%2;
                    return Model{"ground-tuft",variant,h.ground.height("tuft",variant),0.,"plantae"};
                }
            }
#endif
            return shapes.model(e);
        }();
        const double scale = std::clamp(e.heightM/model.height,.01,std::min(2.,52./model.height));
        limited += scale != e.heightM/model.height;
        const auto row=records.append(e.id,model.name,model.variant,e.eastM,-e.northM,scale,e.turnDeg,!e.parentId.empty());
        if (!facts) return;
        // A stand can span multiple parents. The audit links its actual
        // members instead of attributing it to the first shoot's root.
        if (model.name=="ground-stand" && !e.parentId.empty()) {
            auto [it,added]=detailLabels.try_emplace(model.name);
            if (added) it->second=records.label({{"provider","plantae.stand"},{"form","tuft"},{"stratum","ground"}});
            records.describe(it->second,{e.heightM});
            return;
        }
        auto label=labels.at(e.lineageId);
        if (!model.detail.isEmpty()) {
            auto [it,added]=detailLabels.try_emplace(model.name);
            if (added) it->second=records.label({{"lineageId",QString::fromStdString(e.lineageId)},
                {"form",botanist::nameOf(e.form)},{"stratum",botanist::nameOf(e.stratum)},{"morphology",model.detail}});
            label=it->second;
        }
        if (e.parentId.empty()) {
            roots.emplace(e.id,row);
            records.describe(label,{e.heightM});
        } else if (const auto it=roots.find(e.parentId); it!=roots.end()) {
            records.describe(label,{e.heightM},it->second);
        } else if (page.population && page.population->externalParents.contains(e.parentId)) {
            records.describe(label,{e.heightM},RegionRecords::externalParent,e.parentId);
        } else throw std::runtime_error("Missing surface parent");
    });
    auto reply=records.reply(home,grid,limited);
#ifdef BODIES_HAS_PATCH
    if (region.surveyCover) {
        QByteArray density;
        for (double fraction : page.mat) density.append(encode(fraction));
        // Keep the tall stand silhouette fit. Short cover already describes
        // projected ground occupation. Use its own prototype and unit area.
        const bool tall=region.community && h.ground.tallgrass() && h.ground.stands();
        const QString kind=tall ? "stand" : "tuft";
        reply["coverV1"]=QJsonObject{{"name","ground-"+kind},{"variant",1},
            {"heightM",h.ground.coverHeight(kind)},{"areaRatio",tall ? 1.19 : 1.},
            {"density",QString::fromLatin1(density.toBase64())}};
    }
    if (!deliveredGroups.isEmpty()) reply["standGroups"]=deliveredGroups;
    if (!detail.isEmpty()) reply["detail"]=detail;
#endif
    if (region.inspectCanopy) {
        QJsonArray cells;
        for (const auto& cell : page.canopyCells) {
            if (!cell) { cells.append(QJsonValue::Null); continue; }
            const auto& d = cell->demand;
            cells.append(QJsonObject{{"cover",d.cover},{"expected",d.expected},{"limit",d.limit},
                                     {"admitted",d.admitted},{"established",cell->established}});
        }
        reply["canopyCells"]=cells;
    }
    if (facts && page.population) {
        auto metadata=reply["facts"].toObject();
        metadata["population"]=QJsonObject{
            {"provider",region.community ? "botanist.population" : "life.population"},{"count",qint64(members.size())},
            {"externalParents",qint64(page.population->externalParents.size())},
            {"pool",QString::fromStdString(page.population->poolId)}};
        reply["facts"]=metadata;
    }
    if (trace) reply["explanation"]=explainPopulation(*trace,*page.population,h,shapes);
    if (region.surveyLevel) reply["surveyLevel"]=region.surveyLevel;
    if (omitted) reply["omitted"]=qint64(omitted);
    return reply;
}
#endif

template<class Resources>
void publish(const QJsonObject& input,const Resources& resources,const QString& support,
             Scene& scene,QJsonObject& files,QJsonObject& report) {
    const auto data=QJsonDocument(input).toJson(QJsonDocument::Compact);
    const auto id="surface-1-"+hash(data+QJsonDocument(resources.files).toJson(QJsonDocument::Compact));
    QJsonObject scatter{{"id",id},{"version",1},{"instances",QJsonArray{}},{"smallPolicy","layered"},
                        {"prototypes",resources.declarations},{"stream","surface.json"}};
    if (input.contains("detailModels")) scatter["detailSpan"]=16;
    const bool survey = input.contains("heightSource");
    if (survey) scatter["heightSource"]=input["heightSource"];
    const QString location = support.isEmpty() && !survey ? "(landforms plates)" : "(planet (seed 1)";
    if (scene.text.count(location)!=1) throw std::runtime_error("Unsupported stream surface");
    if (!support.isEmpty()) scatter["support"]=support;
    for (auto f=resources.files.begin(); f!=resources.files.end(); ++f) files.insert(f.key(),f.value());
    files["surface.json"]=QString::fromUtf8(data);
    files["surface.scatter.json"]=QString::fromUtf8(QJsonDocument(scatter).toJson(QJsonDocument::Compact));
    scene.text.prepend(resources.bindings);
    scene.text.replace(location,location+" (scatter \"surface.scatter.json\")");
    QJsonObject summary{{"id",id},{"host",input["body"]},{"seconds",input["seconds"]},
                        {"prototypeCount",resources.declarations.size()},{"regionWidth",128}};
    if (input.contains("detailModels")) summary["detailSpan"]=16;
    if (input["groundProfile"].toObject()["modules"].toArray().contains("bodies.community"))
        summary["populationProvider"]="botanist.population";
    if (input.contains("groundReservations")) summary["groundReservations"]=input["groundReservations"];
    if (input.contains("referenceRadiusM")) summary["referenceRadiusM"]=input["referenceRadiusM"];
    if (survey) summary["heightSource"]=input["heightSource"];
    if (input.contains("dryGrade")) summary["dryGrade"]=input["dryGrade"];
    if (input.contains("chipSupplyRevision")) summary["chipSupplyRevision"]=input["chipSupplyRevision"];
    if (input.contains("chipSizeRevision")) summary["chipSizeRevision"]=input["chipSizeRevision"];
    if (input.contains("blockProfile")) summary["blockProfile"]=input["blockProfile"];
    if (input.contains("reliefStencil")) summary["reliefStencil"]=input["reliefStencil"];
    if (!support.isEmpty()) summary["support"]=support;
    else {
        summary["pool"]=input["pool"];
        summary["morphologyRevision"]=input["morphologyRevision"];
        summary["lineageRevision"]=input["lineageRevision"];
        summary["plantaeRevision"]=input["plantaeRevision"];
        summary["placementRevision"]=input["placementRevision"];
        summary["rootContactRevision"]=input["rootContactRevision"];
        if (input.contains("basalContactRevision")) summary["basalContactRevision"]=input["basalContactRevision"];
        summary["vertexHalo"]=input["vertexHalo"];
    }
    report["surfaceStream"]=summary;
}

template<class Resolve>
int serve(Resolve compute) {
    std::string line;
    while (std::getline(std::cin,line)) {
        QJsonObject result;
        try {
            if (line.size()>65536) throw std::runtime_error("Oversize surface request");
            result=compute(QJsonDocument::fromJson(QByteArray::fromStdString(line)).object());
        } catch (const std::exception& e) {
            result={{"error",QString::fromUtf8(e.what())}};
        }
        const auto bytes=QJsonDocument(result).toJson(QJsonDocument::Compact);
        std::cout.write(bytes.constData(),bytes.size()) << '\n' << std::flush;
    }
    return 0;
}
} // namespace

#ifdef BODIES_HAS_PATCH
// Offer one profile per shared asset at publication. The regional
// worker and the placement catalogue never see this visual hint.
static void offerSpectra(QJsonObject& files,QJsonObject& report) {
    int count=0;
    for (const QString& key : files.keys()) {
        if (!key.endsWith(".obj")) continue;
        const auto obj=files.value(key).toString();
        if (obj.isEmpty() || obj.size()>16*1024*1024) continue;
        const auto response=patch::invoke(0,{{"op","spectrum"},{"obj",obj}});
        const auto bands=response["bands"].toArray();
        if (bands.size()!=2) continue;
        files[key]=obj+QString("\n# ray-spectrum-v1 %1 %2\n").arg(bands[0].toInt()).arg(bands[1].toInt());
        ++count;
    }
    report["shapeSpectra"]=count;
}
#endif

void attachStream(const QJsonArray& catalogue,const QJsonObject& body,double seconds,StreamFeatures features,
                  Scene& scene,QJsonObject& files,QJsonObject& report) {
    const auto [solid,pieces,detail,spectrum,aggregate,finishForm]=features;
    const auto selection=qgetenv("SPLATIVERSE_MINERAL_FINISH");
    const bool finish=finishForm && !selection.isEmpty() && selection!="off";
    const bool frozen=frozenSurface(scene,body) &&
        body["sea-of"].toObject()["value"]=="water" && scene.text.contains("(ice ");
    const bool dry=scene.terrain.value("radiusExplicit").toBool() && scene.terrain.value("model")=="dry-v1" && seaFraction(body)==0.;
    const bool mineral=solid && (frozen || dry) && scene.text.contains("(bare ");
    const auto prop=[&](const char* key) { return body[key].toObject().value("value"); };
    const auto sea=seaFraction(body);
    const auto rockyShore=[&] {
        return sea && substrate::shoreHost(prop("class").toString().toStdString(),
            prop("rock").toDouble(-1),*sea,prop("sea-of").toString().toStdString(),
            prop("sea-phase").toString().toStdString()).status == graph::Status::Available;
    };
    const auto height = scene.terrain.value("heightSource").toString();
    const bool survey = !height.isEmpty();
    // Signed rock and surveyed water contact establish mineral support.
    // Retain the explicit sterile requirement on legacy Ray plates.
    const bool plate=solid && (survey || scene.text.contains("(landforms plates)")) &&
        (scene.populationSeaPercent || (scene.text.contains("(bare ") && (survey || prop("biosphere")=="sterile"))) &&
        rockyShore() && groundColor(body);
    if (!scene.populationSeaPercent && !mineral && !plate) return;
    QJsonArray rows;
    int reserved=0;
    for (const auto value : catalogue) {
        auto row=value.toObject();
        row.remove("neighborhood");
        if (row.value("kind")=="scene" && row.contains("ground-radius")) ++reserved;
        rows.append(row);
    }
    QJsonObject input{{"version",1},{"catalogue",rows},{"body",body["id"]},{"seconds",seconds}};
    if (reserved) input["groundReservations"]=reserved;
    if (survey) {
        input["heightSource"]=height;
        input["referenceRadiusM"]=scene.terrain["referenceRadiusM"];
        input["terrainRevision"]=height;
        // A survey is a dependency of placement, never its random seed.
        // Keep archived streams on their original digest-based identity.
        input["populationRevision"]=1;
#ifdef BODIES_HAS_HEIGHT_SOURCE
        if (report["heightSource"].toObject()["finish"]=="regolith-v1")
            input["groundSurvey"]=report["heightSource"];
        if (report["heightSource"].toObject().contains("banks")) {
            const auto weather=QJsonDocument::fromJson(files["planet.conditions"].toString().toUtf8()).object();
            const auto currents=weather["currents"].toArray();
            if (weather.isEmpty() || (!currents.isEmpty() && weather["currentHeight"]!=height))
                throw std::invalid_argument("Channel mask requires matching weather and bed");
            input["groundSurvey"]=report["heightSource"];
            input["currents"]=currents;
            input["contact"]=height+"/"+hash(QJsonDocument(currents).toJson(QJsonDocument::Compact));
        }
#endif
    }
    if (mineral || plate) {
        input["chipSizeRevision"]=substrate::chipSizeRevision;
        if (plate) {
            input["plateFragments"]=1;
            if (qgetenv("SPLATIVERSE_SURFACE_PROFILE")=="habitat-v1")
                input["chipSupplyRevision"]=substrate::chipSupplyRevision;
        }
        else input["frozen"]=frozen;
        if (dry) input["dryGrade"]=1;
        if (dry || plate) {
            input["reliefStencil"]=1;
            input["blockProfile"]=1;
        }
        input["physicalRadiusM"]=body["radius"].toObject()["value"].toDouble()*stars::physics::earthRadius;
        // The old ice resource has no reference radius. Keep its hash
        // unchanged so an archived session regenerates the original page.
        if (frozen && scene.terrain.value("radiusExplicit").toBool())
            input["referenceRadiusM"]=scene.terrain["referenceRadiusM"];
        if (!survey) input["terrainRevision"]=plate ? surface::plateSea(sea).terrain() :
            frozen ? "frozen-sea-1" : scene.terrain["id"].toString();
        input["albedo"]=frozen ? QJsonArray{iceReflectance[0],iceReflectance[1],iceReflectance[2]}
                              : body["ground-color"].toObject()["value"].toArray();
        if (!scene.populationSeaPercent) {
            MineralRegions minerals(input,finish);
            auto resources = minerals.resources();
#ifdef BODIES_HAS_PATCH
            if (spectrum) offerSpectra(resources.files,report);
#endif
            publish(input,resources,frozen ? "frozen-sea" : "ground",scene,files,report);
            if (survey) {
                auto summary=report["surfaceStream"].toObject();
                const bool profiled=body.contains("biosphere") || body.contains("biosphere-key");
                summary["biosphere"]=profiled ? prop("biosphere").toString("unknown") : QStringLiteral("omitted");
                report["surfaceStream"]=summary;
            }
            if (finish) minerals.deliverFinish(scene.text,files,report);
            report["fragmentShape"] = resources.shapeEvidence;
            return;
        }
    }
#ifdef BODIES_HAS_PLACEMENT
    input["key"]=body["biosphere-key"].toObject()["value"];
    input["vertexHalo"]=1;
    input["rootContactRevision"]=botanist::rootContactRevision;
    if (plate) input["basalContactRevision"]=botanist::basalContactRevision;
#ifdef BODIES_HAS_PATCH
    const bool groundRequested=!qEnvironmentVariableIsEmpty("SPLATIVERSE_SURFACE_PROFILE");
    const auto profileName=qgetenv("SPLATIVERSE_SURFACE_PROFILE");
    const bool requested=profileName=="community-v4";
    const bool tall=requested || profileName=="community-v3";
    const bool stands=tall || profileName=="community-v2";
    const bool community=stands || profileName=="community-v1";
    // All contact dependencies must fit inside one halo cell.
    // Tiny bodies can still use regional placement and the signed survey.
    const bool narrow=survey && input["referenceRadiusM"].toDouble()<GroundWindow::minDrawRadiusM(community);
    if (detail && groundRequested && narrow)
        report["standFallback"]="Contact support exceeds the terrain halo";
    if (detail && (survey ? groundRequested && !narrow : !scene.terrain.value("radiusExplicit").toBool())) {
        const bool fitted=requested && aggregate;
        if (requested && !aggregate) report["standFallback"]="community-v3";
        if (stands) input["standRevision"]=fitted ? 2 : 1;
        QFile profile(tall ? ":/ground/tallgrass.json" : community ? ":/ground/community.json" : ":/ground/sward.json");
        if (!profile.open(QIODevice::ReadOnly)) throw std::runtime_error("Missing ground profile");
        auto selected=QJsonDocument::fromJson(profile.readAll()).object();
        if (survey) {
            auto modules=selected["modules"].toArray();
            modules.append("bodies.planet");
            selected["modules"]=modules;
            input["groundSurvey"]=report["heightSource"];
        }
        if (qgetenv("SPLATIVERSE_SURFACE_SHADERS")=="1") {
            auto modules=selected["modules"].toArray();
            modules.append("bodies.shaders");
            selected["modules"]=modules;
        }
        if (community) input["canopyPalette"]=1;
        input["groundProfile"]=selected;
    }
#endif
    Habitat h(input,finish);
    auto resources=shapesFor(h.pool,input,pieces);
    if (h.minerals) {
        const auto rock = h.minerals->resources();
        for (const auto declaration : rock.declarations) resources.declarations.append(declaration);
        for (auto i=rock.files.begin(); i!=rock.files.end(); ++i) resources.files.insert(i.key(),i.value());
        resources.bindings+=rock.bindings;
        report["fragmentShape"] = rock.shapeEvidence;
    }
#ifdef BODIES_HAS_PATCH
    if (input.contains("groundProfile")) {
        const bool brush=qgetenv("SPLATIVERSE_SURFACE_PROFILE")=="sward-brush";
        const bool shoots=brush || qgetenv("SPLATIVERSE_SURFACE_PROFILE")=="sward-stands";
        if (shoots) {
            if (resources.declarations.size()+GroundWindow::standPaletteSize<=GroundWindow::prototypeLimit)
                input["standRevision"]=brush ? 3 : 1;
            else report["standFallback"]="sward";
        }
        input["detailModels"]=addGroundModels(resources,h.host->seed,input.value("standRevision").toInt(),
                                               h.ground.tallgrass(),pieces && (h.ground.tallgrass() || shoots),h.community.has_value());
    }
    if (spectrum) offerSpectra(resources.files,report);
#endif
    publish(input,resources,{},scene,files,report);
    if (finish && h.minerals) h.minerals->deliverFinish(scene.text,files,report);
#endif
}

#ifdef BODIES_HAS_HEIGHT_SOURCE
namespace {
// Resolve contact once for the whole page. Both the independent mineral
// worker and the mixed habitat must see it, including across owner halos.
class ChannelMask {
    QString key;
    QJsonObject mineral;
    bool independent = false;
    quint64 owner=0;
public:
    explicit ChannelMask(const QJsonObject& input) {
        const auto terrain=input["groundSurvey"].toObject();
        const bool finish=terrain["finish"]=="regolith-v1";
        if (!finish && !terrain.contains("banks") && !input.contains("contact")) return;
        const auto height=hash(QJsonDocument(terrain).toJson(QJsonDocument::Compact));
        if (height!=input["heightSource"]) throw std::invalid_argument("Mineral survey mismatch");
        owner=terrain["owner"].toString().toULongLong();
        independent = finish && !input.contains("key");
        if (finish) mineral={{"op","detritus"},{"recipe",terrain["recipe"]},{"terrain",terrain["terrain"]}};
        if (!terrain.contains("banks")) return;
        const auto currents=input["currents"].toArray();
        key=height+"/"+hash(QJsonDocument(currents).toJson(QJsonDocument::Compact));
        if (input["heightSource"]!=height || input["contact"]!=key || !input["currents"].isArray())
            throw std::invalid_argument("Channel mask differs from survey");
        const auto bound=patch::invoke(owner,{{"op","bindbanks"},{"key",key},{"recipe",terrain["recipe"]},
            {"terrain",terrain["terrain"]},{"banks",terrain["banks"]},{"currents",currents}});
        if (finish) mineral["key"]=key;
        if (bound["value"].toInt()==0) key.clear();
    }

    void apply(QJsonObject& request) const {
        request.remove("detritus");
        if ((key.isEmpty() && mineral.isEmpty()) || request.contains("surveyLevel")) return;
        QJsonArray up;
        for (auto name : {"cells","halo"}) {
            for (const auto& row : request.value(name).toArray()) {
                const auto cell=row.toArray();
                if (cell.size()!=7) throw std::invalid_argument("Incomplete channel measurement");
                up.append(QJsonArray{cell[0],cell[1],cell[2]});
            }
            if (!mineral.isEmpty() && name==std::string_view("cells")) {
                auto page=mineral;
                page["up"]=up;
                request["detritus"]=patch::invoke(owner,page)["samples"];
            }
        }
        // Independent mineral pages test the individual clast disk.
        // Habitat occupancy still needs the full cell and its halo.
        if (key.isEmpty() || independent) return;
        const auto radius=request.value("radiusM").toDouble();
        const auto result=patch::invoke(owner,{{"op","watermask"},{"key",key},{"up",up},
            {"pad",land::cube::plotsPerCell*radius/surface::terrainRadiusM*.75}});
        const auto mask=result["mask"].toArray();
        if (mask.size()!=up.size()) throw std::runtime_error("Incomplete channel mask");
        int index=0;
        for (auto name : {"cells","halo"}) {
            auto cells=request.value(name).toArray();
            bool changed=false;
            for (int i=0;i<cells.size();++i) {
                if (!mask[index++].toBool()) continue;
                auto row=cells[i].toArray();
                row[6]=1.;
                cells[i]=row;
                changed=true;
            }
            if (changed) request[name]=cells;
        }
    }
};
}
#endif

int surfaceWorker(const QString& resource) {
    QFile file(resource);
    if (!file.open(QIODevice::ReadOnly) || file.size()>16*1024*1024) return 2;
    try {
        const auto input=QJsonDocument::fromJson(file.readAll()).object();
        if (input["version"].toInt()!=1) return 2;
#ifdef BODIES_HAS_HEIGHT_SOURCE
        const ChannelMask mask(input);
#endif
        const auto checkTerrain = [&](QJsonObject& request) {
            if (request.value("heightSource") != input.value("heightSource") ||
                (input.contains("heightSource") && request.value("radiusM") != input.value("referenceRadiusM")))
                throw std::invalid_argument("Surface request does not match the terrain snapshot");
#ifdef BODIES_HAS_HEIGHT_SOURCE
            mask.apply(request);
#endif
        };
#ifndef BODIES_HAS_PATCH
        if (input.contains("groundProfile")) return 2;
#endif
        if (input.contains("frozen") || (input.contains("plateFragments") && !input.contains("key"))) {
            if (input.contains("groundProfile")) return 2;
            MineralRegions minerals(input);
            return serve([&](QJsonObject request){
                checkTerrain(request);
                if (request.contains("groundWindow") || request.contains("detail")) throw std::invalid_argument("No habitat ground profile");
                auto reply=minerals.resolve(request);
                if (request.contains("explain")) {
                    QString status="unavailable";
                    for (const auto value : input["catalogue"].toArray()) {
                        const auto row=value.toObject();
                        if (row["id"]==input["body"] &&
                            row["biosphere"].toObject()["value"].toString()=="sterile")
                            status="sterile";
                    }
                    if (request["explain"].toObject()["only"].toBool())
                        reply=QJsonObject{{"home",request["home"]}};
                    reply["explanation"]=QJsonObject{{"version",1},{"status",status}};
                }
                return reply;
            });
        }
#ifdef BODIES_HAS_PLACEMENT
        Habitat habitat(input);
        const Shapes shapes(habitat.pool,input);
        return serve([&](QJsonObject request){
            checkTerrain(request);
#ifdef LATENTVERSE_SAMPLE_AUDIT
            if (request["placementAudit"].toBool()) {
                graph::SampleAudit audit(*habitat.world);
                auto result=resolve(habitat,shapes,request);
                QJsonArray changed;
                auto describe=[](const graph::Observation& o,const std::string& unit,const std::string& revision) {
                    const auto& v=o.value;
                    QJsonObject row{{"status",graph::nameOf(o.status)},{"unit",QString::fromStdString(unit)},
                        {"revision",QString::fromStdString(revision)},{"validity",QString::fromStdString(o.validity)},
                        {"origin",int(v.origin)},{"note",QString::fromStdString(v.note)},{"source",QString::fromStdString(v.beside)}};
                    if (o.resolutionM) row["resolutionM"]=*o.resolutionM;
                    if (o.uncertainty) row["uncertainty"]=*o.uncertainty;
                    if (!v.is()) row["reason"]=QString::fromStdString(v.none);
                    else if (v.isText) row["value"]=QString::fromStdString(v.text);
                    else if (!v.list.empty()) {
                        QJsonArray list;
                        for (double n : v.list) list.append(n);
                        row["value"]=list;
                    } else row["value"]=v.number;
                    return row;
                };
                for (const auto& e : audit.examples) {
                    const auto& [x,y,z]=e.point.metres;
                    changed.append(QJsonObject{{"target",QString::fromStdString(e.id)},
                        {"provider",QString::fromStdString(e.provider)},{"frame",QString::fromStdString(e.point.frame)},
                        {"position",QJsonArray{x,y,z}},{"radiusM",e.point.radius},{"seconds",e.point.seconds},
                        {"before",describe(e.before,e.beforeUnit,e.beforeRevision)},
                        {"after",describe(e.after,e.afterUnit,e.afterRevision)}});
                }
                result["traversal"]=QJsonObject{{"evaluations",qint64(audit.evaluations)},
                    {"cacheHits",qint64(audit.cacheHits)},{"repeated",qint64(audit.repeated)},
                    {"changed",qint64(audit.changed)},{"untracked",qint64(audit.untracked)},{"examples",changed}};
                return result;
            }
#endif
            return resolve(habitat,shapes,request);
        });
#else
        return 2;
#endif
    } catch (const std::exception& e) {
        std::cerr << e.what() << '\n';
        return 2;
    }
}
}
