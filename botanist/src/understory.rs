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

/// Two shade recruits, one small fallen branch and two litter deposits
/// per proposal plot. Independent draws keep deposits from moving roots.
pub struct ForestFloor;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claim {
    Shrub,
    Fern,
    Stick,
    Litter,
}

#[derive(Clone, Copy)]
pub struct ForestSite {
    pub canopy: f64,
    pub moisture: f64,
}

pub struct Trial {
    pub claim: Claim,
    pub id: u64,
    pub uv: [f64; 2],
    pub draw: f64,
    pub probability: f64,
}

impl ForestFloor {
    pub const CLAIMS: [Claim; 5] = [
        Claim::Shrub,
        Claim::Stick,
        Claim::Litter,
        Claim::Litter,
        Claim::Fern,
    ];
}

impl Provider for ForestFloor {
    const NAME: &'static str = "botanist.forest-floor";
    const REVISION: u32 = 1;
    type Input = ForestSite;
    type Output = [Trial; 5];

    fn generate(seed: u64, site: ForestSite) -> Result<Self::Output, Invalid> {
        let canopy = fraction("canopy", site.canopy)?;
        let moisture = fraction("moisture", site.moisture)?;
        let key = splat_provider::seed::keyed(seed, Self::NAME.as_bytes());
        Ok(std::array::from_fn(|i| {
            let id = crate::mix(key.wrapping_add(i as u64));
            let claim = Self::CLAIMS[i];
            // Illustrative occupancy. Shrubs favour openings within
            // woodland but can persist under a fully occupied overstory.
            let probability = match claim {
                Claim::Shrub => canopy * (0.22 + 0.85 * (1. - canopy)) * moisture,
                Claim::Fern => 0.56 * canopy * moisture * (0.58 + 0.42 * moisture),
                Claim::Stick => 0.26 * canopy,
                Claim::Litter => 0.95 * canopy,
            };
            Trial {
                id,
                claim,
                uv: [crate::draw(id, 1), crate::draw(id, 2)],
                draw: crate::draw(id, 3),
                probability,
            }
        }))
    }
}

#[cfg(test)]
mod forest_tests {
    use super::*;
    #[test]
    fn shelter_and_moisture_shift_the_balance() {
        let ratio = |moisture, distance| {
            let trials = ForestFloor::generate(
                42,
                ForestSite {
                    canopy: 0.7,
                    moisture,
                },
            )
            .unwrap();
            let chance = |claim| {
                trials
                    .iter()
                    .find(|t| t.claim == claim)
                    .unwrap()
                    .resolve(distance, 0.2, 10., 0.05, 0.)
                    .0
            };
            chance(Claim::Fern) / chance(Claim::Shrub)
        };
        assert!(ratio(1., 1.) > 1.);
        assert!(ratio(1., 4.) < 1.);
        assert!(ratio(0.2, 1.) < ratio(1., 1.));
    }

    #[test]
    fn opening_changes_eligibility_without_moving_recruits() {
        let trials = |canopy| {
            ForestFloor::generate(
                42,
                ForestSite {
                    canopy,
                    moisture: 0.8,
                },
            )
            .unwrap()
        };
        let full = trials(1.);
        let gap = trials(0.6);
        assert!(full[0].probability > 0. && gap[0].probability > full[0].probability);
        assert!(gap[2].probability < full[2].probability);
        for ((a, b), bare) in full.iter().zip(gap).zip(trials(0.)) {
            assert_eq!((a.id, a.uv, a.draw), (b.id, b.uv, b.draw));
            assert_eq!(bare.probability, 0.);
        }
    }
}

impl Trial {
    /// A living crown both shelters recruits and supplies surface
    /// material. Limit the local approximation to its estimated reach.
    pub fn resolve(
        &self,
        distance: f64,
        trunk_radius: f64,
        height: f64,
        radius: f64,
        damage: f64,
    ) -> (f64, f64, &'static str) {
        // Estimate local interception from the nearest occupied crown.
        // Both forms tolerate shade. Ferns favour sheltered, moist soil.
        let shade = (1. - (distance / (0.32 * height)).powi(2)).clamp(0., 1.) * (1. - 0.5 * damage);
        let probability = self.probability
            * match self.claim {
                Claim::Shrub => 1. - 0.35 * shade,
                Claim::Fern => 0.25 + 0.75 * shade,
                Claim::Stick => 0.4 + 0.6 * damage,
                _ => 1.,
            };
        let reason = if distance <= trunk_radius + radius {
            "trunk_contact"
        } else if distance > 0.48 * height {
            "beyond_crown"
        } else if self.draw >= probability {
            "forest_draw"
        } else {
            "admitted"
        };
        (probability, shade, reason)
    }
}

impl ForestSite {
    /// A dry wash can shelter the same woody recruit as a tree. Use the
    /// existing community response to light, rooting and the liquid season.
    /// Relief can concentrate sparse brush, never create viability.
    pub fn wash_probability(self, shelter: f64, density: f64) -> Result<f64, Invalid> {
        let canopy = fraction("canopy", self.canopy)?;
        let available = (canopy + fraction("density", density)?).min(1.);
        let moisture = fraction("moisture", self.moisture)?;
        Ok(0.72
            * fraction("shelter", shelter)?
            * available
            * (moisture / 0.17).min(1.)
            * (1. - 0.85 * canopy))
    }
}

#[test]
fn wash_requires_viable_ground() {
    let open = ForestSite {
        moisture: 0.15,
        canopy: 0.,
    };
    assert!(open.wash_probability(1., 0.8).unwrap() > 0.4);
    assert_eq!(open.wash_probability(0., 1.).unwrap(), 0.);
    assert_eq!(open.wash_probability(1., 0.).unwrap(), 0.);
    assert_eq!(
        ForestSite {
            moisture: 0.,
            ..open
        }
        .wash_probability(1., 1.)
        .unwrap(),
        0.
    );
}
