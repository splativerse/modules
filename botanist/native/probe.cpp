#include <botanist/community.h>
#include <charconv>
#include <iomanip>
#include <iostream>
#include <string_view>

namespace {
template<class T=double> T number(std::string_view text) {
    T value;
    const auto end = text.data()+text.size();
    const auto parsed = std::from_chars(text.data(),end,value);
    if (parsed.ec != std::errc{} || parsed.ptr != end || !std::isfinite(value))
        throw std::invalid_argument("Expected a finite number");
    return value;
}
graph::Observation field(std::string_view text) {
    if (text == "?") return graph::Observation::absent(graph::Status::Unknown,"unmeasured");
    return number(text);
}
botanist::Occupancy occupancy(std::string_view arg) {
    using botanist::Occupancy;
    if (arg == "established") return Occupancy::Established;
    if (arg == "sterile") return Occupancy::Sterile;
    if (arg == "unknown") return Occupancy::Unknown;
    throw std::invalid_argument("Expected established, sterile or unknown");
}
}

int main(int argc, char** argv) try {
    graph::Module m;
    m.program = "botanist_probe";
    m.root = "habitat";
    m.kinds.push_back({1,"habitat"});
    graph::Providers providers;
    botanist::Site site;
    std::shared_ptr<const botanist::Pool> pool;
    botanist::registerCommunity(providers,1,[&](auto&,auto&) {return pool;},[&](auto&,auto&) {return site;});
    if (argc == 2 && std::string_view(argv[1]) == "--schema") {
        std::cout << graph::schemaOf(m,&providers) << '\n';
        return 0;
    }
    if (argc != 15) {
        std::cerr << "botanist_probe --schema\nbotanist_probe WORLD REVISION SEED X_M Y_M Z_M SECONDS RADIUS_M "
                     "RESOLUTION_M established|sterile|unknown TEMP_K MOISTURE LIGHT_WM2 ROOTING\n";
        return 2;
    }
    const auto seed = number<std::uint64_t>(argv[3]);
    graph::Point point{m.root,{number(argv[4]),number(argv[5]),number(argv[6])},
                       number(argv[7]),number(argv[8]),number(argv[9]),argv[1],argv[2]};
    pool = std::make_shared<botanist::Pool>(botanist::Pool::generate(argv[1],argv[2],seed));
    site = {occupancy(argv[10]),"Supplied habitat",field(argv[11]),field(argv[12]),
            field(argv[13]),field(argv[14]),point.resolutionM};
    graph::Graph graph(m,seed);
    graph::Sample query(graph,providers,point);
    const auto& cover = query.inspect(m.root,"life.cover");
    std::cout << std::setprecision(16) << "world " << std::quoted(point.reality) << " revision "
              << std::quoted(point.revision) << " seed " << seed << " frame " << point.frame
              << "\nmetres " << point.metres[0] << ' ' << point.metres[1] << ' ' << point.metres[2]
              << " seconds " << point.seconds << " radiusM " << point.radius << " resolutionM "
              << *point.resolutionM << "\nlife.pool " << pool->id << "\nlife.cover "
              << graph::nameOf(cover.status) << " " << cover.validity << '\n';
    if (!cover.value.is()) {
        std::cout << "reason " << cover.value.none << '\n';
        return cover.status == graph::Status::Unsupported ? 2 : 0;
    }
    const auto community = std::static_pointer_cast<const botanist::Community>(cover.value.whole);
    std::cout << "ground " << cover.value.list[0] << " canopy " << cover.value.list[1]
              << "\nlineage stratum form fraction potentialHeightM\n";
    for (const auto& m : community->members)
        std::cout << m.lineage.id << ' ' << nameOf(m.lineage.stratum) << ' ' << nameOf(m.lineage.form)
                  << ' ' << m.fraction << ' ' << m.lineage.potentialHeightM << '\n';
    for (const auto& reason : community->exclusions) std::cout << "excluded " << reason << '\n';
} catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 2;
}
