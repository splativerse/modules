//! Mature, unbranched meadow forms from Studies aa54ea8.
//! The pilot follows primary shoot tips. Grass envelopes also measure
//! crown spread and height. The mesh module illustrates leaves and petals.

use serde::Serialize;
pub mod expansion;
pub mod foliage;
pub mod grass;
pub mod mesh;
pub mod organ;
pub use grass::{grow_grass, Grass, GrassGrowth};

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

fn fold_seed(seed: u64) -> u32 {
    seed as u32 ^ ((seed >> 32) as u32).wrapping_mul(0x9e3779b9)
}

fn energy(moisture: f64) -> f64 {
    assert!((0.0..=1.0).contains(&moisture));
    // model.js express() at 23 °C, 1 g, default daylight and air.
    0.9243033634953964 * (0.17 + 0.83 * moisture)
}

// The study uses a truncated turn for shoot wobble and TAU for phase.
#[allow(clippy::approx_constant)]
const TURN: f64 = 6.28;

fn around(dir: Vector, angle: f64, azimuth: f64) -> Vector {
    let reference = if dir[1].abs() < 0.95 {
        [0., 1., 0.]
    } else {
        [1., 0., 0.]
    };
    let side = unit(cross(dir, reference));
    let normal = cross(dir, side);
    let (s, c) = angle.sin_cos();
    let (sa, ca) = azimuth.sin_cos();
    std::array::from_fn(|j| c * dir[j] + s * (ca * side[j] + sa * normal[j]))
}

// Retain the study's Y-up frame until export. Save each node so the
// blades can share their parent shoot's tangent and random stream.
fn shoot(
    angle: f64,
    tilt: f64,
    length: f64,
    rng: &mut Stream,
    grass_habit: Option<f64>,
    origin: Vector,
) -> [Vector; 19] {
    let mut dir = [
        tilt.sin() * angle.cos(),
        tilt.cos(),
        tilt.sin() * angle.sin(),
    ];
    let habit = grass_habit.unwrap_or(0.86);
    let wood = if grass_habit.is_some() { 0.17 } else { 0.22 };
    let lift = 0.05 + 0.95 * habit;
    let wobble = (0.055 + 0.21 * (1.0 - wood)) * (1.0 - habit * 0.73);
    let mut points = [origin; 19];
    let mut tip = origin;
    for (i, point) in points.iter_mut().enumerate().skip(1) {
        let t = i as f64 / 18.0;
        dir = around(dir, rng.draw() * wobble, rng.draw() * TURN);
        if grass_habit.is_some() {
            dir[1] += 0.13 * (1.0 - t);
        }
        dir[1] += 0.055 * (lift - 0.43) - 0.064 * t * (1.0 - wood);
        dir = unit(dir);
        for j in 0..3 {
            tip[j] += dir[j] * (length / 18.0);
        }
        if grass_habit.is_some() {
            tip[1] = tip[1].max(length * 0.0028 * (1.0 - 0.9 * t));
        }
        *point = tip;
    }
    points
}

#[derive(Debug, Serialize, PartialEq)]
pub struct FlowerGrowth {
    /// Local x, y and height above the root, in metres.
    pub tip_m: [f64; 3],
    pub radius_m: f64,
    pub bloom_size_m: f64,
}

/// Grow the pilot's tall, single-stem Meadow blooms variant on its own.
pub fn grow_flower(seed: u64, moisture: f64) -> FlowerGrowth {
    let vigor = 0.12 + 0.88 * energy(moisture);
    let seed = fold_seed(seed);
    let mut rng = Stream(seed);
    let phase = rng.draw() * std::f64::consts::TAU;
    let tilt = 0.95 * (1.0 - 0.86) * 1.56 * (0.56 + 0.58 * rng.draw());
    let mut stem = Stream(rng.next());
    stem.draw(); // Wave phase.
    let [x, h, y] = shoot(phase, tilt, 1.5 * vigor, &mut stem, None, [0.; 3])[18];
    let mut buds = Stream(seed ^ 0x8174);
    buds.draw(); // One terminal bud.
    FlowerGrowth {
        tip_m: [x, y, h],
        // botanist/src/space.js footprint(), 25 cm survey step.
        radius_m: 0.18 * 0.25,
        bloom_size_m: 0.036 * (0.8 + 0.4 * buds.draw()),
    }
}

/// Grow a Prairie grass tuft and a single tall Meadow blooms stem.
/// Input is the resolved water index in [0, 1]. Both use 23 °C, 1 g,
/// default daylight and air. Growth potential alone cannot admit a plant.
pub fn grow(seed: u64, moisture: f64) -> Growth {
    meadow(seed, moisture, Grass::Perennial, 1.)
}

fn meadow(seed: u64, moisture: f64, form: Grass, stem_scale: f64) -> Growth {
    let grass = grass::grow(seed, moisture, form, false);
    let mut flower = grow_flower(seed, moisture);
    flower.tip_m = flower.tip_m.map(|v| v * stem_scale);
    Growth {
        tuft_height_m: grass.height_m,
        flower_height_m: flower.tip_m[2],
        tuft_radius_m: grass.radius_m,
        flower_radius_m: flower.radius_m,
        tuft_shoots: grass.shoots,
        flower_tip_m: flower.tip_m,
        bloom_size_m: flower.bloom_size_m,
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

pub mod provider;
pub mod prototype;
