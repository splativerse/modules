//! Continuous Geologist layers in metres. Use the sampled quantities behind
//! the contours, so a display threshold never becomes a step in the mesh.
use super::*;

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Landforms {
    pub uplift_m: f64,
    pub orogen_m: f64,
    pub subsidence_m: f64,
    pub fill_m: f64,
    pub margin_m: f64,
    pub loose_m: f64,
    pub depression_m: f64,
    pub sediment: f64,
    pub rift: f64,
    pub grain: f64,
    pub smooth_floor: f64,
    pub ridge: f64,
}

impl Observation {
    /// Planet Lab surface.js with the plate processes available here.
    /// Dry substrate only. A snow or sea-ice overlay needs a dated water
    /// observation. The fourth byte is data, never opacity.
    pub fn dry_materials(&self) -> [u8; 4] {
        let geology = &self.landforms;
        let igneous = sat(0.35 * geology.rift);
        let volcanic = (255. * igneous * (1. - 0.85 * sat(geology.loose_m / 130.))).round() as u8;
        let exposed = 255 - volcanic;
        // Relief uses the broad classification. The material sees the
        // resulting surface at the observation's requested footprint.
        let loose = geology.sediment_at(self.height_m, self.erosion_m);
        let sediment = (f64::from(exposed) * loose).round() as u8;
        [volcanic, exposed - sediment, sediment, 0]
    }
}

impl Landforms {
    fn sediment_at(&self, h: f64, delta: f64) -> f64 {
        sat(0.15
            + 0.43 * (-h.abs() / 450.).exp()
            + (delta + self.loose_m) / 125.
            + 0.22 * self.grain)
    }

    pub(super) fn classify(mut self, crust: &plates::Crust, h: f64, delta: f64, cut: f64) -> Self {
        self.rift = crust.rift;
        self.grain = crust.grain;
        // Dry substrate term from Geologist's surface.js before ice and
        // hydrological overlays. Accumulation and scour have opposite signs.
        let deposit = delta + self.loose_m;
        self.sediment = self.sediment_at(h, delta);
        // Below-spill interiors and thick deposits get progressively less
        // relief. A freshly incised wall can expose the rock again.
        let wall =
            smooth((cut - 5.) / 45.) * smooth((self.fill_m + self.margin_m - self.loose_m) / 8.);
        let settled = smooth(self.depression_m / 30.)
            .max(smooth(deposit / 100.))
            .max(smooth(self.fill_m / 200.));
        self.smooth_floor = settled * (1. - wall);
        self.ridge = smooth(
            self.orogen_m / 750.
                + 0.45 * self.uplift_m / 500.
                + 0.6 * crust.convergence
                + 0.35 * crust.rift
                + (-self.margin_m / 100.).max(0.),
        )
        .max(wall);
        self
    }

    pub(super) fn displacement(&self, noise: &Noise, metres: V, h: f64, footprint: f64) -> f64 {
        if self.smooth_floor >= 1. || h <= 0. {
            return 0.;
        }
        // Rounded fractional Brownian motion on loose ground. Blend toward
        // folded noise for exposed rock. The slope budget is independent of
        // altitude, so lifting a plateau does not roughen its floor.
        let strength =
            (1. - self.smooth_floor) * mix(0.036, 0.009, self.sediment) * (1. + 1.25 * self.ridge);
        let mut pitch = 480.;
        let mut point = metres / pitch;
        let mut sum = 0.;
        for _ in 0..8 {
            let weight = 1. - smooth(footprint / pitch - 0.5);
            if weight <= 0. {
                break;
            }
            let n = noise.at(point.x, point.y, point.z);
            let ridge = 0.31 - (n * n + 0.0004).sqrt();
            sum += pitch * weight * mix(n, ridge, 0.85 * self.ridge);
            // Rotate each octave around a non-cardinal axis. Warp the next
            // octave by the coarser sample, never by a face or tile index.
            let V { x, y, z } = point;
            point = V::new(
                2. * x - 2. * y + z,
                x + 2. * y + 2. * z,
                -2. * x - y + 2. * z,
            ) * (2.2 / 3.)
                + V::new(13.1, 7.3, 29.)
                + V::new(0.32, -0.18, 0.21) * n;
            pitch /= 2.2;
        }
        // Preserve the sign of the surveyed shore and taper into the datum.
        let limit = h * 0.75;
        let change = sum * strength * smooth(h / 12.);
        change * limit / limit.hypot(change)
    }
}
