//! A mature stand can spread into open microsites around surviving founders.
//! Cover already includes climate and rooting limits. Do not use raw water
//! as an independent survival probability again for established perennials.
use splat_provider::{fraction, Invalid, Provider};

pub struct Sward;

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub moisture: f64,
    pub ground: f64,
    pub canopy: f64,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Stand {
    /// Dimensionless growth input to the reference meadow envelope.
    pub vigour: f64,
    /// Fraction of available root proposals to try before contacts.
    pub density: f64,
}

impl Provider for Sward {
    const NAME: &'static str = "botanist.sward";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = Stand;

    fn generate(_seed: u64, site: Site) -> Result<Stand, Invalid> {
        let water = fraction("moisture", site.moisture)?;
        let ground = fraction("ground", site.ground)?;
        let open = 1. - fraction("canopy", site.canopy)?;
        if water == 0. || ground == 0. {
            return Ok(Stand {
                vigour: 0.,
                density: 0.,
            });
        }
        // Illustrative water response of established grasses. Open sky
        // allows two additional chances to reach an unoccupied site.
        // In closed shade retain the original trials and growth envelope.
        let spread = open * open;
        let available = water * 1.03 / (water + 0.03);
        Ok(Stand {
            vigour: water + spread * (available - water),
            density: ground + spread * (1. - ground) * ground * (2. - ground),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn surviving_grass_spreads_only_into_open_ground() {
        let site = Site {
            moisture: 0.06,
            ground: 0.13,
            canopy: 0.,
        };
        let run = |s| Sward::generate(123, s).unwrap();
        let open = run(site);
        let shade = run(Site {
            canopy: 0.5,
            ..site
        });
        let closed = run(Site { canopy: 1., ..site });
        assert_eq!(
            closed,
            Stand {
                vigour: 0.06,
                density: 0.13
            }
        );
        assert!(open.density > shade.density && shade.density > closed.density);
        assert!(open.vigour > shade.vigour && shade.vigour > closed.vigour);
        for s in [
            Site {
                moisture: 0.,
                ..site
            },
            Site { ground: 0., ..site },
        ] {
            assert_eq!(
                run(s),
                Stand {
                    vigour: 0.,
                    density: 0.
                }
            );
        }
        assert_eq!(
            run(Site {
                moisture: 1.,
                ground: 1.,
                ..site
            }),
            Stand {
                vigour: 1.,
                density: 1.
            }
        );
        assert!(Sward::generate(
            0,
            Site {
                canopy: f64::NAN,
                ..site
            }
        )
        .is_err());
    }
}
