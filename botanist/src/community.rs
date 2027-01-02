//! Illustrative competition for a seasonally wet, rooted plant community.
//! All fractions describe a fixed survey cell before drawing or thinning.
use crate::lineage::Form;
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
    /// Liquid-season mean at the ground. Sterile and frozen sites may omit it.
    pub temperature_k: Option<f64>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct Cover {
    pub density: f64,
    pub vigour: f64,
    pub canopy: f64,
    pub crown_slots: u64,
    pub crown_mix: Option<CrownMix>,
}

/// Illustrative crown probabilities conditional on a surviving tree.
/// The intermediate form peaks in the overlap. Use a separate draw
/// from density and pose so a climate change can preserve root identity.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct CrownMix {
    pub pole: f64,
    pub compact: f64,
    pub branching: f64,
}

impl CrownMix {
    fn at(temperature_k: f64) -> Self {
        let t = ((temperature_k - 278.) / 23.).clamp(0., 1.);
        let smooth = |x: f64| x * x * (3. - 2. * x);
        let warm = smooth(t);
        let cool = 1. - warm;
        // Spreading lineages belong to the warm guild. Ease them in
        // between the cool quartile and the midpoint of the same season
        // range. Rounded crowns absorb their share on colder ground.
        let pole = 0.04 + 0.8 * cool * cool;
        let branching = (0.04 + 0.8 * warm * warm) * smooth((4. * t - 1.).clamp(0., 1.));
        Self {
            pole,
            compact: 1. - pole - branching,
            branching,
        }
    }

    pub fn form(self, root: u64) -> Form {
        let u = crate::draw(root, 5);
        if u < self.pole {
            Form::Pole
        } else if u < self.pole + self.compact {
            Form::Compact
        } else {
            Form::Branching
        }
    }
}

impl Provider for Community {
    const NAME: &'static str = "botanist.community";
    const REVISION: u32 = 3;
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
        let crown_mix = match p.temperature_k {
            Some(k) if k.is_finite() && k > 0. => Some(CrownMix::at(k)),
            None if canopy == 0. => None,
            _ => return Err(Invalid("temperature_k")),
        };
        Ok(Cover {
            density: grass.density * (1. - canopy),
            vigour: grass.vigour,
            canopy,
            crown_mix,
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
            crown_mix: Some(CrownMix::at(290.)),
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
    fn physical_cells_share_canopy_and_scale_with_area() {
        let mut cover = Cover {
            density: 0.,
            vigour: 1.,
            canopy: 1.,
            crown_mix: Some(CrownMix::at(290.)),
            crown_slots: CROWN_SLOTS,
        };
        for pitch in [8., 9.8, 14.73, 16., 24., 32., 50.] {
            let trees: Vec<_> = roots_at_pitch(42, &cover, true, pitch).collect();
            assert_eq!(trees.len() as u64, crown_slots(pitch));
            assert_eq!(
                trees,
                roots_at_pitch(42, &cover, false, pitch).collect::<Vec<_>>()
            );
            if pitch == 16. {
                assert_eq!(trees, roots(42, &cover, true).collect::<Vec<_>>());
            }
        }
        cover.density = 1.;
        cover.canopy = 0.;
        for pitch in [8., 16., 24., 32.] {
            let roots = roots_at_pitch(17, &cover, false, pitch).count();
            assert_eq!(roots, (pitch.min(24.).powi(2) / 2.) as usize);
        }
    }
    #[test]
    fn season_selects_the_canopy_without_moving_roots() {
        let site = Conditions {
            moisture: 0.6,
            rooting: 0.9,
            liquid: 1.,
            light: 180.,
            established: true,
            temperature_k: None,
        };
        assert!(Community::generate(42, site).is_err());
        assert!(Community::generate(42, Conditions { liquid: 0., ..site })
            .unwrap()
            .crown_mix
            .is_none());
        let covers = [278., 289.5, 301.].map(|k| {
            Community::generate(
                42,
                Conditions {
                    temperature_k: Some(k),
                    ..site
                },
            )
            .unwrap()
        });
        for (i, c) in covers.iter().enumerate() {
            let mix = c.crown_mix.unwrap();
            assert!((mix.pole + mix.compact + mix.branching - 1.).abs() < 1e-12);
            let mut counts = [0; 3];
            for seed in 0..64 {
                let seed = crate::mix(seed);
                let trees = roots(seed, c, true).collect::<Vec<_>>();
                assert_eq!(trees, roots(seed, &covers[0], true).collect::<Vec<_>>());
                for (id, _, _, _, _) in trees {
                    counts[mix.form(id) as usize - 1] += 1;
                }
            }
            if i == 0 {
                assert_eq!(counts[2], 0);
                assert!(counts[1] > 0);
            } else {
                assert!(counts.iter().all(|&n| n > 0));
            }
            assert!(counts[i] * 100 > counts.iter().sum::<usize>() * if i == 1 { 42 } else { 75 });
        }
        assert_eq!(CrownMix::at(279.04).branching, 0.);
        let mut last = 0.;
        for k in 2780..=3010 {
            let mix = CrownMix::at(f64::from(k) / 10.);
            assert!(mix.compact >= 0. && mix.branching >= last);
            assert!(mix.branching - last < 0.02);
            last = mix.branching;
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
            temperature_k: Some(290.),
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
    roots_at_pitch(seed, cover, woody_only, 16.)
}

/// Scale the proposal lattice, keeping metre-scale contacts and the same
/// canopy in a coarse survey and a full cell. Limit work on large worlds.
fn grid(pitch_m: f64, nx: u64, nz: u64) -> (u64, u64) {
    let count = |n: u64| (n as f64 * pitch_m / 16.).round().clamp(1., (2 * n) as f64) as u64;
    (count(nx), count(nz))
}

pub fn crown_slots(pitch_m: f64) -> u64 {
    let (x, z) = grid(pitch_m, 4, 3);
    x * z
}

pub fn roots_at_pitch(
    seed: u64,
    cover: &Cover,
    woody_only: bool,
    pitch_m: f64,
) -> impl Iterator<Item = (u64, bool, f64, f64, f64)> + '_ {
    let (cx, cz) = grid(pitch_m, 4, 3);
    // Leave space for minerals and the 4096 near draws on a 32768-record page.
    let (gx, gz) = grid(pitch_m.min(24.), 16, 8);
    let crowns = cx * cz;
    let canopy = cover.canopy;
    let density = cover.density;
    let mut trees = Vec::new();
    (0..if woody_only { crowns } else { crowns + gx * gz }).filter_map(move |i| {
        let woody = i < crowns;
        let id = crate::mix(seed.wrapping_add(i));
        if crate::draw(id, 1) >= if woody { canopy } else { density } {
            return None;
        }
        let (slot, nx, nz) = if woody {
            (i, cx, cz)
        } else {
            (i - crowns, gx, gz)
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
            .any(|&(u, v)| (x - u).hypot(z - v) < 0.55 / pitch_m)
        {
            return None;
        }
        Some((id, woody, x, z, 360. * crate::draw(id, 4)))
    })
}
