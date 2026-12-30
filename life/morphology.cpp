#include <life/morphology.h>
#include <graph.h>
#include <algorithm>
#include <cmath>
#include <numbers>
#include <stdexcept>

namespace life {
namespace {
constexpr double tau = 2 * std::numbers::pi;
constexpr double embedM = .015;

double sample(std::uint64_t key, unsigned slot) {
    return double(graph::mixed(key+slot) >> 11) * 0x1p-53;
}

// Each pair of vertices spans a ribbon. Width is measured perpendicular
// to the blade's bearing in XZ. Share the joints along each blade.
void section(Geometry& g, double x, double y, double z, double bearing, double width,
             std::uint8_t color, bool start = false) {
    const auto i = std::uint32_t(g.vertices.size());
    for (double sign : {-1.,1.}) {
        const double offset = sign * width * .5;
        g.vertices.push_back({float(x-offset*std::sin(bearing)),float(y),float(z+offset*std::cos(bearing))});
    }
    if (!start) {
        g.triangles.push_back({i-2,i-1,i+1});
        g.triangles.push_back({i-2,i+1,i});
        g.materials.insert(g.materials.end(),2,color);
    }
}

// A flowering stem ends in a tapered spike, visible from both sides of
// its long axis. Its lean and bearing belong to the same fan as the leaves.
void spike(Geometry& g, double x, double z, double top, double bearing, double lean) {
    const double dx = top*lean*std::cos(bearing), dz = top*lean*std::sin(bearing);
    section(g,x,-embedM,z,bearing,.005,0,true);
    section(g,x+.7*dx,.84*top,z+.7*dz,bearing,.004,0);
    for (double turn : {bearing,bearing+tau/4}) {
        section(g,x+.7*dx,.84*top,z+.7*dz,turn,.004,3,true);
        section(g,x+.8*dx,.90*top,z+.8*dz,turn,.018,3);
        section(g,x+dx,top,z+dz,turn,.002,3);
    }
}
} // namespace

Geometry tuftGeometry(const std::string& lineageId, bool dense, bool tall, bool upright) {
    if (lineageId.empty()) throw std::invalid_argument("A tuft needs a stable lineage ID");
    // Keep revision 1 tufts stable as new forms join the palette.
    const auto key = graph::keyed(graph::keyed(1,"life.tuft"),lineageId);
    // Habit is shared across the four prototypes. Only the fan count
    // changes with density. Leaf inclination is measured from vertical.
    const double arch = upright ? .10+.23*sample(key,0) : .25+1.45*sample(key,0);
    const double breadth = upright ? .006+.006*sample(key,1) : .012+.011*sample(key,1);
    const double straw = .08+.45*sample(key,2);
    const double tone = sample(key,3);
    const double spikeShare = upright ? .18+.14*sample(key,4) : .025+.10*sample(key,4);
    const double top = tall ? .80 : .34;
    Geometry g;
    g.colors = {{{float(.13+.15*tone),.285f,float(.052+.044*tone)}},
                {{float(.22+.15*tone),.365f,.105f}},
                {{.405f,.309f,.121f}},{{.538f,.403f,.171f}}};
    // Place small fans at irregular radii on a spiral. The open
    // prototype is a prefix of the dense one, down to the seed heads.
    for (unsigned fan=0; fan<(dense ? 50u : 14u); ++fan) {
        const auto base = graph::mixed(key^graph::mixed(fan));
        const double bearing = fan*2.399963229728653 + sample(base,0);
        const double radius = .69*std::pow(sample(base,1),.72);
        const double x0 = radius*std::cos(bearing), z0 = radius*std::sin(bearing);
        const double size = .8+.2*sample(base,2);
        // One dominant stem fixes the height datum for both densities.
        if (!fan || sample(base,3)<spikeShare)
            spike(g,x0,z0,!fan ? top : top*size,bearing,.05+.26*sample(base,4));
        for (unsigned blade=0; blade<5; ++blade) {
            const auto leaf = graph::mixed(base^graph::mixed(blade+8));
            const double azimuth = bearing+tau*(blade+.65*sample(leaf,0))/5;
            const double start = .05+.4*sample(leaf,1);
            const double bend = arch*(.5+.5*sample(leaf,2));
            const double step = top*size*(.58+.39*sample(leaf,3))/3;
            const double width = breadth*(.65+.55*sample(leaf,4));
            const std::uint8_t color = sample(leaf,5)<straw ? 2 : sample(leaf,6)<.35 ? 1 : 0;
            double x = x0+.04*(sample(leaf,7)-.5), y = -embedM, z = z0+.04*(sample(leaf,8)-.5);
            section(g,x,y,z,azimuth,width,color,true);
            constexpr double taper[] = {.88,.56,.05};
            for (int k=0; k<3; ++k) {
                const double angle = start+.5*k*bend;
                const double run = step*std::sin(angle);
                x += run*std::cos(azimuth);
                z += run*std::sin(azimuth);
                y += step*std::cos(angle);
                section(g,x,y,z,azimuth,width*taper[k],color);
            }
        }
    }
    for (const auto& v : g.vertices) {
        g.heightM = std::max(g.heightM,double(v[1]));
        g.radiusM = std::max(g.radiusM,std::hypot(double(v[0]),double(v[2])));
    }
    return g;
}
namespace {
template<Form form> Geometry wood(const std::string& id,unsigned variant) {
    return woodyGeometry(id,form,variant);
}

std::optional<Prototype> prototype(const std::string& id,Form form,unsigned variant) {
    switch (form) {
    case Form::Tuft:
        return Prototype{id,variant,[](const std::string& lineage,unsigned v) {
            return tuftGeometry(lineage,v & 1,v & 2);
        },true,.6f};
    case Form::Pole: return Prototype{id,variant,wood<Form::Pole>,false,0};
    case Form::Branching: return Prototype{id,variant,wood<Form::Branching>,false,0};
    case Form::Compact: return Prototype{id,variant,wood<Form::Compact>,false,0};
    }
    return std::nullopt;
}
}

std::optional<Prototype> prototypeOf(const Entity& e) {
    if (e.form==Form::Tuft)
        return prototype(e.lineageId,e.form,unsigned(e.dense) + 2u * (e.heightM > .46));
    // Stable individual habit. Keep the smallest supported saplings on
    // the short prototype, and mature plants on a taller base.
    const auto draw=graph::keyed(2,e.id);
    const unsigned variant=e.heightM<.26 ? 0 : e.heightM>24. ? 1+draw%2 : draw%3;
    return prototype(e.lineageId,e.form,variant);
}

std::vector<Prototype> prototypesOf(const Lineage& l) {
    std::vector<Prototype> out;
    for (unsigned v=0; v<(l.form==Form::Tuft ? 4u : 3u); ++v)
        if (const auto p=prototype(l.id,l.form,v)) out.push_back(*p);
    return out;
}

} // namespace life
