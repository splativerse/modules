#include <life/morphology.h>
#include <life/stages.h>
#include <algorithm>
#include <cmath>
#include <numbers>
#include <stdexcept>

namespace life {
namespace {
constexpr double tau=2*std::numbers::pi;
constexpr double spiral=2.399963229728653;
struct Vec {
    double x,y,z;
    Vec operator+(Vec p) const { return {x+p.x,y+p.y,z+p.z}; }
    Vec operator*(double s) const { return {x*s,y*s,z*s}; }
};
Vec radial(double a) { return {std::cos(a),0,std::sin(a)}; }
constexpr Vec up{0,1,0};
double draw(uint64_t key,unsigned n) { return double(graph::mixed(key+n)>>11)*0x1p-53; }

struct Tree {
    Geometry mesh;
    void add(Vec p) { mesh.vertices.push_back({float(p.x),float(p.y),float(p.z)}); }
    void face(unsigned a,unsigned b,unsigned c,unsigned material) {
        mesh.triangles.push_back({a,b,c});
        mesh.materials.push_back(material);
    }
    // Each limb starts inside its parent. Adjacent rings share vertices
    // for smooth side normals. The base of the trunk lies below contact.
    void limb(Vec base,Vec tip,double r,double end,unsigned sides) {
        const Vec d=tip+base*(-1);
        const double az=std::atan2(d.z,d.x), pitch=std::atan2(d.y,std::hypot(d.x,d.z));
        const Vec a=radial(az+tau/4), b=radial(az)*std::sin(pitch)+up*(-std::cos(pitch));
        const unsigned start=mesh.vertices.size();
        for (unsigned i=0;i<sides;++i) {
            const double angle=tau*i/sides;
            const auto across=a*std::cos(angle)+b*std::sin(angle);
            add(base+across*r);
            add(tip+across*end);
            const unsigned j=start+2*i, k=start+2*((i+1)%sides);
            face(j,k,k+1,0);
            face(j,k+1,j+1,0);
        }
    }
    // A pair of triangles shares the midrib. One leaf stands for a
    // small spray. Distribute a fixed leaf area over the available twigs.
    void leaf(Vec root,double az,double angle,double length,double width,unsigned color) {
        const Vec along=(radial(az)*std::cos(angle)+up*std::sin(angle))*length;
        const Vec across=radial(az+tau/4)*(.5*width);
        const auto centre=root+along*.43+up*(.09*width);
        const unsigned i=mesh.vertices.size();
        add(root);
        add(centre+across);
        add(root+along);
        add(centre+across*(-1));
        face(i,i+1,i+2,color);
        face(i,i+2,i+3,color);
    }
};
}

Geometry woodyGeometry(const std::string& id,Form form,unsigned variant, bool layered) {
    if (id.empty() || form==Form::Tuft || variant>2) throw std::invalid_argument("Invalid woody prototype");
    const auto growth=exampleGrowthScenario().forms.at(form);
    const bool pole=form==Form::Pole, forked=form==Form::Branching;
    const auto seed=graph::keyed(graph::keyed(2,"life.wood"),id);
    const auto key=graph::mixed(seed ^ graph::mixed(variant));
    const double h=variant ? 26. : 12., stem=h*growth.stemRadiusRatio, crown=h*growth.crownRadiusRatio;
    const double tint=draw(seed,0), bark=draw(seed,1), hue=draw(seed,2);
    Tree tree;
    auto& g=tree.mesh;
    g.trunkRadiusM=stem;
    g.colors.push_back({float(.14+.20*bark),float(.09+.18*bark),float(.065+.15*bark)});
    for (double value : {.74,1.,1.22}) {
        const double light=value*(pole ? .76 : 1.);
        g.colors.push_back({float(light*(.062+.14*tint)),float(light*(.16+.13*hue)),float(light*(.042+.055*(1-tint)))});
    }
    g.translucency={0,.48f,.55f,.6f};
    // Growth uses a round stem at the specified section and a single
    // crown load at its lever height. Keep the lower trunk axial.
    const auto waist=up*(h*.10);
    tree.limb(up*(-.022*h),waist,1.42*stem,stem,10);
    const auto leader=up*(h*.60);
    tree.limb(waist,leader,stem,.68*stem,10);
    tree.limb(leader,up*h,.68*stem,.03*stem,8);
    const unsigned tiers=pole ? 7 : 6;
    const unsigned arms=pole || forked ? 5 : 6;
    const unsigned twigs=4, leaves=8;
    const double ratio=pole ? .27 : .42+.31*draw(seed,3);
    // Projected cover is a plan area. Give each terminal spray an
    // illustrative share of three to five layers of leaf surface.
    const double area=(3.+2.*draw(seed,4))*std::numbers::pi*crown*crown/(tiers*arms*twigs*leaves);
    const double length=std::sqrt(2*area/ratio), width=length*ratio;
    const double reach=1-growth.crownLeverRatio;
    const double fullness=.56+.39*draw(seed,5);
    const double spread=layered ? .32+.16*draw(seed,6) : pole ? .68+.20*draw(seed,6) : .55+.38*draw(seed,6);
    const auto start=g.vertices.size();
    for (unsigned tier=0;tier<tiers;++tier) {
        const double base=tier*spiral+.65*draw(key,tier);
        for (unsigned arm=0;arm<arms;++arm) {
            const auto limb=graph::mixed(key+32+tier*arms+arm);
            const double t=(tier+.15+.7*draw(limb,0))/tiers;
            const double angle=base+tau*(arm+.48*draw(limb,1))/arms;
            // Whorled taper, rounded crown or a few diverging leaders.
            const double radius=crown*(.65+.35*draw(limb,2))*
                (layered ? .84+.16*std::sin(t*std::numbers::pi) : pole ? 1.-spread*t : std::sqrt(1.-fullness*std::pow(2*t-1,2)));
            // Pole forms keep a high load centre. Longer downward
            // branches carry a few light sprays below the main crown.
            const double fall=pole ? (.12+.10*draw(seed,7))*std::pow(1-t,2.) : 0.;
            const double height=h*(growth.crownLeverRatio+(2*t-1)*reach*spread-fall);
            const double rise=layered ? .028 : pole ? .012 : forked ? .16 : .084;
            const Vec foot=up*(height-h*rise*(.75+.55*draw(limb,3)));
            const Vec elbow=radial(angle)*(.48*radius)+up*(height-.45*h*rise);
            const double r=stem*(.23-.14*t);
            tree.limb(foot,elbow,r,.63*r,5);
            for (unsigned j=0;j<twigs;++j) {
                const auto branch=graph::mixed(limb+16+j);
                const double side=(j+.7*draw(branch,0))/twigs-.5;
                const double az=angle+side*(forked ? 1.18 : .85);
                const auto end=radial(az)*(radius*(.69+.39*draw(branch,1)))+
                    up*(height+h*reach*.30*(draw(branch,2)-.5));
                const auto run=end+elbow*(-1);
                tree.limb(elbow,end,.31*r,.055*r,3);
                for (unsigned k=0;k<leaves;++k) {
                    const auto bud=graph::mixed(branch+8+k);
                    const auto contact=elbow+run*(.12+.88*(k+.5)/leaves);
                    const double bearing=az+spiral*k+.64*draw(bud,0);
                    const double inclination=(pole ? -.64 : -.47)+1.54*draw(bud,1);
                    const double size=(.69+.59*draw(bud,2))*(pole ? .59+.68*t : 1.);
                    tree.leaf(contact,bearing,inclination,length*size,width*size,1+int(3*draw(bud,3)));
                }
            }
        }
    }
    // Fit the irregular crown to the same physical envelope as the
    // accepted growth stage. Keep the stem section independent of foliage.
    double tallest=0, widest=0;
    // The upper leader can lean while the load-bearing lower stem
    // stays centred. Apply the same shear to every attached limb.
    const auto lean=radial(tau*draw(key,10))*(.32*crown*draw(key,11));
    for (size_t i=start;i<g.vertices.size();++i) {
        const auto& p=g.vertices[i];
        tallest=std::max(tallest,double(p[1]));
    }
    for (size_t i=start;i<g.vertices.size();++i) {
        auto& p=g.vertices[i];
        p[1]*=h/tallest;
        const auto offset=lean*std::max(0.,(p[1]/h-.6)/.4);
        widest=std::max(widest,std::hypot(p[0]+offset.x,p[2]+offset.z));
    }
    for (size_t i=0;i<g.vertices.size();++i) {
        auto& p=g.vertices[i];
        const auto offset=lean*(std::max(0.,(p[1]/h-.6)/.4)*crown/widest);
        const double scale=i>=start ? crown/widest : 1.;
        p[0]=p[0]*scale+offset.x;
        p[2]=p[2]*scale+offset.z;
        g.heightM=std::max(g.heightM,double(p[1]));
        g.radiusM=std::max(g.radiusM,std::hypot(double(p[0]),double(p[2])));
    }
    return std::move(g);
}
}
