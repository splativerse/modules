#include "mineral_regions.h"
#if defined(BODIES_HAS_FINISH) || defined(BODIES_HAS_HEIGHT_SOURCE)
#include "../sample/patch.h"
#include <QCryptographicHash>
#include <QElapsedTimer>
#endif
#include "fragment_shape.h"
#include "ground.h"
#include "region_records.h"
#include "../sample/frames.h"
#include "../sample/cube_grid.h"
#include "../system/physics.h"
#include <substrate/placement.h>
#include <substrate/providers.h>
#include <QJsonDocument>
#include <algorithm>
#include <cmath>
#include <numbers>
#include <stdexcept>

namespace looks {
namespace {
constexpr int aspects = 3, depths = 4, variants = 2;
constexpr int cells = 8, pitch = 16;
using RGB = std::array<double,3>;

double scalar(const QJsonValue& v) {
    if (!v.isDouble() || !std::isfinite(v.toDouble())) throw std::runtime_error("Invalid solid surface measurement");
    return v.toDouble();
}

// Uniform scaling preserves the sampled ellipse area. Quantize the two
// remaining ratios rather than generating a mesh for each small stone.
double middle(int index, int count, double low, double high) {
    return std::lerp(low,high,(index+.5)/count);
}
int bucket(double value, int count, double low, double high) {
    return std::clamp(int(count*(value-low)/(high-low)),0,count-1);
}
QString modelName(bool icy, int aspect, int depth) {
    return QString("%1-%2-%3-").arg(icy ? "ice" : "mineral").arg(aspect).arg(depth);
}

void shape(MineralResources& out, const substrate::FragmentScenario& rules, bool icy,
           const FragmentReference& reference,
           const RGB& color, int a, int d, int variant) {
    const auto name = modelName(icy,a,d);
    const auto symbol = name+QString::number(variant);
    const auto tag = symbol.toStdString();
    const double aspect = middle(a,aspects,rules.minAspect,1.);
    const double major = rules.diameterM[0]/std::sqrt(aspect), minor = major*aspect;
    const double thick = minor*middle(d,depths,rules.minThicknessRatio,rules.maxThicknessRatio);
    // Uniform instance scaling preserves the minimum major-axis
    // clearance for all sampled footprints sharing this aspect bin.
    const double largestAspect = std::lerp(rules.minAspect,1.,double(a+1)/aspects);
    const double radiusLimit = .5*rules.diameterM[0]/std::sqrt(largestAspect);
    const auto resource = fragmentResource(reference,tag,{major,minor,thick},
                                           rules.burialFraction*thick,radiusLimit,color);
    out.files[symbol+".obj"] = QString::fromStdString(resource.obj);
    out.files[symbol+".mtl"] = QString::fromStdString(resource.mtl);
    out.bindings += QString("(obj-mesh %1 \"%1.obj\")\n").arg(symbol);
    out.declarations.append(QJsonObject{{"model",name},{"variant",variant},{"heightM",resource.heightM},
                                        {"trunkRadiusM",0.},{"flexible",false}});
}
} // namespace

struct MineralRegions::State {
    graph::Module module = frames::world();
    graph::Providers providers;
    std::unique_ptr<graph::Graph> world;
    substrate::FragmentScenario rules = substrate::exampleScenario();
    std::vector<frames::GroundDisk> reservations;
    std::string host, reality, revision;
    double seconds, radius, referenceRadius;
    bool frozen, icy = false, plates, surveyed, relief, profile;
    substrate::ShoreHost shore;
    std::optional<FragmentReference> reference;
    RGB color{};
    bool detritus = false;
    quint64 owner = 0;
    QString contact;

    substrate::SurfaceEstimate estimate(double x, double y, double z, double widthM,
                                        std::optional<double> grade = {}) {
        graph::Point point{host,{x*radius,y*radius,z*radius},seconds,widthM/2,1.,reality,revision};
        if (grade) return substrate::estimateAtGrade(*world,providers,std::move(point),*grade);
        graph::Sample query(*world,providers,std::move(point));
        return substrate::estimate(query,host);
    }

    QString finishError;
    State(const QJsonObject& input, bool finish)
        : host(input["body"].toString().toStdString()), revision(input["terrainRevision"].toString().toStdString()),
          seconds(scalar(input["seconds"])), radius(scalar(input["physicalRadiusM"])), frozen(input["frozen"].toBool()),
          plates(input["plateFragments"].toInt()==1), surveyed(input.contains("dryGrade")),
          relief(input.contains("reliefStencil") && (plates || surveyed)),
          profile(relief && input.contains("blockProfile")) {
        if (input.contains("populationRevision")) {
            if (input["populationRevision"]!=1 || !input.contains("heightSource"))
                throw std::runtime_error("Unknown mineral population revision");
            revision="1";
        }
        if (profile && input["blockProfile"]!=1) throw std::runtime_error("Unsupported block profile");
        if (relief && input["reliefStencil"]!=1) throw std::runtime_error("Unsupported relief stencil");
        if (surveyed && (input["dryGrade"]!=1 || frozen || plates))
            throw std::runtime_error("Unsupported dry grade revision or surface");
        if (input["version"].toInt()!=1 || host.empty() || revision.empty() ||
            (plates ? input.contains("frozen") : !input["frozen"].isBool()) || !(radius>0))
            throw std::runtime_error("Invalid solid surface resource");
        substrate::registerProviders(module,providers,frames::radialSite);
        substrate::registerFragmentPlacement(module,providers);
#ifdef BODIES_HAS_FINISH
        if (finish) {
            try { patch::registerFinish(module,providers,patch::finishProfile()); }
            catch (const std::exception& e) { finishError=QString::fromUtf8(e.what()); }
        }
#else
        (void)finish;
#endif
        auto source = graph::keeping(module,"surface snapshot");
        bool companions = false;
        for (const auto value : input["catalogue"].toArray()) {
            auto row = value.toObject();
            if (!row.contains("id")) continue;
            row.remove("neighborhood");
            companions |= row.contains("companion-candidates");
            source += QJsonDocument(row).toJson(QJsonDocument::Compact).toStdString()+"\n";
        }
        auto data = graph::fromLines(module,source);
        reality = std::to_string(data.seed);
        world = std::make_unique<graph::Graph>(module,data.seed,std::move(data.statements),data.kept);
        world->parts.insert("climate");
        if (companions) world->parts.insert("companions");
        auto* body = world->find(host);
        if (!body || !world->there(*body) || !(body->kind & (stars::Planet|stars::Moon)))
            throw std::runtime_error("Missing solid surface host");
        reservations=frames::groundDisks(*world,*body);
        // A legacy frozen surface and a partial plate coast use the
        // nominal chart. Dry and scaled ice surfaces use body metres.
        referenceRadius = plates || frozen ? surface::terrainRadiusM : std::round(radius);
        if (input.contains("referenceRadiusM")) {
            referenceRadius = scalar(input["referenceRadiusM"]);
            const bool survey = plates && input.contains("heightSource") &&
                                input["heightSource"]==input["terrainRevision"];
            if ((!frozen && !survey) || referenceRadius!=std::round(radius))
                throw std::runtime_error(frozen ? "Unconfirmed frozen surface projection" :
                                                "Unconfirmed signed surface projection");
        }
        const auto& size = world->get(*body,"radius");
        if (!size.is() || !(std::abs(size.number*stars::physics::earthRadius-radius)<radius*1e-5))
            throw std::runtime_error("Unconfirmed solid surface radius");
        rules.blockAreaSpread = .70;
        rules.diameterM[1] = .12;
        if (input.contains("chipSizeRevision")) {
            if (input["chipSizeRevision"]!=substrate::chipSizeRevision)
                throw std::runtime_error("Unsupported chip size revision");
            rules.chipSizing = substrate::chipSizeRevision;
        }
        if (input.contains("chipSupplyRevision")) {
            if (!plates || !rules.chipSizing || input["chipSupplyRevision"]!=substrate::chipSupplyRevision)
                throw std::runtime_error("Unsupported chip supply revision");
            rules.chipSupply = substrate::chipSupplyRevision;
        }
        if (plates) {
            shore = substrate::shoreHost(*world,*body);
            if (shore.status != graph::Status::Available) throw std::runtime_error(shore.reason);
            // Only the palette is prepared here. The shared shore rule
            // and contact samples decide which cells can use it.
            reference = FragmentReference{surface::relief::bodySeed(world->seed,host),false};
            detritus=input["groundSurvey"].toObject()["finish"]=="regolith-v1";
            if (detritus) {
                owner=input["groundSurvey"].toObject()["owner"].toString().toULongLong();
                contact=input["contact"].toString();
            }
            rules.revision = detritus ? "detritus-2" : "plates-1";
            return;
        }
        // A dry or fully frozen body has a uniform constituent. Check
        // support before publishing meshes, then sample local cover below.
        const auto site = estimate(0,0,1,0.);
        if (!site.phase.value.is() || site.phase.value.text!="solid" ||
            (frozen ? site.material.value.text!="water" :
             site.material.value.text!="mineral" && site.material.value.text!="ice"))
            throw std::runtime_error("No confirmed solid substrate for "+host+" "+site.phase.value.none);
        reference = fragmentReference(site);
        if (!reference) throw std::runtime_error("No fragment shape for confirmed solid substrate");
        icy = frozen || site.material.value.text=="ice";
        rules.revision = "visible-2";
    }
};

MineralRegions::MineralRegions(const QJsonObject& input, bool finish) : state(std::make_unique<State>(input,finish)) {
    const auto albedo = input["albedo"].toArray();
    if (albedo.size()!=3) throw std::runtime_error("Missing solid surface albedo");
    auto& color = state->color;
    for (int i=0; i<3; ++i) {
        color[i] = scalar(albedo[i]);
        if (color[i]<0 || color[i]>1) throw std::runtime_error("Invalid solid surface albedo");
    }
}

MineralResources MineralRegions::resources() const {
    MineralResources out;
    const auto& reference = state->reference.value();
    out.shapeEvidence = {{"provider","lithos"}, {"revision",2}, {"level",reference.level},
                         {"form",reference.frozenWater ? "freezing" : "fresh-fracture"},
                         {"assumptions",reference.assumptions()}};
    if (state->detritus) {
        out.shapeEvidence["form"]="local-debris";
        out.shapeEvidence["assumptions"]="Estimated granite and basalt parents. Two historical wear classes. Present wetness only affects contact.";
    }
    // Two parent and two wear classes fit 48 of 64 available prototypes.
    const int count=state->detritus ? 4 : state->plates ? 1 : variants;
    for (int a=0; a<aspects; ++a) for (int d=0; d<depths; ++d) for (int v=0; v<count; ++v) {
        auto form=reference;
        auto rules=state->rules;
        auto color=state->color;
        if (state->detritus) {
            form.transported=v>=2;
            form.basalt=v%2;
            rules.burialFraction=form.transported ? .40 : .23;
            color=form.basalt ? RGB{.064,.072,.086} : RGB{.31,.262,.213};
        }
        shape(out,rules,state->icy,form,color,a,d,v);
    }
    return out;
}

// Publication owns one tile. Region requests only replay placement and never bake.
void MineralRegions::deliverFinish(QString& scene, QJsonObject& files, QJsonObject& report) const {
    auto fallback = [&](const QString& reason) {
        report["groundFinish"]=QJsonObject{{"status","fallback"},{"reason",reason}};
    };
    if (!state->finishError.isEmpty()) return fallback(state->finishError);
#ifdef BODIES_HAS_FINISH
    if (state->icy) return fallback("Ice surface");
    try {
        graph::Sample sample(*state->world,state->providers,
            {state->host,{0,0,state->radius},state->seconds,0.,1.,state->reality,state->revision});
        const auto& value=sample.inspect(state->host,"lithos.granite").value;
        QJsonObject result;
        patch::describe(result,"lithos.granite",value);
        const auto observation=result["patch"].toObject();
        const auto offer=observation["offer"].toObject();
        if (offer["form"]!="pbr-tile/1" || offer["tile_m"]!=1)
            return fallback("No supported one metre tile");
        const int side=qEnvironmentVariable("SPLATIVERSE_MINERAL_SIDE","128").toInt();
        if (!offer["sides"].toArray().contains(side)) return fallback("Unsupported tile resolution");
        auto request=observation["inputs"].toObject();
        request["side"]=side;
        QElapsedTimer timer;
        timer.start();
        const auto answer=patch::invoke(observation["seed"].toString().toULongLong(),request);
        const auto maps=answer["maps"].toObject();
        if (answer["offer"]!=offer || answer["finish"]!=observation["finish"] || maps["side"]!=side)
            return fallback("Material delivery disagrees with observation");
        // ASCII Netpbm keeps the worker's text-only file envelope lossless.
        QJsonObject outputs;
        QCryptographicHash digest(QCryptographicHash::Sha256);
        const auto blendSeed=quint32(offer["seed"].toString().toULongLong());
        QString binding=QString("(material surface-tile (finish dielectric) (rgb 1 1 1) (roughness 1) (tile-blend %1)").arg(blendSeed);
        int raw=0, bytes=0;
        for (QString channel : {"albedo","normal","roughness","height","occlusion"}) {
            const bool rgb=channel=="albedo" || channel=="normal";
            const auto samples=maps[channel].toArray();
            if (samples.size()!=side*side*(rgb ? 3 : 1)) return fallback("Incomplete "+channel);
            raw+=samples.size();
            const QString file="surface-"+channel+(rgb ? ".ppm" : ".pgm");
            QByteArray text=rgb ? "P3\n" : "P2\n";
            text+=QByteArray::number(side)+" "+QByteArray::number(side)+"\n255\n";
            int line=0;
            for (const auto sample:samples) {
                text+=QByteArray::number(sample.toInt());
                text+=(++line%12==0 ? '\n' : ' ');
            }
            text+='\n';
            bytes+=text.size();
            digest.addData(text);
            outputs[file]=QString::fromLatin1(text);
            binding+=" ("+channel+"-map \""+file+"\")";
        }
        binding+=" (relief "+QString::number(offer["relief_m"].toDouble(),'g',15)+"))\n";
        const QString location="(scatter \"surface.scatter.json\")";
        if (scene.count(location)!=1) return fallback("Ambiguous material receiver");
        scene.replace(location,location+" (ground-finish surface-tile)");
        scene.prepend(binding);
        for (auto i=outputs.begin(); i!=outputs.end(); ++i) files.insert(i.key(),i.value());
        result["status"]="delivered";
        result["receiver"]="ground-finish-v1";
        result["effectiveRoughness"]=answer["value"];
        result["side"]=side;
        result["blendSeed"]=qint64(blendSeed);
        result["rawBytes"]=raw;
        result["textBytes"]=bytes;
        result["sha256"]=QString::fromLatin1(digest.result().toHex());
        result["produceAndEncodeMs"]=timer.nsecsElapsed()/1e6;
        report["groundFinish"]=result;
    } catch (const std::exception& e) {
        fallback(QString::fromUtf8(e.what()));
    }
#else
    (void)scene;
    (void)files;
    fallback("No patch provider in this build");
#endif
}

MineralRegions::~MineralRegions() = default;

QJsonObject MineralRegions::resolve(const QJsonObject& request) {
    RegionRecords records;
    QByteArray grid(2*cells*cells,'\0');
    append(request,records,grid);
    return records.reply(request["home"].toArray(),grid,0);
}

void MineralRegions::append(const QJsonObject& request, RegionRecords& records, QByteArray& grid,
                            const GroundOccupancy* occupied) {
    const auto home = request["home"].toArray(), samples = request["cells"].toArray();
    const int face = home.at(0).toInt(-1), x = home.at(1).toInt(-1), z = home.at(2).toInt(-1);
    const double displayed = scalar(request["radiusM"]);
    if (home.size()!=3 || face<0 || face>=6 || x<0 || x>=65536 || z<0 || z>=65536 || samples.size()!=cells*cells)
        throw std::runtime_error("Invalid solid region or missing samples");
    if (!(displayed>0) || displayed!=state->referenceRadius)
        throw std::runtime_error("Solid region does not match surface radius");

    // Keep physical dimensions on legacy frozen-sea displays. Convert
    // only the final horizontal offsets to nominal chart metres.
    const double widthM = pitch*displayed/surface::terrainRadiusM;
    const auto prefix = "cube/1/"+std::to_string(face)+"/"+std::to_string(x)+"/"+std::to_string(z)+"/";
    const bool coarse = request["woodyOnly"].toBool();
    const auto detritus=request["detritus"].toArray();
    if (state->detritus && detritus.size()!=samples.size())
        throw std::runtime_error("Missing mineral page on signed survey");
    const auto& rules = state->rules;
    const bool relief = state->relief && !state->icy && request.contains("reliefM");
    const auto stencil = request["reliefM"].toArray();
    if (relief && stencil.size()!=cells*cells) throw std::runtime_error("Incomplete relief survey");
    const bool profile = relief && state->profile && request.contains("profileM");
    const auto profiles = request["profileM"].toArray();
    if (profile && profiles.size()!=cells*cells) throw std::runtime_error("Incomplete bank profiles");
    const bool facts=request["facts"].toBool();
    quint8 block=0, chip=0;
    if (facts && !occupied)
        records.beginFacts("substrate.fragments/1/"+QString::fromStdString(rules.revision),
                           {"majorM","minorM","thicknessM","burialM"});
    bool labeled=false;
    std::array<std::optional<quint8>,8> lineage;
    for (int i=0; i<cells*cells; ++i) {
        const auto c = samples[i].toArray();
        if (c.size()!=7) throw std::runtime_error("Incomplete solid surface measurement");
        const double a = scalar(c[0]), b = scalar(c[1]), d = scalar(c[2]);
        // Frozen seas and legacy dry resources keep their original estimates.
        const double height = scalar(c[3]), sea = scalar(c[4]), grade = scalar(c[5]), wet = scalar(c[6]);
        if (!(std::abs(std::hypot(a,b,d)-1.)<1e-5) || !(height+displayed>0) ||
            !std::isfinite(height-sea) || grade<0 || wet<0 || wet>1)
            throw std::runtime_error("Invalid solid surface measurement");
        substrate::Cell cell{prefix+std::to_string(i),widthM};
        if (relief) {
            const auto edges = stencil[i].toArray();
            if (edges.size()!=4) throw std::runtime_error("Expected four terrain edge heights");
            cell.relief = {height,{scalar(edges[0]),scalar(edges[1]),scalar(edges[2]),scalar(edges[3])}};
        }
        if (profile) {
            const auto values = profiles[i].toArray();
            if (values.size()!=12) throw std::runtime_error("Expected twelve intermediate heights");
            auto& taps = cell.relief->profileM.emplace();
            for (int j=0;j<12;++j) taps[j/3][j%3]=scalar(values[j]);
        }
        std::optional<substrate::SurfaceEstimate> sample;
        if (state->plates) {
            const auto seed = surface::relief::bodySeed(state->world->seed,state->host);
            constexpr double degree = 180./std::numbers::pi;
            const auto here = substrate::site(degree*std::atan2(b,std::hypot(a,d)),degree*std::atan2(a,d),displayed,seed);
            graph::Point point{state->host,{a*displayed,b*displayed,d*displayed},state->seconds,
                               widthM/2,widthM,state->reality,state->revision};
            sample = substrate::exposedMineral(state->shore,point,here,{height,sea,grade,wet,
                occupied ? occupied->fines[i] : 0.,occupied ? occupied->mat[i] : 0.});
            if (!sample) continue;
        } else sample = state->estimate(a,b,d,widthM,state->surveyed ? std::optional{grade} : std::nullopt);
        auto local=rules;
        double basalt=0., wear=0.;
        bool nearChannel=false;
        if (state->detritus) {
            const auto row=detritus.at(i).toArray();
            if (row.size()!=8) throw std::runtime_error("Invalid grain sample");
            basalt=scalar(row[0]);
            const double chips=scalar(row[1]), fines=scalar(row[2]);
            wear=scalar(row[3]);
            local.diameterM[0]=scalar(row[4]);
            local.diameterM[1]=scalar(row[5]);
            local.burialFraction=scalar(row[6]);
            nearChannel=scalar(row[7])!=0.;
            auto& area=sample->cover.value.list;
            // A deposit with no exposed parent can round one ulp
            // above unity. Keep the downstream area validation strict.
            const double exposed=std::max(0.,1.-chips-fines);
            const double broken=chips*(.15+.35*(1.-wear));
            area={.8*exposed,.2*exposed,broken,chips-broken,fines};
            sample->cover.validity="Estimated dry regolith fractions from the signed survey.";
        }
        const auto& site = *sample;
        const auto limits = state->plates ? substrate::Limits{2,coarse ? 0 : 8,0}
                                          : substrate::Limits{6,coarse ? 0 : 18,0};
        const auto scoped = substrate::bindCell(state->providers,cell,site,local,limits);
        graph::Sample query(*state->world,scoped,site.point);
        const auto placement = substrate::placedFragments(query);
        const auto& patch = *placement;
        if (patch.support!=(state->frozen ? substrate::Support::FrozenSea : substrate::Support::Ground))
            throw std::runtime_error("Solid support does not match the substrate estimate");
        // These hosts have one confirmed constituent and phase throughout.
        if (facts && !labeled && !state->detritus) {
            QJsonObject label{{"material",QString::fromStdString(site.material.value.text)},
                              {"phase",QString::fromStdString(site.phase.value.text)},{"layer","block"}};
            if (relief) label["placement"]="relief-1";
            if (profile) label["sizeModel"]="bank-1";
            block=records.label(label);
            label.remove("sizeModel");
            label.remove("placement");
            label["layer"]="chip";
            if (relief && rules.chipSupply) label["placement"]="chip-supply-1";
            chip=records.label(label);
            labeled=true;
        }
        // Mixed surfaces keep the soil and organic fractions.
        if (!occupied) {
            grid[2*i] = char(std::lround(255*patch.residualCover->at(4)));
            // Green holds the diameter in tenths of a millimetre.
            grid[2*i+1] = char(std::clamp(std::lround(rules.diameterM[2]*10000),1L,255L));
        }
        for (const auto& f : patch.fragments) {
            const auto [major,minor,thickness] = f.axesM;
            const int aspect = bucket(minor/major,aspects,rules.minAspect,1.);
            const int depth = bucket(thickness/minor,depths,rules.minThicknessRatio,rules.maxThicknessRatio);
            const auto name = modelName(state->icy,aspect,depth);
            const int variant = state->detritus ?
                2*(wear>.4)+(double(graph::mixed(graph::keyed(1,f.id))>>11)*0x1p-53<basalt) :
                state->plates ? 0 : graph::keyed(1,f.id)%variants;
            const double scale = std::sqrt(major*minor)/rules.diameterM[0];
            const double east = pitch*(i%cells+.5+f.eastM/widthM);
            const double south = pitch*(i/cells+.5+f.northM/widthM);
            if (state->plates || !state->reservations.empty()) {
                // Include the quantized mesh if it grew wider than its
                // sampled footprint. One cell owns the whole fragment.
                const double modelMajor = scale*rules.diameterM[0]/std::sqrt(middle(aspect,aspects,rules.minAspect,1.));
                const double radius = .5*std::max(major,modelMajor);
                if (nearChannel && !occupied) {
#ifdef BODIES_HAS_HEIGHT_SOURCE
                    const auto p=land::cube::onSphere(face,x*cells*pitch+east,z*cells*pitch+south,1.);
                    const QJsonArray up{QJsonArray{p[0],p[1],p[2]}};
                    const auto mask=::patch::invoke(state->owner,{{"op","watermask"},{"key",state->contact},
                        {"up",up},{"pad",radius}})["mask"].toArray();
                    if (mask.size()!=1 || !mask.first().isBool()) throw std::runtime_error("Missing fragment contact");
                    if (mask.first().toBool()) continue;
#else
                    throw std::runtime_error("Missing channel provider");
#endif
                }
                if (!state->reservations.empty() && frames::reserved(state->reservations,
                    land::cube::onSphere(face,x*cells*pitch+east,z*cells*pitch+south,displayed),displayed,radius)) continue;
                if (state->plates && std::max(std::abs(f.eastM),std::abs(f.northM))+radius>widthM/2) continue;
                if (occupied && std::any_of(occupied->roots[i].begin(),occupied->roots[i].end(),
                    [&](const auto& stem) {
                        const double dx=stem.x-east, dz=stem.z-south, gap=stem.radius+radius*pitch/widthM;
                        return dx*dx+dz*dz<gap*gap;
                    })) continue;
            }
            const bool isChip=f.layer==substrate::Layer::Chip;
            if (facts && state->detritus) {
                auto& entry=lineage[2*variant+isChip];
                if (!entry) entry=records.label({
                    {"material",QString::fromStdString(site.material.value.text)},
                    {"phase",QString::fromStdString(site.phase.value.text)},
                    {"layer",isChip ? "chip" : "block"},
                    {"estimatedParent",variant%2 ? "basalt" : "granite"},
                    {"wear",variant>=2 ? "transported" : "angular"}});
                (isChip ? chip : block)=*entry;
            }
            records.append(f.id,name,variant,east,south,scale,f.turnDeg,isChip);
            if (facts && occupied) records.describe(isChip ? chip : block,{thickness-f.burialM});
            else if (facts) records.describe(isChip ? chip : block,{major,minor,thickness,f.burialM});
        }
    }
}
} // namespace looks
