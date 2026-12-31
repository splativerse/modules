//! Illustrative competition for a seasonally wet, rooted plant community.
//! All fractions describe a fixed survey cell before drawing or thinning.
use crate::sward::{Site, Sward};
use splat_provider::{fraction, Invalid, Provider};

pub struct Community;
pub const CROWN_SLOTS: u64 = 12;

#[derive(serde::Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Conditions {
    pub moisture: f64,
    pub rooting: f64,
    pub liquid: f64,
    pub light: f64,
    pub established: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct Cover {
    pub density: f64,
    pub vigour: f64,
    pub canopy: f64,
    pub crown_slots: u64,
}

impl Provider for Community {
    const NAME: &'static str = "botanist.community";
    const REVISION: u32 = 1;
    type Input = Conditions;
    type Output = Cover;

    fn generate(seed: u64, p: Conditions) -> Result<Cover, Invalid> {
        let water = fraction("moisture", p.moisture)?;
        let roots = fraction("rooting", p.rooting)?;
        let season = fraction("liquid", p.liquid)?;
        if !p.light.is_finite() || p.light < 0. {
            return Err(Invalid("light"));
        }
        let support = if p.established {
            roots * season.sqrt() * (p.light / 80.).min(1.)
        } else {
            0.
        };
        // Perennial grass establishes with less water than woody recruits.
        // Both get the same soil and season. Apply competition once, before
        // turning cover into counts, so a thin crown cannot buy extra roots.
        let woody = support * ((water - 0.10) / 0.35).clamp(0., 1.);
        let grass = Sward::generate(
            seed,
            Site {
                moisture: water,
                ground: support * (water / 0.22).min(1.),
                canopy: woody,
            },
        )?;
        let canopy = woody * (1. - grass.density * (1. - woody));
        Ok(Cover {
            density: grass.density * (1. - canopy),
            vigour: grass.vigour,
            canopy,
            crown_slots: CROWN_SLOTS,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canopy_is_stable_with_or_without_ground_detail() {
        let cover = Cover {
            density: 0.55,
            vigour: 0.7,
            canopy: 0.4,
            crown_slots: CROWN_SLOTS,
        };
        let full: Vec<_> = roots(42, &cover, false).collect();
        let trees: Vec<_> = roots(42, &cover, true).collect();
        assert!(!trees.is_empty() && trees.len() < full.len());
        assert_eq!(
            trees,
            full.iter().copied().filter(|r| r.1).collect::<Vec<_>>()
        );
        for (i, a) in full.iter().enumerate() {
            assert!((0.0..1.).contains(&a.2) && (0.0..1.).contains(&a.3));
            for b in &full[..i] {
                assert_ne!(a.0, b.0);
                let gap = if a.1 != b.1 { 0.55 } else { 0.1 };
                assert!((a.2 - b.2).hypot(a.3 - b.3) * 16. >= gap);
            }
        }
    }
    #[test]
    fn open_ground_shade_and_limits() {
        let site = Conditions {
            moisture: 0.065,
            rooting: 1.,
            liquid: 1.,
            light: 200.,
            established: true,
        };
        let resolve = |s| Community::generate(42, s).unwrap();
        let grass = resolve(site);
        assert!(grass.density > 0.5 && grass.canopy == 0.);
        let forest = resolve(Conditions {
            moisture: 0.7,
            ..site
        });
        assert!(forest.canopy > 0.9 && forest.density < 0.1);
        for p in [
            Conditions { light: 0., ..site },
            Conditions {
                established: false,
                ..site
            },
            Conditions { liquid: 0., ..site },
            Conditions {
                moisture: 0.,
                ..site
            },
            Conditions {
                rooting: 0.,
                ..site
            },
        ] {
            let c = resolve(p);
            assert_eq!(c.density + c.canopy, 0.);
        }
        for step in 0..=50 {
            let c = resolve(Conditions {
                moisture: step as f64 / 50.,
                ..site
            });
            assert!(c.canopy + c.density <= 1.);
        }
    }
}

// One conservative crown per growing area and one clump per ground slot.
// Jitter inside strata leaves a 10 cm minimum gap across folded edges.
// Cover varies continuously, while each draw retains a stable owner.
pub fn roots(
    seed: u64,
    cover: &Cover,
    woody_only: bool,
) -> impl Iterator<Item = (u64, bool, f64, f64, f64)> + '_ {
    let canopy = cover.canopy;
    let density = cover.density;
    let mut trees = Vec::new();
    (0..if woody_only {
        CROWN_SLOTS
    } else {
        CROWN_SLOTS + 128
    })
        .filter_map(move |i| {
            let woody = i < CROWN_SLOTS;
            let id = crate::mix(seed.wrapping_add(i));
            if crate::draw(id, 1) >= if woody { canopy } else { density } {
                return None;
            }
            let (slot, nx, nz) = if woody {
                (i, 4, 3)
            } else {
                (i - CROWN_SLOTS, 16, 8)
            };
            let axis = |index: u64, count: u64, channel| {
                (index as f64 + 0.1 + 0.8 * crate::draw(id, channel)) / count as f64
            };
            let x = axis(slot % nx, nx, 2);
            let z = axis(slot / nx, nz, 3);
            if woody {
                trees.push((x, z));
            } else if trees
                .iter()
                .any(|&(u, v)| (x - u).hypot(z - v) < 0.55 / 16.)
            {
                return None;
            }
            Some((id, woody, x, z, 360. * crate::draw(id, 4)))
        })
}
