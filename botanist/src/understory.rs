//! Illustrative establishment under two sources of shade. A sampled
//! canopy is a background fraction. A local clump shades only its crown.
use super::{trials, Decision};
use splat_provider::{fraction, Invalid, Provider};

pub struct ShortGrass;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub moisture: f64,
    pub density: f64,
    pub radius_m: f64,
}

impl Provider for ShortGrass {
    const NAME: &'static str = "botanist.understory";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = Vec<Decision>;
    fn generate(owner: u64, site: Site) -> Result<Vec<Decision>, Invalid> {
        if !site.radius_m.is_finite() || site.radius_m <= 0. {
            return Err(Invalid("root radius"));
        }
        let mut rows = trials(
            owner ^ 0x73686f72742d7631,
            fraction("moisture", site.moisture)?,
            fraction("density", site.density)?,
            site.radius_m,
            site.radius_m,
        );
        for row in &mut rows {
            row.flower = false;
        }
        Ok(rows)
    }
}

/// Fraction of light intercepted by a taller neighbour. Bound the
/// interaction radius so page owners can query a finite halo.
pub const MAX_SHADE_M: f64 = 0.45;
pub fn shade(distance_m: f64, crown_radius_m: f64) -> f64 {
    let r = crown_radius_m.min(MAX_SHADE_M);
    if distance_m >= r {
        return 0.;
    }
    0.72 * (1. - (distance_m / r).powi(2))
}

/// Short grasses tolerate more of the same overhead shade.
pub fn establishment(open: f64, canopy: f64, local: f64, short: bool) -> f64 {
    let intercepted = 1. - (1. - canopy) * (1. - local);
    open * (1. - intercepted * if short { 0.65 } else { 0.90 })
}
