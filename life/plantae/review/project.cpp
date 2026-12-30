// Orthographic depth and lighting control for Plantae. Emits linear, transparent RGBA.
#include <life/plantae_optics.h>
#include "vector.h"
#include <algorithm>
#include <array>
#include <string>
#include <vector>
#include <cmath>
#include <cstdio>
#include <numbers>
#include <stdexcept>

using namespace life::plantae;
using namespace life::plantae::detail;
constexpr int side = 512;
constexpr double height = .8;
using Color = std::array<float,3>;
using Pixel = std::array<float,4>;
double dot(Vec3 a, Vec3 b) { return a.x*b.x + a.y*b.y + a.z*b.z; }
Vec3 vector(Color v) { return {v[0],v[1],v[2]}; }
Vec3 normalized(Vec3 a) {
    const double n = std::sqrt(dot(a,a));
    if (!(n > 1e-12)) throw std::runtime_error("Invalid normal");
    return a*(1/n);
}

struct Image {
    std::vector<Pixel> rgba = std::vector<Pixel>(side*side);
    std::vector<double> depth = std::vector<double>(side*side,-1e20);
    Vec3 right, up, toward;
    Image(double yaw,double elevation) {
        right = {std::cos(yaw),0,-std::sin(yaw)};
        toward = {std::sin(yaw)*std::cos(elevation),std::sin(elevation),std::cos(yaw)*std::cos(elevation)};
        up = cross(toward,right);
    }
    Vec3 project(Vec3 v) const {
        return Vec3{dot(right,v),-dot(up,v),dot(toward,v)} * (384./height);
    }
    void patch(Vec3 centre, Vec3 along, Vec3 across, Color color, Vec3 n0, Vec3 n1, bool ellipse) {
        const auto a=project(centre-Vec3{0,height/2,0})+Vec3{255.5,255.5,0};
        const auto b=project(along), c=project(across);
        const double det=b.x*c.y-b.y*c.x;
        if (std::abs(det)<1e-9) return;
        const double dx=std::abs(b.x)+std::abs(c.x), dy=std::abs(b.y)+std::abs(c.y);
        if (a.x-dx<0 || a.y-dy<0 || a.x+dx>=side || a.y+dy>=side)
            throw std::runtime_error("Enlarge reference image");
        const auto sun=normalized({-.45,.76,.48});
        for (int y=int(a.y-dy);y<=a.y+dy;++y) for (int x=int(a.x-dx);x<=a.x+dx;++x) {
            double u=((x-a.x)*c.y-(y-a.y)*c.x)/det;
            double v=((y-a.y)*b.x-(x-a.x)*b.y)/det;
            if (ellipse ? u*u+v*v>1 : u<0 || v<0 || u+v>1) continue;
            const double z=a.z+b.z*u+c.z*v;
            int p=y*side+x;
            if (z<=depth[p]) continue;
            depth[p]=z;
            const Vec3 n=ellipse ? normalized(n0*(1-u)+n1*(1+u)) : n0;
            const double gain=.26+.86*std::abs(dot(n,sun));
            for (int i=0;i<3;++i) rgba[p][i]=float(gain*color[i]);
            rgba[p][3]=1;
        }
    }
    void triangle(const FloweringHerb& herb,unsigned i) {
        const auto& g=herb.geometry;
        const auto t=g.triangles.at(i);
        const auto a=vector(g.vertices.at(t[0])), b=vector(g.vertices.at(t[1])), c=vector(g.vertices.at(t[2]));
        const auto n=vector(herb.normals.at(i));
        patch(a,b-a,c-a,g.colors.at(g.materials.at(i)),n,n,false);
    }
    void write() const {
        if (std::fwrite(rgba.data(),sizeof(Pixel),rgba.size(),stdout)!=rgba.size()) throw std::runtime_error("Output error");
    }
};

int main(int argc,char** argv) try {
    if (argc!=5) return 2;
    const bool overlap=std::string(argv[4])=="overlap";
    auto herb=floweringHerb(argv[1],height);
    double az=std::stod(argv[2])*std::numbers::pi/180, el=std::stod(argv[3])*std::numbers::pi/180;
    Image full(az,el);
    for (unsigned i=0;i<herb.geometry.triangles.size();++i) full.triangle(herb,i);
    full.write();
    for (unsigned pieces : {1,2,3}) {
        auto s=summarizeRibbons(herb,pieces);
        std::fprintf(stderr,"%zu %zu %zu\n",herb.geometry.triangles.size(),s.fallbackTriangles.size(),s.elements.size());
        Image base(az,el);
        for (auto i : s.fallbackTriangles) base.triangle(herb,i);
        for (bool gradient : {false,true}) {
            auto image=base;
            for (std::size_t j=0; j<s.elements.size(); ++j) {
                const auto& p=s.elements[j];
                // Expand only internal ends by 1/4 of one interval. This
                // varies opaque support, never the plant's physical area.
                const double left=overlap && j%pieces ? .25 : 0.;
                const double right=overlap && j%pieces+1<pieces ? .25 : 0.;
                auto n=normalized(p.normalStart+p.normalEnd);
                image.patch(p.centre+p.along*(right-left),p.along*(1+left+right),p.across,
                            herb.geometry.colors.at(p.material),
                            gradient ? p.normalStart : n,gradient ? p.normalEnd : n,true);
            }
            image.write();
        }
    }
}
catch (const std::exception& e) {
    std::fprintf(stderr,"%s\n",e.what());
    return 1;
}
