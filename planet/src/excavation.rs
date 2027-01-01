//! Differential erosion of an uplifted deposit. The cut is measured from
//! the old top of fill. No camera, vegetation or instantaneous weather input.
use super::*;

impl Observation {
    pub(super) fn excavate(&mut self, noise: &Noise, p: V, axis: [i16; 3], footprint: f64) {
        let g = &mut self.landforms;
        // Do not carve closed, accumulating basins or change the shoreline.
        let supply = g.fill_m.min(g.loose_m).max(0.);
        let activity = smooth((supply - 30.) / 110.)
            * smooth((g.uplift_m - 20.) / 130.)
            * smooth(-self.erosion_m / 35.)
            * (1. - smooth(g.depression_m / 15.))
            * (1. - smooth(footprint / 950.));
        if activity <= 0. {
            return;
        }
        let budget = (0.42 * supply).min(240.).min(self.height_m * 0.65) * activity;
        // Stretch the resistance field along the old wind. Project in body
        // coordinates so neither chart seams nor polar singularities appear.
        let wind = V::from_array(axis.map(f64::from)).normalize();
        let at = |v: V| noise.at(v.x, v.y, v.z);
        let q = p - wind * (0.58 * p.dot(wind));
        let warp = V::new(
            at(p / 751.),
            at(V::new(p.y, p.z, p.x) / 613.),
            at(V::new(p.z, p.x, p.y) / 489.),
        );
        let sample = |pitch: f64| {
            let weight = 1. - smooth(footprint / pitch - 0.5);
            weight * at((q + 133. * warp) / pitch)
        };
        let resistant = 0.66 * sample(1150.)
            + 0.27 * sample(446.)
            + 0.13 * sample(155.)
            + 0.055 * sample(60.)
            + 0.022 * sample(22.);
        // A resistant cap, steep ledges in the upper wall, and a widening
        // apron. The toe retains part of the excavated thickness locally.
        let edge = 0.18 - resistant;
        let blur = (footprint / 1800.).min(0.45);
        let step = |start: f64, width: f64| smooth((edge - start + blur) / (width + 2. * blur));
        let scarp = 0.43 * step(0., 0.072) + 0.21 * step(0.085, 0.05);
        let toe = step(0.116, 0.33);
        let debris = step(0.065, 0.076) * (1. - toe);
        let removed = budget * (scarp + 0.36 * step(0.11, 0.18));
        let talus = budget * 0.18 * debris;
        let exposure = activity * (1. - step(0.115, 0.22)) * (0.9 - 0.48 * debris);
        self.height_m -= removed - talus;
        g.loose_m -= removed - talus;
        g.sediment *= 1. - exposure;
        g.smooth_floor *= 1. - (exposure + 0.52 * activity * debris).min(1.);
        g.ridge = g.ridge.max(exposure);
        g.excavation = Some(landforms::Excavation {
            removed_m: removed,
            talus_m: talus,
            exposure,
        });
    }
}
