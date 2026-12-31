#include <plantae/morphology.h>
#include <algorithm>
#include <cmath>
#include <iostream>
#include <set>
#include <stdexcept>

using namespace plantae;
#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

static void checkMesh(const Geometry& g, double height) {
    const bool tree=g.trunkRadiusM>0;
    CHECK(g.colors.size()==2 && g.materials.size()==g.triangles.size());
    CHECK(!g.triangles.empty() && g.triangles.size()<=(tree ? 4000 : 2000));
    double radius = 0, top = 0;
    for (auto p : g.vertices) {
        CHECK(std::isfinite(p[0]) && std::isfinite(p[1]) && std::isfinite(p[2]));
        CHECK(p[1]>=(tree ? -.023*height : -.016));
        top = std::max(top,double(p[1]));
        radius = std::max(radius,std::hypot(double(p[0]),double(p[2])));
    }
    CHECK(g.radiusM==radius && radius>0 && radius<(tree ? height : 1.5));
    CHECK(g.heightM==top && std::abs(top-height)<1e-6);
    for (auto c : g.colors) for (auto value : c) CHECK(value>0 && value<=1);
    for (auto m : g.materials) CHECK(m<g.colors.size());
    CHECK(std::count(g.materials.begin(),g.materials.end(),1)>=8);
    for (const auto& tri : g.triangles) {
        const auto& a = g.vertices.at(tri[0]);
        const auto& b = g.vertices.at(tri[1]);
        const auto& c = g.vertices.at(tri[2]);
        double area2 = 0;
        for (int i=0; i<3; ++i) {
            const int j = (i+1)%3;
            const double cross = (b[i]-a[i])*(c[j]-a[j]) - (b[j]-a[j])*(c[i]-a[i]);
            area2 += cross*cross;
        }
        CHECK(area2>0);
    }
}

int main() try {
    bool refused = false;
    try { tuftGeometry("",false,false); } catch (const std::invalid_argument&) { refused = true; }
    CHECK(refused);
    CHECK(morphologyRevision==2);
    CHECK(fieldRevision==2);
    std::set<std::string> observed;
    for (auto form : {Form::Pole,Form::Compact,Form::Branching}) {
        for (int i=0;i<128;++i) {
            const auto id="foliage-"+std::to_string(i);
            if (observed.insert(foliageName(id,form)).second)
                checkMesh(woodyGeometry(id,form,0),12.);
        }
    }
    CHECK(observed.size()==18 && !observed.count("Automatic"));
    const auto pool=botanist::Pool::generate("habitat","1",42);
    for (const auto& line : pool.lineages) {
        const auto options=prototypesOf(line);
        if (line.form==Form::Tuft) { CHECK(options.size()==4); continue; }

        CHECK(options.size()==3);
        for (const auto& p : options) {
            const auto g=p.generate(p.lineageId,p.variant);
            checkMesh(g,p.variant ? 26. : 12.);
            CHECK(!p.flexible && g.trunkRadiusM>0 && g.trunkRadiusM<g.radiusM);
            CHECK(g.translucency.size()==g.colors.size() && !g.translucency[0] && g.translucency[1]>0);
            CHECK(g.vertices==p.generate(p.lineageId,p.variant).vertices);
            CHECK(g.vertices!=p.generate(p.lineageId+"b",p.variant).vertices);
        }
        CHECK(options[1].generate(line.id,1).vertices!=options[2].generate(line.id,2).vertices);
        for (double height : {.20,9.,25.,52.}) {
            Entity root{"a",line.id,{},line.form,line.stratum,0,0,0,height,false};
            const auto p=prototypeOf(root).value();
            root.turnDeg=120;
            root.eastM+=1e6;
            CHECK(prototypeOf(root)->variant==p.variant);
            const auto g=p.generate(line.id,p.variant);
            CHECK(height/g.heightM>=.01 && height/g.heightM<=2.);
        }
    }
    for (int k=0; k<16; ++k) {
        const auto id = "habitat/"+std::to_string(k);
        const auto shortGrass = tuftGeometry(id,false,false);
        const auto tallGrass = tuftGeometry(id,false,true);
        for (bool tall : {false,true}) {
            const auto& sparse = tall ? tallGrass : shortGrass;
            const auto dense = tuftGeometry(id,true,tall);
            checkMesh(sparse,tall ? .8 : .34);
            checkMesh(dense,tall ? .8 : .34);
            CHECK(dense.vertices.size()>sparse.vertices.size());
            const auto other = tuftGeometry(id+"b",true,tall);
            CHECK(dense.vertices!=other.vertices);
            const auto again = tuftGeometry(id,true,tall);
            CHECK(dense.vertices==again.vertices && dense.triangles==again.triangles);
            CHECK(dense.colors==again.colors && dense.materials==again.materials);
        }
    }
    return 0;
} catch (const std::exception& e) {
    std::cerr << e.what() << '\n';
    return 1;
}
