//! Two mature, unbranched meadow forms from Studies aa54ea8.
//! The envelope follows primary shoot tips. The mesh module illustrates
//! leaves and petals. Life cycle, wind and crown silhouettes remain open.

use serde::Serialize;
pub mod mesh;

/// Heights end at the shoot tip. Radii reserve ground at the base.
#[derive(Debug, Serialize, PartialEq)]
pub struct Growth {
    pub tuft_height_m: f64,
    pub flower_height_m: f64,
    pub tuft_radius_m: f64,
    pub flower_radius_m: f64,
    pub tuft_shoots: usize,
    /// Local x, y and height above the root, in metres.
    pub flower_tip_m: [f64; 3],
    pub bloom_size_m: f64,
}

// plantae/src/grow.js randomStream, with wrapping arithmetic. Keep the
// original 32-bit seed range exact and fold in the pilot's upper word.
struct Stream(u32);

impl Stream {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(s | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    fn draw(&mut self) -> f64 {
        f64::from(self.next()) / 4294967296.0
    }
}

type Vector = [f64; 3];

fn cross([a, b, c]: Vector, [x, y, z]: Vector) -> Vector {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}

fn unit(v: Vector) -> Vector {
    let length = v.iter().map(|n| n * n).sum::<f64>().sqrt();
    v.map(|n| n / length)
}

// Retain the study's Y-up frame until export. Turn around the current
// direction in its perpendicular plane, then apply the vertical bias.
fn shoot(angle: f64, tilt: f64, length: f64, mut rng: Stream, grass: bool) -> Vector {
    let mut dir = [
        tilt.sin() * angle.cos(),
        tilt.cos(),
        tilt.sin() * angle.sin(),
    ];
    let (habit, wood) = if grass { (0.31, 0.17) } else { (0.86, 0.22) };
    let lift = 0.05 + 0.95 * habit;
    let wobble = (0.055 + 0.21 * (1.0 - wood)) * (1.0 - habit * 0.73);
    let mut tip = [0.0; 3];
    rng.draw(); // Wave phase, unused above water.
    for i in 1..=18 {
        let t = i as f64 / 18.0;
        let reference = if dir[1].abs() < 0.95 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        };
        let side = unit(cross(dir, reference));
        let normal = cross(dir, side);
        let (s, c) = (rng.draw() * wobble).sin_cos();
        // The reference uses a truncated turn for wobble and TAU for phase.
        #[allow(clippy::approx_constant)]
        let (sa, ca) = (rng.draw() * 6.28).sin_cos();
        for j in 0..3 {
            dir[j] = c * dir[j] + s * (ca * side[j] + sa * normal[j]);
        }
        if grass {
            dir[1] += 0.13 * (1.0 - t);
        }
        dir[1] += 0.055 * (lift - 0.43) - 0.064 * t * (1.0 - wood);
        dir = unit(dir);
        for j in 0..3 {
            tip[j] += dir[j] * (length / 18.0);
        }
    }
    tip
}

/// Grow a Prairie grass tuft and a single tall Meadow blooms stem.
/// Input is the resolved water index in [0, 1]. Both use 23 °C, 1 g,
/// default daylight and air. Growth potential alone cannot admit a plant.
pub fn grow(seed: u64, moisture: f64) -> Growth {
    assert!((0.0..=1.0).contains(&moisture));
    // model.js express() at the fixed site, before the water response.
    let energy = 0.9243033634953964 * (0.17 + 0.83 * moisture);
    let vigor = 0.12 + 0.88 * energy;
    let reach = 1.1 * vigor;
    let seed = seed as u32 ^ ((seed >> 32) as u32).wrapping_mul(0x9e3779b9);
    let mut rng = Stream(seed);
    let phase = rng.draw() * std::f64::consts::TAU;
    let mut tuft_height_m: f64 = 0.0;
    // 1 + round(31 * (1 - habit)^2) for the prairie preset.
    let tuft_shoots = 16;
    for i in 0..tuft_shoots {
        let angle = phase + 2.39996323 * i as f64;
        let tilt = 0.95 * (1.0 - 0.31) * (0.32 + 0.73 * 0.44) * (0.56 + 0.58 * rng.draw());
        let length = reach
            * if i == 0 {
                1.0
            } else {
                0.53 + 0.49 * rng.draw()
            };
        let tip = shoot(angle, tilt, length, Stream(rng.next()), true);
        tuft_height_m = tuft_height_m.max(tip[1]);
    }

    let mut rng = Stream(seed);
    rng.draw(); // Same phase as the first grass shoot.
    let tilt = 0.95 * (1.0 - 0.86) * 1.56 * (0.56 + 0.58 * rng.draw());
    let [x, h, y] = shoot(phase, tilt, 1.5 * vigor, Stream(rng.next()), false);
    let mut buds = Stream(seed ^ 0x8174);
    buds.draw(); // One terminal bud.
    Growth {
        tuft_height_m,
        flower_height_m: h,
        // botanist/src/space.js footprint(), 25 cm survey step.
        tuft_radius_m: (0.028 * reach).max(0.003),
        flower_radius_m: 0.18 * 0.25,
        tuft_shoots,
        flower_tip_m: [x, y, h],
        bloom_size_m: 0.036 * (0.8 + 0.4 * buds.draw()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn study_primary_tips_and_bases() {
        // Node, Studies aa54ea8, wetness 0, 27.5 and 55 in loam.
        for (water, tuft, base, flower) in [
            (
                0.,
                0.2747885742510393,
                0.00795489412191047,
                0.3832664231762354,
            ),
            (
                0.5,
                0.6339256861826931,
                0.018351606243044848,
                0.8841795222563279,
            ),
            (
                1.,
                0.993062798114347,
                0.028748318364179227,
                1.3850926213364207,
            ),
        ] {
            let g = grow(1729, water);
            assert!((g.tuft_height_m - tuft).abs() < 1e-12);
            assert!((g.tuft_radius_m - base).abs() < 1e-12);
            assert!((g.flower_height_m - flower).abs() < 1e-12);
            assert_eq!(g.flower_radius_m, 0.045);
            assert!((g.bloom_size_m - 0.030918153031915425).abs() < 1e-12);
        }
    }

    #[test]
    fn tall_stem_replays_and_varies() {
        let [x, y, _] = grow(1729, 1.).flower_tip_m;
        assert!((x + 0.017908970068672973).abs() < 1e-12);
        assert!((y - 0.17033809850491116).abs() < 1e-12);
        for seed in [0, 1, 1 << 32, u64::MAX] {
            let g = grow(seed, 1.);
            assert_eq!(g, grow(seed, 1.));
            assert!(g.flower_tip_m[2] > g.tuft_height_m);
            assert_ne!(g.flower_tip_m, grow(seed ^ (1 << 32), 1.).flower_tip_m);
        }
    }
}
