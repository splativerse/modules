#include "foliage.h"
#include "reference/vector.h"
#include <algorithm>
#include <cmath>

namespace plantae {
namespace {
using namespace detail;
constexpr double golden = 2.39996323;

// The root and all frond origins stay on the actual main axis. Group
// the fan into radial segments and the pinnate leaf into paired pinnae.
// Use the inclination, age distribution and length limits of palm.js.
void fronds(Snapshot& p, const Foliage& f) {
    const bool pinnate=f.width<1.;
    const auto& axis=p.axes.front();
    const auto last=int(axis.points.size())-1;
    const auto green=linear(0x497739);
    const auto reach=p.expression.reach;
    const int count=int(std::round(pinnate ? 15+14*p.expression.potentialEnergy
                                          : 18+25*p.expression.potentialEnergy));
    const double phase=p.recipe.seed*0x1p-32*6.283185307;
    p.blades.clear();
    for (int i=0;i<count;++i) {
        const double age=double(i)/count, az=phase+i*golden;
        const double tilt=.12+(pinnate ? 1.53 : 2.13)*std::pow(age,.86);
        const Vec3 d{std::cos(az)*std::sin(tilt),std::cos(tilt),std::sin(az)*std::sin(tilt)};
        const Vec3 side{-std::sin(az),0,std::cos(az)};
        const double span=std::min(f.length,(pinnate ? .35 : .19)*reach)*std::min(1.,.58+2.6*age);
        const int node=std::max(1,last-int(std::round(.42*age*last/std::max(2.,reach))));
        const int lobes=pinnate ? 3 : 9;
        for (int j=0;j<lobes;++j) {
            const double a=(j-(lobes-1)*.5)*(pinnate ? .13 : .21);
            const auto dir=d*std::cos(a)+side*std::sin(a);
            const auto across=side*std::cos(a)-d*std::sin(a);
            Blade b{};
            b.site={axis.site.key,0,node};
            b.site.key.part=Part::Blade;
            b.site.key.path[1]=std::uint8_t(i+1);
            b.site.key.ordinal=std::uint8_t(j);
            b.direction=dir;
            b.side=across;
            b.length=span*(1.-.18*a*a);
            b.halfWidth=span*(pinnate ? .087 : .141);
            b.bend=.06+.18*age;
            b.color=green*(.74+.31*age);
            p.blades.push_back(b);
        }
    }
}
}

void dressShoots(Snapshot& plant, Foliage f) {
    using namespace detail;
    if (!f.name) return;
    f.length*=.87+.13*plant.expression.water;
    f.twig=std::min(f.twig,.09*plant.expression.reach);
    if (f.kind==Foliage::Fan) return fronds(plant,f);

    // A field blade represents a spray. Its long axis stays rooted at
    // the parent node. Use projected shoot size and packing to shape
    // the envelope instead of drawing each leaf of the reference spray.
    const double packing=std::sqrt(f.branches*f.leaves/36.);
    const double span=std::clamp((f.length+f.twig)/plant.expression.reach,.012,.12);
    const bool needle=f.kind==Foliage::Needle;
    const bool palmate=f.kind==Foliage::Palmate;
    const double aspect=needle ? .115+.055*packing :
                        palmate ? .47 : .15+.31*f.width+.045*packing;
    for (auto& b : plant.blades) {
        b.length=b.length*.77+plant.expression.reach*(.024+.23*span);
        b.halfWidth=b.length*aspect;
        b.bend*=needle ? .36 : .68;
        b.twist*=palmate ? .35 : .78;
        if (needle) b.color=b.color*.76+linear(0x215547)*.24;
    }
}
}
