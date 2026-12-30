#pragma once
#include <life/plantae.h>
#include <iostream>
#include <iomanip>
#include <stdexcept>

#define CHECK(cond) do { if (!(cond)) throw std::runtime_error(#cond); } while (false)

// A whitespace-only test protocol keeps JSON and the study catalog out of Life.
template<class F>
void replay(F inspect) {
    using namespace life::plantae;
    int soil, spectrum, extension, reproduction, pigment;
    std::cout << std::setprecision(17);
    Recipe p;
    while (std::cin >> p.seed) {
        CHECK(std::cin >> p.tilt >> p.latitude >> p.orbit >> p.deciduous >> p.dieback
              >> p.retention >> p.wetness >> p.temp >> soil >> p.pressure >> p.oxygen
              >> p.co2 >> p.light >> spectrum >> p.storage >> extension >> reproduction
              >> p.stature >> p.habit >> p.forks >> p.spread >> p.support >> p.blade >> pigment);
        p.soil = Soil(soil);
        p.spectrum = Spectrum(spectrum);
        p.extension = Extension(extension);
        p.reproduction = Reproduction(reproduction);
        p.pigment = Pigment(pigment);
        inspect(p);
    }
    CHECK(std::cin.eof());
}
