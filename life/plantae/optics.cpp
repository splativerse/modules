#include <life/plantae_optics.h>
#include "vector.h"
#include <algorithm>
#include <array>
#include <limits>
#include <numbers>
#include <stdexcept>

namespace life::plantae {
namespace {
using namespace detail;
using Index = std::uint32_t;
static_assert(herbRevision == 1 && geometryRevision == 1);

double dot(Vec3 a, Vec3 b) { return a.x*b.x + a.y*b.y + a.z*b.z; }
double length(Vec3 v) { return std::sqrt(dot(v,v)); }
Vec3 unit(Vec3 v) {
    const auto size = length(v);
    return size > 0 ? v*(1./size) : Vec3{};
}

struct Row {
    Vec3 left, mid, right;
    Index face; // first face in the following strip, or one past this ribbon
};
using Ribbon = std::array<Row,7>;

Vec3 vertex(const Geometry& mesh, Index index) {
    const auto& v = mesh.vertices[index];
    return {v[0],v[1],v[2]};
}

// Read the compiler's consecutive left/midrib/right rows. A blade has
// single-vertex ends. A petal keeps its three vertices at both ends.
bool readRows(const Geometry& mesh, Index first, bool blade, Ribbon& rows) {
    const auto base = mesh.triangles[first][0];
    const auto material = mesh.materials[first];
    if (std::size_t(base) + (blade ? 17 : 21) > mesh.vertices.size()) return false;
    Index next = base, face = first;
    for (unsigned j=0; j<=6; ++j) {
        const bool point = blade && (j == 0 || j == 6);
        const auto mid = next + (point ? 0 : 1);
        const auto right = next + (point ? 0 : 2);
        rows[j] = {vertex(mesh,next),vertex(mesh,mid),vertex(mesh,right),face};
        if (j < 6) {
            const bool tip = blade && j == 5;
            const auto last = right + (tip ? 1 : 3);
            const unsigned count = (tip || point) ? 2 : 4;
            // Reject a changed row layout or mixed material. Neither the
            // winding of one quad diagonal nor a face midpoint drives a fit.
            unsigned used = 0;
            for (unsigned i=0; i<count; ++i, ++face) {
                if (mesh.materials[face] != material) return false;
                for (auto v : mesh.triangles[face]) {
                    if (v < next || v > last) return false;
                    used |= 1u << (v-next);
                }
            }
            if (used != (1u << (last-next+1))-1) return false;
        }
        next = right+1;
    }
    return true;
}

// At a pointed end, use the nearest nonzero width. Both sides of an
// internal cut sample the same tangent and therefore the same normal.
Vec3 normal(const Ribbon& rows, unsigned j) {
    const unsigned lo = j ? j-1 : j;
    const unsigned hi = j < 6 ? j+1 : j;
    auto side = rows[j].right - rows[j].left;
    if (length(side) == 0) {
        const auto& neighbour = rows[j ? lo : hi];
        side = neighbour.right - neighbour.left;
    }
    return unit(cross(side,rows[hi].mid - rows[lo].mid));
}

struct Extent {
    double low = std::numeric_limits<double>::infinity(), high = -low;
    void include(double x) { low = std::min(low,x); high = std::max(high,x); }
    double centre() const { return (low+high)*.5; }
    double radius() const { return (high-low)*.5; }
};

bool interval(const Geometry& mesh, std::size_t organ, const Ribbon& rows,
              unsigned start, unsigned end, RibbonElement& out) {
    const auto along = unit(rows[end].mid-rows[start].mid);
    Vec3 span{};
    for (auto j=start; j<=end; ++j) span = span + (rows[j].right-rows[j].left);
    const auto plane = unit(cross(span,along));
    const auto across = cross(along,plane);
    const auto n0 = normal(rows,start), n1 = normal(rows,end);
    if (!(dot(plane,n0)>0 && dot(plane,n1)>0)) return false;

    // Bound the ellipse in the chord frame of the whole interval.
    // The plane sits midway through the bend and curl of the sheet.
    Extent x,y,z;
    for (auto j=start; j<=end; ++j) {
        const auto& r = rows[j];
        for (auto p : {r.left,r.mid,r.right}) {
            x.include(dot(p,along));
            y.include(dot(p,across));
            z.include(dot(p,plane));
        }
    }
    const auto first = rows[start].face, last = rows[end].face;
    double area = 0;
    for (Index i=first; i<last; ++i) {
        const auto [a,b,c] = mesh.triangles[i];
        const auto p = vertex(mesh,a);
        area += .5*length(cross(vertex(mesh,b)-p,vertex(mesh,c)-p));
    }
    if (!(area>0 && x.radius()>0 && y.radius()>0)) return false;
    const auto centre = along*x.centre() + across*y.centre() + plane*z.centre();
    // Match area where possible without widening a narrow ribbon. Keep
    // physical area separately even when the flat ellipse cannot cover it.
    const double width = std::min(y.radius(),area/(std::numbers::pi*x.radius()));
    out = {centre,along*x.radius(),across*width,n0,n1,area,mesh.materials[first],organ,first,last-first};
    return true;
}

} // namespace

RibbonSummary summarizeRibbons(const FloweringHerb& herb, unsigned maxPieces) {
    if (maxPieces < 1 || maxPieces > 3) throw std::invalid_argument("Expected 1 to 3 ribbon intervals");
    const auto& mesh = herb.geometry;
    const auto size = mesh.triangles.size();
    if (size > std::numeric_limits<Index>::max() || mesh.materials.size()!=size ||
        mesh.colors.size()!=herb.tissues.size())
        throw std::invalid_argument("Inconsistent plant geometry");
    for (auto m : mesh.materials)
        if (m >= herb.tissues.size()) throw std::invalid_argument("Unknown plant tissue");
    for (const auto& v : mesh.vertices)
        for (auto x : v)
            if (!std::isfinite(x)) throw std::invalid_argument("Non-finite plant vertex");
    for (const auto& triangle : mesh.triangles)
        for (auto v : triangle)
            if (v >= mesh.vertices.size()) throw std::invalid_argument("Invalid plant vertex index");

    RibbonSummary result;
    Index face = 0;
    for (std::size_t i=0; i<herb.organs.size(); ++i) {
        const auto& organ = herb.organs[i];
        if (organ.firstTriangle!=face || organ.triangleCount>size-face)
            throw std::invalid_argument("Invalid plant organ span");
        const Index end = face+Index(organ.triangleCount);
        const auto part = organ.site.key.part;
        while (face < end) {
            const auto tissue = herb.tissues[mesh.materials[face]];
            const bool blade = part == Part::Blade && tissue == Tissue::Blade && end-face == 20;
            const bool petal = part == Part::Bud && tissue == Tissue::Petal && end-face >= 24;
            if (!blade && !petal) {
                result.fallbackTriangles.push_back(face++);
                continue;
            }
            Ribbon rows;
            std::array<RibbonElement,3> pieces;
            bool fitted = readRows(mesh,face,blade,rows);
            const unsigned stride = 6/maxPieces;
            for (unsigned k=0; fitted && k<maxPieces; ++k)
                fitted = interval(mesh,i,rows,k*stride,(k+1)*stride,pieces[k]);
            const auto next = face+(blade ? 20 : 24);
            if (fitted) {
                result.elements.insert(result.elements.end(),pieces.begin(),pieces.begin()+maxPieces);
                face = next;
            } else {
                while (face < next) result.fallbackTriangles.push_back(face++);
            }
        }
    }
    if (face != size) throw std::invalid_argument("Incomplete plant organ spans");
    return result;
}

} // namespace life::plantae
