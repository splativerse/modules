//! Vegetative repeats from established grass founders. The caller
//! resolves substrate and occupancy in the surrounding field.
use super::mix;
use serde::Serialize;
use splat_provider::{fraction, Invalid, Provider};

// A JS client must be able to pass a full-width identity back as decimal text.
fn founder_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    use serde::Deserialize;
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Id {
        Number(u64),
        Decimal(String),
    }
    match Id::deserialize(d)? {
        Id::Number(n) => Ok(n),
        Id::Decimal(s) => s.parse().map_err(serde::de::Error::custom),
    }
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Founder {
    #[serde(deserialize_with = "founder_id")]
    pub id: u64,
    /// Horizontal coordinates relative to the square's centre in metres.
    pub x: f64,
    pub y: f64,
    pub reach_m: f64,
    pub water: f64,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub side_m: f64,
    /// Fraction of the full trial sequence, equivalent to grassDensity / 150.
    pub density: f64,
    pub founders: Vec<Founder>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Repeat {
    pub id: u64,
    pub source_id: u64,
    /// Horizontal coordinates relative to the square's centre in metres.
    pub x: f64,
    pub y: f64,
    /// Rotation about the vertical axis in radians.
    pub turn: f64,
    /// Establishment draw and full-density threshold before shuffling.
    pub draw: f64,
    pub probability: f64,
}

// Studies plantae/src/grow.js randomStream. Keep this crate independent
// of the growth implementation. Only the two placement streams use it.
pub(super) fn stream(mut seed: u32) -> impl FnMut() -> f64 {
    move || {
        seed = seed.wrapping_add(0x6d2b79f5);
        let mut t = (seed ^ (seed >> 15)).wrapping_mul(seed | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

pub struct GrassRepeats;

impl Provider for GrassRepeats {
    const NAME: &'static str = "botanist.grass_repeats";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = Vec<Repeat>;

    fn generate(owner: u64, mut site: Site) -> Result<Vec<Repeat>, Invalid> {
        let seed = owner as u32 ^ ((owner >> 32) as u32).wrapping_mul(0x9e3779b9);
        let mut candidates = candidates(owner, &mut site)?;
        // botanist/src/space.js populate(): take a shuffled prefix of
        // full-density candidates before any local rejections.
        let count = (candidates.len() as f64 * site.density).round() as usize;
        let mut rng = stream(seed ^ 0xfca513);
        for i in 0..count {
            let j = i + (rng() * (candidates.len() - i) as f64) as usize;
            candidates.swap(i, j);
        }
        candidates.truncate(count);
        Ok(candidates)
    }
}

/// Apply the stand's density to the stable draw of each cell. Unlike
/// the fixed-budget survey, admitted locations survive a density increase.
pub fn stand_repeats(owner: u64, mut site: Site) -> Result<Vec<Repeat>, Invalid> {
    let mut result = candidates(owner, &mut site)?;
    result.retain(|r| r.draw < site.density * r.probability);
    Ok(result)
}

fn candidates(owner: u64, site: &mut Site) -> Result<Vec<Repeat>, Invalid> {
    fraction("density", site.density)?;
    if !site.side_m.is_finite() || site.side_m <= 0. {
        return Err(Invalid("side_m"));
    }
    // Canonical order fixes both accumulation and nearest-parent ties.
    site.founders.sort_unstable_by_key(|f| f.id);
    if site.founders.windows(2).any(|p| p[0].id == p[1].id) {
        return Err(Invalid("duplicate founder"));
    }
    for f in &site.founders {
        if !f.x.is_finite() || !f.y.is_finite() {
            return Err(Invalid("founder position"));
        }
        if !f.reach_m.is_finite() || f.reach_m <= 0. {
            return Err(Invalid("reach_m"));
        }
        fraction("water", f.water)?;
    }
    if site.founders.is_empty() || site.density == 0. {
        return Ok(Vec::new());
    }
    let seed = owner as u32 ^ ((owner >> 32) as u32).wrapping_mul(0x9e3779b9);
    Ok(grass_patch(owner, seed, site))
}
// plantae/src/prairie.js grassPatch at full density, without canRoot.
// Keep cells crossing an owner edge for the common occupancy resolver.
fn grass_patch(owner: u64, seed: u32, site: &Site) -> Vec<Repeat> {
    let mean = |f: fn(&Founder) -> f64| {
        site.founders.iter().map(f).sum::<f64>() / site.founders.len() as f64
    };
    let area = mean(|f| f.reach_m.powi(2));
    let vigor = (mean(|f| f.water) * 2.8).min(1.);
    let side = site.side_m;
    let cells = (20. * side.powi(2) / area).sqrt().ceil().min(28.) as u64;
    let grid = mix(owner ^ 0x6772617373000000);
    let mut rng = stream(seed ^ 0x764a3b);
    let mut spots = Vec::new();
    for i in 0..cells {
        for j in 0..cells {
            let u = (i as f64 + rng()) / cells as f64;
            let v = (j as f64 + rng()) / cells as f64;
            let x = side * (u - 0.5);
            let y = side * (v - 0.5);
            let turn = rng() * std::f64::consts::TAU;
            let draw = rng();
            let a = x + (rng() - 0.5) * 0.16 * side;
            let b = y + (rng() - 0.5) * 0.16 * side;
            let openness = 0.78 + 0.22 * (17. * u + (18. * v).sin()).cos() * (12. * v).sin();
            let probability = vigor * openness;
            if draw >= probability {
                continue;
            }
            let distance = |f: &Founder| (a - f.x).powi(2) + (b - f.y).powi(2);
            let source = site
                .founders
                .iter()
                .min_by(|p, q| distance(p).total_cmp(&distance(q)))
                .unwrap();
            // Five bits per coordinate and grid size. Identity precedes
            // the shuffle, density truncation and occupancy tests.
            let cell = (cells << 10) | (i << 5) | j;
            spots.push(Repeat {
                id: mix(grid ^ cell),
                source_id: source.id,
                x,
                y,
                turn,
                draw,
                probability,
            });
        }
    }
    spots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(density: f64) -> Site {
        Site {
            side_m: 2.,
            density,
            founders: vec![
                Founder {
                    id: 0,
                    x: -0.45,
                    y: 0.2,
                    reach_m: 0.28,
                    water: 0.3,
                },
                Founder {
                    id: 1,
                    x: 0.55,
                    y: -0.2,
                    reach_m: 1.25,
                    water: 0.65,
                },
            ],
        }
    }

    #[test]
    fn study_shuffle_and_nearest_parent() {
        // Node, Studies aa54ea8, grassDensity 0, 50, 100, 150.
        let run = |density| GrassRepeats::generate(1729, site(density)).unwrap();
        let all = run(1.);
        assert_eq!(all.len(), 79);
        assert!(run(0.).is_empty());
        assert_eq!(run(1. / 3.), all[..26]);
        assert_eq!(run(2. / 3.), all[..53]);
        for (count, first_parent, x, y, turn) in [
            (
                26,
                15,
                -0.3327327374368906,
                0.30641420292668053,
                5.354713041725787,
            ),
            (
                53,
                32,
                -0.7393154790159315,
                -0.3670144443400204,
                3.241902558802837,
            ),
            (
                79,
                44,
                0.8816772744990886,
                0.6163521905429661,
                2.6115047264427615,
            ),
        ] {
            assert_eq!(
                all[..count].iter().filter(|p| p.source_id == 0).count(),
                first_parent
            );
            let p = &all[count - 1];
            assert_eq!((p.x, p.y, p.turn), (x, y, turn));
        }
        let mut reversed = site(1.);
        reversed.founders.reverse();
        assert_eq!(GrassRepeats::generate(1729, reversed).unwrap(), all);
        let ids: std::collections::HashSet<_> = all.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), all.len());
        for seed in [1728, 1729 + (1 << 32)] {
            let other = GrassRepeats::generate(seed, site(1.)).unwrap();
            assert!(other.iter().all(|p| !ids.contains(&p.id)));
        }
        assert!(all.iter().all(|p| p.draw < p.probability));
        assert!(all.iter().any(|p| p.x.abs().max(p.y.abs()) + 0.045 > 1.));
    }

    #[test]
    fn empty_dry_and_invalid_sites_are_distinct() {
        let run = |s| GrassRepeats::generate(20, s);
        let mut s = site(1.);
        for f in &mut s.founders {
            f.water = 0.;
        }
        assert!(run(s).unwrap().is_empty());
        let mut s = site(1.);
        s.founders.clear();
        assert!(run(s).unwrap().is_empty());
        let mut s = site(1.);
        s.founders[1].id = s.founders[0].id;
        assert_eq!(run(s), Err(Invalid("duplicate founder")));
        assert_eq!(run(site(f64::NAN)), Err(Invalid("density")));
    }
}
