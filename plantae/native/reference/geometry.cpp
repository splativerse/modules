#include <plantae/plantae_geometry.h>
#include "architecture.h"
#include "vector.h"
#include <algorithm>
#include <initializer_list>
#include <numbers>
#include <stdexcept>
#include <utility>

namespace plantae {
namespace {
using namespace detail;
using std::numbers::pi;
using Index = std::uint32_t;
using Triple = std::array<float,3>;

constexpr Vec3 up{0,1,0}, right{1,0,0};
double dot(Vec3 a, Vec3 b) { return a.x*b.x + a.y*b.y + a.z*b.z; }
Vec3 unit(Vec3 v) {
    const auto length = std::sqrt(dot(v,v));
    if (!(length > 0 && std::isfinite(length))) throw std::invalid_argument("Invalid plant direction");
    return v*(1/length);
}
Vec3 perpendicular(Vec3 axis) {
    return unit(cross(axis, std::abs(axis.y) > .91 ? right : up));
}
Vec3 radial(Vec3 axis, Vec3 side, double angle) {
    return side*std::cos(angle) + cross(axis,side)*std::sin(angle);
}
Triple narrow(Vec3 v) {
    Triple t{float(v.x),float(v.y),float(v.z)};
    for (float x : t) if (!std::isfinite(x)) throw std::invalid_argument("Non-finite plant geometry");
    return t;
}
Vec3 widen(Triple v) { return {v[0],v[1],v[2]}; }

// Each row is a ring or a three-point ribbon section. A single vertex
// replaces a zero-radius ring or a pointed blade end.
struct Row { Index first, count; };
struct Profile { double height, radius; };

struct Compiler {
    const Snapshot& plant;
    CompiledPlant& result;
    Geometry& mesh;
    bool oneColorPerTissue = false;
    Corolla corolla = Corolla::Rounded;
    bool prototype = false;

    // Fit the 8-bit palette without merging tissues. Average linear tints
    // within 16 brightness bands per tissue.
    static_assert(16*(unsigned(Tissue::Cap)+1) <= 256);
    struct Bin { Vec3 sum; unsigned count; std::uint8_t slot; };
    std::array<Bin,16*(unsigned(Tissue::Cap)+1)> bins{};
    std::uint8_t material = 0;

    void pigment(Tissue tissue, Vec3 color) {
        const auto rgb = narrow(color);
        const auto peak = std::clamp(std::max({rgb[0],rgb[1],rgb[2]}),0.f,1.f);
        const auto band = oneColorPerTissue ? 0u : unsigned(15*std::sqrt(peak));
        auto& bin = bins[16*unsigned(tissue) + band];
        if (!bin.count) {
            bin.slot = std::uint8_t(mesh.colors.size());
            result.tissues.push_back(tissue);
            mesh.colors.emplace_back();
            const float transmission = tissue == Tissue::Blade ? (prototype ? .60f : .58f) : tissue == Tissue::Petal ? .38f : 0.f;
            mesh.translucency.push_back(transmission);
        }
        bin.sum = bin.sum + color;
        ++bin.count;
        mesh.colors[bin.slot] = narrow(bin.sum*(1./bin.count));
        material = bin.slot;
    }

    Index next() const { return Index(mesh.vertices.size()); }
    void vertex(Vec3 p) {
        if (prototype) p.y=std::max(0.,p.y);
        const auto v = narrow(p);
        mesh.vertices.push_back(v);
        mesh.heightM = std::max(mesh.heightM, double(v[1]));
        mesh.radiusM = std::max(mesh.radiusM, std::hypot(double(v[0]),double(v[2])));
    }

    void face(Index a, Index b, Index c) {
        // Derive normals after conversion to the actual metre coordinates
        // consumed by clients. Omit any face collapsed by the ground clamp.
        const auto p = widen(mesh.vertices[a]);
        const auto n = cross(widen(mesh.vertices[b])-p, widen(mesh.vertices[c])-p);
        if (dot(n,n) == 0) return;
        mesh.triangles.push_back({a,b,c});
        mesh.materials.push_back(material);
        result.normals.push_back(narrow(unit(n)));
    }

    void join(Row a, Row b, bool closed = true) {
        const auto width = std::max(a.count,b.count);
        const auto segments = closed ? width : width-1;
        for (Index i=0; i<segments; ++i) {
            const auto j = (i+1)%width;
            if (a.count > 1) face(a.first+i, a.first+j, b.first+j%b.count);
            if (b.count > 1) face(a.first+i%a.count, b.first+j, b.first+i);
        }
    }

    void revolve(Vec3 origin, Vec3 axis, double scale, Index sides,
                 std::initializer_list<Profile> profile) {
        const auto side = perpendicular(axis);
        Row last{};
        for (const auto [h,r] : profile) {
            const Row row{next(), r == 0 ? 1u : sides};
            for (Index i=0; i<row.count; ++i)
                vertex(origin + (axis*h + radial(axis,side,2*pi*i/sides)*r)*scale);
            if (last.count) join(last,row);
            last = row;
        }
    }

    void shoot(const Axis& a) {
        if (a.points.size() < 2 || a.radii.size() != a.points.size())
            throw std::invalid_argument("Incomplete plant axis");
        const Index sides = prototype ? (a.order || plant.recipe.support < 30 ? 3 : 6) : a.ribs > .28 ? 24 : a.order ? 6 : 12;
        pigment(a.dead ? Tissue::DeadWood :
                a.site.key.part == Part::Connector ? Tissue::Connector : Tissue::Stem, a.color);
        const auto stem = material;
        Vec3 side = right;
        Row last{};
        for (std::size_t k=0; k<a.points.size(); ++k) {
            const auto tangent = unit(a.points[std::min(k+1,a.points.size()-1)] - a.points[k ? k-1 : 0]);
            side = side - tangent*dot(tangent,side);
            side = dot(side,side) < 1e-12 ? perpendicular(tangent) : unit(side);
            const Row row{next(),sides};
            for (Index i=0; i<sides; ++i) {
                const double ridge = sides == 24 ? (i%2 ? -.12 : .12)*a.ribs : 0;
                vertex(a.points[k] + radial(tangent,side,2*pi*i/sides)*(a.radii[k]*(1+ridge)));
            }
            if (k) join(last,row);
            if (!k || k+1 == a.points.size()) {
                for (Index i=1; i+1<sides; ++i) {
                    const auto v = row.first+i;
                    if (k == 0) face(row.first,v+1,v);
                    else face(row.first,v,v+1);
                }
            } else if (sides == 24) {
                pigment(Tissue::Spine, linear(0xb48647));
                const double length = std::min(.036*plant.expression.reach,.9*a.radii[k]);
                for (Index i=0; i<sides; i+=4)
                    revolve(widen(mesh.vertices[row.first+i]), radial(tangent,side,2*pi*i/sides),
                            length,4,{{0,.12},{1,0}});
                material = stem;
            }
            last = row;
        }
    }

    Vec3 origin(const Attachment& site) const {
        return plant.axes.at(site.parent).points.at(site.node);
    }

    void blade(const Blade& b) {
        pigment(Tissue::Blade,b.color);
        const auto start = origin(b.site);
        const auto wet = plant.expression.submerged;
        const int steps = prototype ? 2 : wet > 0 ? 10 : 6;
        Row last{next(),1};
        vertex(start);
        for (int j=1; j<=steps; ++j) {
            const double t = double(j)/steps;
            const double w = b.halfWidth*std::pow(std::sin(pi*t),.72)*(1-.33*t);
            const auto side = radial(b.direction,b.side,b.twist*t*(.49 + 2*wet));
            auto centre = start + b.direction*(b.length*t);
            centre.y -= b.bend*t*t*b.length;
            centre.x += wet*b.length*.09*std::sin(5*t)*t;
            const int edge = j == steps ? 0 : 1;
            const Row row{next(), edge ? (prototype ? 2u : 3u) : 1u};
            for (int u=-edge; u<=edge; ++u) {
                if (prototype && edge && !u) continue;
                auto p = centre + side*(u*w) + cross(side,b.direction)*(std::abs(u)*w*(.24+.12*std::sin(8*t)));
                p.y = std::max(0.,p.y);
                vertex(p);
            }
            join(last,row,false);
            last = row;
        }
    }

    void flower(const Bud& b) {
        const auto p = origin(b.site), axis = b.direction, side = perpendicular(axis);
        constexpr unsigned petals[] = {0xe34749,0xffb51b,0xfff1c8,0xa352bf,0xf45b90};
        const int kind = plant.recipe.seed%5;
        pigment(Tissue::Petal,linear(petals[kind]));
        const bool rays = corolla==Corolla::Rayed, cup = corolla==Corolla::Cupped;
        const int count = rays ? 11+kind : cup ? 4+kind%3 : 5+kind;
        for (int i=0; i<count; ++i) {
            const auto ray = radial(axis,side,b.turn+2*pi*i/count);
            const auto across = cross(ray,axis);
            Row last{};
            for (int j=0; j<=6; ++j) {
                const double t = j/6.;
                const double w = (rays ? .5 : 1.)*(.04 + .44*std::pow(std::sin(pi*std::pow(t,1.5)),.55));
                const double extension = cup ? t*(1.-.52*t) : t;
                const double rise = cup ? t*t : rays ? .14*t : .19*t+.3*t*t;
                const Row row{next(),3};
                for (int u=-1; u<=1; ++u)
                    vertex(p + (ray*extension + across*(u*w) + axis*(rise+.29*w*std::abs(u)))*b.size);
                if (j) join(last,row,false);
                last = row;
            }
        }
        pigment(Tissue::Pollen,linear(0xf09a0c));
        revolve(p,axis,b.size,12,{{0,0},{.15,.29},{.3,.21},{.36,0}});
        for (int i=0; i<7; ++i) {
            const auto direction = unit(axis + radial(axis,side,b.turn+2*pi*i/7)*.27);
            revolve(p,direction,b.size,5,{{.2,.024},{.5,.02},{.51,.046},{.59,0}});
        }
    }

    void fruit(const Bud& b) {
        const auto p = origin(b.site);
        const auto stem = unit({b.direction.x,-.48,b.direction.z});
        pigment(Tissue::Stem,plant.axes.at(b.site.parent).color);
        revolve(p,stem,b.size,5,{{0,.039},{1.13,.03}});
        const auto top = p + stem*(1.12*b.size);
        const Vec3 down{0,-1,0};
        if (plant.recipe.reproduction == Reproduction::Berries) {
            pigment(Tissue::Fruit,linear(0xd32424));
            revolve(top,down,b.size,12,{{0,0},{.1,.37},{.39,.51},{.68,.44},{.87,.28},{.96,0}});
        } else {
            pigment(Tissue::Fruit,linear(0xa4501b));
            revolve(top,down,b.size,12,{{0,0},{.28,.39},{.74,.33},{1.01,0}});
            pigment(Tissue::Cap,linear(0x65411f));
            revolve(top,down,b.size,12,{{-.04,0},{.12,.38},{.32,.43},{.35,.31}});
        }
    }

    template<class T>
    void organ(const T& part, bool visible, void (Compiler::*emit)(const T&)) {
        const auto start = mesh.triangles.size();
        if (visible) (this->*emit)(part);
        result.organs.push_back({part.site,start,mesh.triangles.size()-start});
    }
};
void emit(const Snapshot& plant, Compiler build) {
    for (const auto& a : plant.axes) build.organ(a,!a.shed,&Compiler::shoot);
    for (const auto& b : plant.blades) build.organ(b,!b.shed,&Compiler::blade);
    for (const auto& b : plant.buds)
        build.organ(b,b.visible,plant.recipe.reproduction == Reproduction::Flowers ? &Compiler::flower : &Compiler::fruit);
}
} // namespace

CompiledPlant compile(const Snapshot& plant) {
    if (plant.rootId.empty() || plant.axes.empty()) throw std::invalid_argument("Missing plant root");
    CompiledPlant result{plant.rootId,plant.recipe,plant.current,plant.history,{},{},{},{}};
    emit(plant,{plant,result,result.geometry});
    return result;
}

// Keep attachment points and tissue boundaries in the field mesh. The
// reference compiler retains its full radial and ribbon tessellation.
Geometry fieldMesh(const Snapshot& plant) {
    if (plant.rootId.empty() || plant.axes.empty()) throw std::invalid_argument("Missing plant root");
    CompiledPlant parts{};
    emit(plant,{plant,parts,parts.geometry,true,Corolla::Rounded,true});
    return std::move(parts.geometry);
}

FloweringHerb floweringHerb(const std::string& lineageId, double referenceHeightM, Corolla corolla) {
    if (lineageId.empty() || !(referenceHeightM >= .025 && referenceHeightM <= 2))
        throw std::invalid_argument("A flowering herb needs a lineage and a reference height in [0.025, 2] m");
    const auto skeleton = detail::herbSkeleton(lineageId);
    CompiledPlant parts{};
    auto& g = parts.geometry;
    emit(skeleton,{skeleton,parts,g,true,corolla});
    // Fit the Tuft trial crown envelope without widening narrower plants.
    // Recompute float bounds and transform normals by the inverse transpose.
    const double vertical = referenceHeightM/g.heightM;
    const double lateral = std::min(vertical,.30*referenceHeightM/g.radiusM);
    g.heightM = g.radiusM = 0;
    for (auto& v : g.vertices) {
        v = narrow({v[0]*lateral,v[1]*vertical,v[2]*lateral});
        g.heightM = std::max(g.heightM,double(v[1]));
        g.radiusM = std::max(g.radiusM,std::hypot(double(v[0]),double(v[2])));
    }
    for (auto& n : parts.normals)
        n = narrow(unit({n[0]/lateral,n[1]/vertical,n[2]/lateral}));
    return {lineageId,std::move(g),std::move(parts.tissues),std::move(parts.normals),std::move(parts.organs)};
}

} // namespace plantae
