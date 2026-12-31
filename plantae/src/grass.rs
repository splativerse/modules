//! Mature prairie shoot and crown envelopes, Studies aa54ea8.
use super::organ::{self, Blade, Organs};
use super::{around, energy, fold_seed, shoot, unit, Stream, Vector, TURN};
use serde::Serialize;
use splat_provider::{fraction, Invalid, Provider};
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Grass {
    Grama,
    Buffalograss,
    Bunchgrass,
    LittleBluestem,
    WesternWheatgrass,
    BigBluestem,
    Switchgrass,
    Indiangrass,
    Perennial,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct GrassGrowth {
    /// Highest primary shoot tip. The crown also includes leaf tips.
    pub height_m: f64,
    /// Protected base radius.
    pub radius_m: f64,
    /// Potential primary axis length after the water response.
    pub reach_m: f64,
    pub crown_height_m: f64,
    pub crown_radius_m: f64,
    pub shoots: usize,
    pub leaves: usize,
}

pub struct GrassEnvelope;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub moisture: f64,
    pub form: Grass,
}

impl Provider for GrassEnvelope {
    const NAME: &'static str = "plantae.grass";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = GrassGrowth;

    fn generate(owner: u64, site: Site) -> Result<GrassGrowth, Invalid> {
        Ok(grow_grass(
            owner,
            fraction("moisture", site.moisture)?,
            site.form,
        ))
    }
}

// grow.js leaf geometry and season.js applyCondition() before ageing.
// Sharing the stream keeps envelope queries and detailed growth in sync.
fn measure_blades(
    growth: &mut GrassGrowth,
    points: &[Vector; 19],
    rng: &mut Stream,
    turn: f64,
    (spread, blade, length): (f64, f64, f64),
    mut organs: Option<&mut Organs>,
    count: usize,
) {
    for k in 0..count {
        let f = 0.02 + 0.85 * ((k + 1) as f64 / count as f64).powf(1.65);
        let j = (18.0 * f).ceil() as usize;
        let origin = points[j];
        let tangent = unit(std::array::from_fn(|i| origin[i] - points[j - 1][i]));
        let angle = (1.46 - 0.94 * f) * (0.78 + 0.4 * rng.draw());
        let mut dir = unit(around(tangent, angle, turn + PI * k as f64));
        dir[1] = dir[1].max(-0.38);
        dir = unit(dir);
        dir[1] = dir[1].max(0.96 - 0.76 * spread);
        dir = unit(dir);
        let rotation = (rng.draw() - 0.5) * 1.48;
        let len = length * ((0.65 + 0.58 * rng.draw()) * (1.24 - 0.5 * f));
        let brightness = 0.28 + rng.draw() * 0.73 + f * 0.24;
        let tint = 0.09 * f.powi(3) * rng.draw();
        let bend = (0.18 + 0.39 * rng.draw()) * (1.0 - 0.17 * 0.7);
        let twist = rng.draw() * 2. - 1.;
        if let Some(out) = organs.as_deref_mut() {
            out.blades.push(Blade {
                origin,
                dir,
                side: organ::side(dir, rotation),
                len,
                half: (0.002 + blade * 0.019).min(len * (0.008 + 0.056 * blade)),
                brightness,
                tint,
                bend,
                twist,
            });
        }
        growth.include([
            origin[0] + len * dir[0],
            origin[1] + len * (dir[1] - bend),
            origin[2] + len * dir[2],
        ]);
    }
    growth.leaves += count;
}

impl GrassGrowth {
    fn include(&mut self, [x, height, z]: Vector) {
        self.crown_height_m = self.crown_height_m.max(height);
        self.crown_radius_m = self.crown_radius_m.max(x.hypot(z));
    }
}

/// Grow a base form at a resolved water index in [0, 1]. The site
/// defaults match the pilot. No climate selection or lineage variation.
pub fn grow_grass(seed: u64, moisture: f64, form: Grass) -> GrassGrowth {
    grow(seed, moisture, form, true)
}

// The pilot consumes primary tips and bases only. Skip leaf tangents
// and radial distances unless a caller needs the full crown.
pub(super) fn grow(seed: u64, moisture: f64, form: Grass, crown: bool) -> GrassGrowth {
    develop(seed, energy(moisture), form, crown, None)
}

/// Materialize organs once per founder. Input light is the fraction of
/// incident daylight reaching its crown after neighbour occlusion.
pub fn seed_grass(
    seed: u64,
    moisture: f64,
    transmission: f64,
    form: Grass,
) -> Result<(GrassGrowth, Organs), Invalid> {
    let water = fraction("moisture", moisture)?;
    let light = fraction("transmission", transmission)?;
    let daylight = 900. * (0.27 * 0.87 + 0.30 * 0.46 + 0.31 + 0.12 * 0.12);
    let available = energy(water) * (light * (daylight + 310.) / (daylight * light + 310.)).sqrt();
    let mut organs = Organs::default();
    let growth = develop(seed, available, form, true, Some(&mut organs));
    organs.ripen(fold_seed(seed), growth.reach_m);
    Ok((growth, organs))
}

fn develop(
    seed: u64,
    energy: f64,
    form: Grass,
    crown: bool,
    mut organs: Option<&mut Organs>,
) -> GrassGrowth {
    // botanist/src/model.js form traits over the Prairie grass preset.
    let (stature, habit, spread, blade): (f64, f64, f64, f64) = match form {
        Grass::Grama => (0.32, 0.25, 0.70, 0.11),
        Grass::Buffalograss => (0.16, 0.15, 0.89, 0.13),
        Grass::Bunchgrass => (0.37, 0.20, 0.44, 0.18),
        Grass::LittleBluestem => (0.92, 0.36, 0.44, 0.17),
        Grass::WesternWheatgrass => (0.64, 0.29, 0.44, 0.19),
        Grass::BigBluestem => (2.10, 0.41, 0.44, 0.23),
        Grass::Switchgrass => (1.50, 0.35, 0.68, 0.24),
        Grass::Indiangrass => (1.85, 0.42, 0.44, 0.21),
        Grass::Perennial => (1.10, 0.31, 0.44, 0.18),
    };

    let reach = stature * (0.12 + 0.88 * energy);
    let shoots = 1 + (31.0 * (1.0 - habit).powi(2)).round() as usize;
    let count = ((5.0 + energy * 8.0) * (1.37 - 0.52 * blade)).round() as usize;
    let mut growth = GrassGrowth {
        height_m: 0.,
        radius_m: (0.028 * reach).max(0.003),
        reach_m: reach,
        crown_radius_m: 0.,
        crown_height_m: 0.,
        shoots,
        leaves: 0,
    };
    let mut rng = Stream(fold_seed(seed));
    let phase = rng.draw() * TAU;
    for i in 0..shoots {
        let angle = phase + 2.39996323 * i as f64;
        let tilt = 0.95 * (1.0 - habit) * (0.32 + 0.73 * spread) * (0.56 + 0.58 * rng.draw());
        let length = reach
            * if i == 0 {
                1.0
            } else {
                0.53 + 0.49 * rng.draw()
            };
        let origin = match form {
            Grass::Buffalograss | Grass::WesternWheatgrass => [
                (i as f64 - (shoots - 1) as f64 / 2.0) * 0.061 * reach,
                if form == Grass::Buffalograss {
                    0.012
                } else {
                    -0.03
                } * reach,
                0.028 * (phase + i as f64 * 1.4).sin() * reach,
            ],
            _ => [0.; 3],
        };
        let mut axis = Stream(rng.next());
        let turn = axis.draw() * TURN + phase;
        let points = shoot(angle, tilt, length, &mut axis, Some(habit), origin);
        growth.height_m = growth.height_m.max(points[18][1]);
        if !crown {
            continue;
        }
        if let Some(out) = organs.as_deref_mut() {
            out.shoots.push(points);
        }
        for point in points {
            growth.include(point);
        }
        // The shoot-relative blade length always dominates the minimum
        // for these unbranched grasses (shoot >= 0.53 * reach).
        measure_blades(
            &mut growth,
            &points,
            &mut axis,
            turn,
            (spread, blade, length * (0.32 + 0.36 * blade)),
            organs.as_deref_mut(),
            count,
        );
    }
    if crown {
        growth.crown_radius_m = (0.05 * reach).max(0.76 * growth.crown_radius_m);
    }
    growth
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pilot_matches_perennial_across_water_levels() {
        for seed in [0, 1, 1 << 32, u64::MAX] {
            for moisture in [0., 0.5, 1.] {
                let pilot = crate::grow(seed, moisture);
                let grass = grow_grass(seed, moisture, Grass::Perennial);
                let flower = crate::grow_flower(seed, moisture);
                assert_eq!(pilot.tuft_height_m, grass.height_m);
                assert_eq!(pilot.tuft_radius_m, grass.radius_m);
                assert_eq!(pilot.tuft_shoots, grass.shoots);
                assert_eq!(pilot.flower_tip_m, flower.tip_m);
                assert_eq!(pilot.bloom_size_m, flower.bloom_size_m);
            }
        }
        let site = Site {
            form: Grass::Grama,
            moisture: f64::NAN,
        };
        assert_eq!(GrassEnvelope::generate(0, site), Err(Invalid("moisture")));
    }

    #[test]
    fn primary_shoots_and_crowns_match_studies() {
        // Studies aa54ea8, Node, seed 1729, wetness 27.5 on loam.
        // Crown includes blade endpoints; shoot count excludes runners.
        for (form, shoots, tip, crown_radius, crown_height) in [
            (
                Grass::Grama,
                18,
                0.18479726047663841,
                0.09627821708228895,
                0.19047910595584425,
            ),
            (
                Grass::Buffalograss,
                23,
                0.09112202740172785,
                0.10092632618671538,
                0.10036187507750857,
            ),
            (
                Grass::Bunchgrass,
                21,
                0.21314884399055564,
                0.12626082605099456,
                0.2253393304604785,
            ),
            (
                Grass::LittleBluestem,
                14,
                0.5323818609255514,
                0.2907140132886784,
                0.5541220713081784,
            ),
            (
                Grass::WesternWheatgrass,
                17,
                0.3567378470115941,
                0.28686406713980084,
                0.3744986987935489,
            ),
            (
                Grass::BigBluestem,
                12,
                1.2205132509439205,
                0.49091425402363315,
                1.2760730331522185,
            ),
            (
                Grass::Switchgrass,
                14,
                0.871684025132363,
                0.5099810272235078,
                0.9026229224024271,
            ),
            (
                Grass::Indiangrass,
                11,
                1.0759427270576207,
                0.42506702372270705,
                1.1213671437889983,
            ),
            (
                Grass::Perennial,
                16,
                0.6339256861826931,
                0.2811560041605039,
                0.6627334230932785,
            ),
        ] {
            let g = GrassEnvelope::generate(
                1729,
                Site {
                    form,
                    moisture: 0.5,
                },
            )
            .unwrap();
            assert_eq!((g.shoots, g.leaves), (shoots, shoots * 12));
            assert!((g.height_m - tip).abs() < 1e-12, "{form:?}: {g:?}");
            assert!(
                (g.crown_radius_m - crown_radius).abs() < 1e-12,
                "{form:?}: {g:?}"
            );
            assert!(
                (g.crown_height_m - crown_height).abs() < 1e-12,
                "{form:?}: {g:?}"
            );
        }
    }
}
