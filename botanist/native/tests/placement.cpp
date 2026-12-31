#include <botanist/placement.h>
#include <algorithm>
#include <cmath>
#include <iostream>
#include <limits>
#include <numbers>
#include <set>
#include <stdexcept>

using namespace botanist;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

static bool same(const Placement& a, const Placement& b) {
    return a.id==b.id && a.turnDeg==b.turnDeg && a.eastM==b.eastM && a.northM==b.northM;
}

static void checkRootContact() {
    CHECK(rootContactRevision==1 && stemGapM==.10);
    CHECK(excludedRoots({}).empty());
    const auto ground = Stratum::Ground;
    std::vector<RootContact> pair{{"a",ground,0,0},{"h",Stratum::Canopy,.10,0}};
    const std::vector<bool> both{false,false}, canopyWins{true,false};
    CHECK(excludedRoots(pair)==both);
    pair[1].eastM = std::nextafter(.10,0.);
    CHECK(excludedRoots(pair)==canopyWins);
    pair[1].eastM = .08;
    pair[1].northM = .08;
    CHECK(excludedRoots(pair)==both);
    pair[1].eastM = .05;
    CHECK(excludedRoots(pair)==canopyWins);
    pair[1] = pair[0];
    CHECK(excludedRoots(pair)==both);

    // Revision 1 ranks a ahead of e ahead of c. The loss of e to a must
    // leave c excluded, even though a and c are outside each other's reach.
    std::vector<RootContact> chain{{"a",ground,-.08,0},{"e",ground,0,0},{"c",ground,.08,0}};
    std::vector<bool> losses{false,true,true};
    CHECK(excludedRoots(chain)==losses);
    CHECK(excludedRoots(std::span(chain).last(2))==std::vector<bool>({false,true}));
    std::reverse(chain.begin(),chain.end());
    std::reverse(losses.begin(),losses.end());
    CHECK(excludedRoots(chain)==losses);
    for (auto& r : chain) {
        r.northM = r.eastM;
        r.eastM = 0;
    }
    CHECK(excludedRoots(chain)==losses);

    auto invalid = [](RootContact r) {
        try { excludedRoots(std::span(&r,1)); }
        catch (const std::invalid_argument&) { return true; }
        return false;
    };
    CHECK(invalid({"",ground,0,0}));
    CHECK(invalid({"a",ground,std::numeric_limits<double>::quiet_NaN(),0}));
    CHECK(invalid({"a",ground,0,std::numeric_limits<double>::infinity()}));
}

int main() try {
    checkRootContact();
    CHECK(basalContactRevision==1);
    CHECK(basalRadiusM(Form::Tuft,.03)==.04 && basalRadiusM(Form::Tuft,1.)==.04);
    CHECK(std::abs(basalRadiusM(Form::Pole,10.)-.142)<1e-12);
    CHECK(std::abs(basalRadiusM(Form::Compact,20.)-.5112)<1e-12);
    CHECK(std::abs(basalRadiusM(Form::Branching,10.)-.1704)<1e-12);
    for (double height : {0.,-1.,std::numeric_limits<double>::quiet_NaN()}) {
        try { basalRadiusM(Form::Tuft,height); CHECK(false); }
        catch (const std::invalid_argument&) {}
    }
    GrowthReport g{4.,{
        {"garden/a",Form::Pole,Stratum::Canopy,.35,10.,.4,{}},
        {"garden/b",Form::Compact,Stratum::Canopy,.35,3.,.6,{}},
        {"garden/c",Form::Tuft,Stratum::Ground,.2,.08,.03,{}},
        {"garden/d",Form::Tuft,Stratum::Ground,.3,.4,.12,{}}
    },{},{}};
    const std::string cell = "garden/16/4/-5";
    const auto roots = place(g,cell,16,6,13);
    CHECK(roots.size()==19);
    CanopyDemand dense, openDemand, limited;
    const auto fullStand = place(g,cell,16,12,13,habitatPlacementRevision,&dense);
    CHECK(dense.limit>=8 && dense.limit<=9 && dense.admitted==dense.limit && dense.expected>12);
    auto opening = g;
    opening.shapes[0].fraction = opening.shapes[1].fraction = .025;
    place(opening,cell,16,12,13,habitatPlacementRevision,&openDemand);
    CHECK(openDemand.limit<=1 && openDemand.expected>1 && openDemand.admitted<=openDemand.limit);
    const auto subset = place(g,cell,16,3,0,habitatPlacementRevision,&limited);
    CHECK(limited.cover==dense.cover && limited.limit==3 && limited.admitted==3);
    for (const auto& r : subset)
        CHECK(std::any_of(fullStand.begin(),fullStand.end(),[&](const auto& e){ return same(r,e); }));
    for (const auto& r : roots)
        CHECK(std::any_of(fullStand.begin(),fullStand.end(),[&](const auto& e){ return same(r,e); }));
    std::set<std::string> ids;
    for (const auto& r : roots) {
        CHECK(r.shape<g.shapes.size() && ids.insert(r.id).second);
        CHECK(r.eastM>=-8 && r.eastM<8 && r.northM>=-8 && r.northM<8);
        CHECK(r.turnDeg>=0 && r.turnDeg<360);
        for (const auto& other : roots) if (other.id!=r.id)
            CHECK(std::hypot(other.eastM-r.eastM,other.northM-r.northM)>=.1);
    }
    for (const auto& r : place(g,"garden/16/5/-5",16,6,13)) CHECK(!ids.contains(r.id));

    // One broad crown and 100 narrow ones have equal projected cover.
    // Under a six-stem budget the broad root should survive in nearly
    // every cell. A rare broad lineage still needs to pass its own draw.
    CHECK(placementRevision==3);
    auto grove = g;
    grove.shapes[0].crownRadiusM = .4;
    grove.shapes[1].crownRadiusM = 4.;
    grove.shapes[0].fraction = grove.shapes[1].fraction = std::numbers::pi*16/256;
    auto broad = [&](double share) {
        auto patch = grove;
        patch.shapes[1].fraction *= share;
        int total = 0;
        for (int i=0;i<256;++i) {
            const auto plot = "garden/stand/"+std::to_string(i);
            const auto trees = place(patch,plot,16,6,0);
            const auto both = place(patch,plot,16,6,128);
            CHECK(trees.size()==6);
            size_t k = 0;
            for (const auto& r : both) if (r.shape<2) {
                CHECK(same(trees.at(k++),r));
                total += r.shape==1;
            }
            CHECK(k==trees.size());
        }
        return total;
    };
    CHECK(broad(1.)>245);
    const auto rare = broad(.25);
    CHECK(rare>40 && rare<90);
    auto reversed = g;
    std::reverse(reversed.shapes.begin(),reversed.shapes.end());
    const auto shuffled = place(reversed,cell,16,6,13);
    CHECK(shuffled.size()==roots.size());
    for (size_t i=0; i<roots.size(); ++i) {
        CHECK(same(roots[i],shuffled[i]));
        CHECK(g.shapes.at(roots[i].shape).lineageId==reversed.shapes.at(shuffled[i].shape).lineageId);
    }
    for (auto& s : reversed.shapes) s.lineageId = "other/" + s.lineageId;
    for (const auto& r : place(reversed,cell,16,6,13)) CHECK(!ids.contains(r.id));

    // Dense cells force exclusions between layers. Each cap must return
    // the same prefix even if the other layer is completely hidden.
    for (const double width : {16.,1.}) {
        auto mix = g;
        if (width==1.) {
            mix.shapes[0].heightM = .1;
            mix.shapes[0].crownRadiusM = .0055;
        }
        const auto all = place(mix,cell,width,256,256);
        if (width==1.) CHECK(all.size()>6 && all.size()<256);
        for (const auto& r : all) for (const auto& other : all) if (other.id!=r.id)
            CHECK(std::hypot(other.eastM-r.eastM,other.northM-r.northM)>=.1);
        for (int trees : {0,2,6}) for (int herbs : {0,4,13}) {
            const auto subset = place(mix,cell,width,trees,herbs);
            size_t i=0;
            int canopy=0, ground=0;
            for (const auto& r : all) {
                const bool tree = mix.shapes.at(r.shape).stratum==Stratum::Canopy;
                if (tree ? canopy++>=trees : ground++>=herbs) continue;
                CHECK(same(subset.at(i),r));
                ++i;
            }
            CHECK(subset.size()==i);
        }
    }

    GrowthReport single{1.,{{"garden/a",Form::Pole,Stratum::Canopy,std::numbers::pi/256.,10.,1.,{}}},{},{}};
    CHECK(place(single,cell,16,20,20).size()==1);
    const auto mature = place(single,cell,16,20,20);
    single.shapes[0].meanAreaRatio = .72;
    double area = 0;
    for (int i=0; i<1024; ++i)
        area += .72 * place(single,"mixed/"+std::to_string(i),16,20,20).size();
    CHECK(std::abs(area/1024-1)<.04);
    CHECK(same(mature.front(),place(single,cell,16,20,20).front()));
    CHECK(place(single,cell,16,20,20,2).size()==1);
    single.shapes[0].meanAreaRatio = 1.;
    single.shapes[0].crownRadiusM = 2.;
    // Four times the crown area gives a quarter of a trial per cell.
    int count=0;
    for (int i=0;i<121;++i) count += place(single,"test/"+std::to_string(i),16,20,20).size();
    CHECK(count>15 && count<45);
    single.shapes[0] = g.shapes[2];
    single.shapes[0].fraction = std::numbers::pi*.25*.25/256.;
    CHECK(place(single,cell,16,0,13).size()==1); // a proxy clump
    CHECK(place(g,cell,1e6,100000,100000).size()==512);
    CHECK(place({0.,{},{},{}},cell,16,6,13).empty());
    auto rejects = [&](const GrowthReport& bad) {
        try { place(bad,cell,16,6,13); }
        catch (const std::invalid_argument&) { return true; }
        return false;
    };
    CHECK(rejects({graph::Observation::absent(graph::Status::Missing,"contact"),{},{},{}}));
    CHECK(rejects({1.,{},{},{}}));
    g.shapes[0].lineageId = g.shapes[1].lineageId;
    CHECK(rejects(g));
    std::vector<Stem> stems{{"tree",0,0,0,0}};
    for (int i=-4; i<=4; ++i)
        stems.push_back({"source-"+std::to_string(i),i+.25,.05,.4,.2});
    const auto shoots = spread(stems,10,128);
    CHECK(shoots.size()>5);
    auto rotated = stems;
    for (auto& stem : rotated) {
        const auto x = stem.eastM;
        stem.eastM = -stem.northM;
        stem.northM = x;
        stem.quarterTurns = 1;
    }
    const auto across = spread(rotated,10,128);
    CHECK(across.size()==shoots.size());
    for (size_t i=0; i<shoots.size(); ++i) {
        CHECK(across[i].id==shoots[i].id && across[i].parent==shoots[i].parent);
        CHECK(across[i].eastM==-shoots[i].northM && across[i].northM==shoots[i].eastM);
        // A fused 360 * draw + 90 can round differently from rotating a stored angle.
        const double expected = std::fmod(shoots[i].turnDeg+90.,360.);
        CHECK(across[i].turnDeg>=0 && across[i].turnDeg<360);
        CHECK(std::abs(across[i].turnDeg-expected)<=2*360*std::numeric_limits<double>::epsilon());
    }
    rotated[0].quarterTurns = 4;
    try { spread(rotated,10,128); CHECK(false); }
    catch (const std::invalid_argument&) {}
    const auto few = spread(stems,10,5);
    std::reverse(stems.begin(),stems.end());
    const auto again = spread(stems,10,128);
    CHECK(again.size()==shoots.size());
    for (std::size_t i=0;i<shoots.size();++i) {
        const auto& s = shoots[i];
        CHECK(s.id==again[i].id && s.eastM==again[i].eastM && s.northM==again[i].northM);
        CHECK(s.parent+again[i].parent==stems.size()-1 && s.parent!=0);
        CHECK(s.heightM>0 && s.heightM<.4 && std::abs(s.eastM)<=5 && std::abs(s.northM)<=5);
        if (i<5) CHECK(few.at(i).id==s.id);
        for (const auto& p:stems) CHECK(std::hypot(p.eastM-s.eastM,p.northM-s.northM)>=.18);
        for (std::size_t j=0;j<i;++j) CHECK(std::hypot(shoots[j].eastM-s.eastM,shoots[j].northM-s.northM)>=.18);
    }
    int sparse = 0, lush = 0;
    for (const auto& shoot : shoots) {
        const auto a = stand(shoot,"coast",.4,.05), b = stand(shoot,"coast",.4,.85);
        CHECK(a.heightM == b.heightM && a.heightM >= shoot.heightM && b.heightM <= .4);
        CHECK(!a.dense || b.dense);
        CHECK(stand(shoot,"coast",.8,.85).heightM > b.heightM);
        auto peer = shoot;
        peer.eastM += 1e-6;
        CHECK(std::abs(stand(peer,"coast",.4,.05).heightM-a.heightM)<1e-5);
        sparse += a.dense;
        lush += b.dense;
    }
    CHECK(lush > sparse);
    auto distant = shoots.front();
    distant.eastM = 1e9;
    distant.northM = -1e9;
    const auto edge = stand(distant,"wide",.4,.5);
    distant.eastM -= 1e-5;
    CHECK(std::abs(stand(distant,"wide",.4,.5).heightM-edge.heightM)<1e-4);
    distant.northM -= 1.;
    try { stand(distant,"wide",.4,.5); CHECK(false); }
    catch (const std::invalid_argument&) {}
    // One threshold per candidate in either generation. No traversal
    // order, budget or parent position enters this decision.
    CHECK(tuftEstablishmentRevision == 1);
    CHECK(!establishTuft(.28,"growth-1-42") && establishTuft(.29,"growth-1-42"));
    CHECK(!establishTuft(.48,"shoot-1-42") && establishTuft(.49,"shoot-1-42"));
    auto checkTuft = [](const std::string& id) {
        CHECK(!establishTuft(0,id) && !establishTuft(.18,id));
        CHECK(establishTuft(.5,id) && establishTuft(1,id));
        const bool mid = establishTuft(.34,id);
        const auto test = tuftDecision(.34,id);
        CHECK(test.passes()==mid && std::abs(test.probability-.5)<1e-12);
        CHECK(test.draw==tuftDecision(0.,id).draw && test.draw==tuftDecision(1.,id).draw);
        CHECK(tuftDecision(0.,id).probability==0 && tuftDecision(1.,id).probability==1);
        CHECK(!establishTuft(.26,id) || mid);
        CHECK(!mid || establishTuft(.42,id));
        CHECK(establishTuft(.34,id) == mid);
    };
    for (const auto& r : roots) if (g.shapes[r.shape].form == Form::Tuft) checkTuft(r.id);
    for (const auto& s : shoots) checkTuft(s.id);
    auto invalidTuft = [](double fraction, const std::string& id) {
        try { establishTuft(fraction,id); }
        catch (const std::invalid_argument&) { return true; }
        return false;
    };
    CHECK(invalidTuft(-.01,"a") && invalidTuft(1.01,"a") && invalidTuft(.5,""));
    CHECK(invalidTuft(std::numeric_limits<double>::quiet_NaN(),"a"));
    CHECK(invalidTuft(std::numeric_limits<double>::infinity(),"a"));
    for (auto& s:stems) s.fraction=0;
    CHECK(spread(stems,10,100).empty());
    return 0;
} catch (const std::exception& e) {
    std::cerr << e.what() << '\n';
    return 1;
}
