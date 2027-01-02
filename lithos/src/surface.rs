//! A repeatable exposed granite surface. The observation is independent of
//! map resolution, the observer and any subsequent wetting rule.
use serde::{Deserialize, Serialize};
use splat_provider::{
    fraction,
    seed::{keyed, mixed, unit},
    Invalid, Provider,
};

pub struct Granite;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub reflectance: [f64; 3],
    pub exposure: f64,
}

#[derive(Serialize)]
pub struct Offer {
    pub owner: &'static str,
    pub revision: u32,
    pub seed: String,
    pub source: Source,
    pub dry_roughness: f64,
    pub relief_m: f64,
    pub form: &'static str,
    pub tile_m: f64,
    pub sides: [usize; 3],
    pub channels: [&'static str; 5],
    pub frame: &'static str,
    pub max_raw_bytes: usize,
}

const SIDES: [usize; 3] = [64, 128, 256];
const CHANNELS: [&str; 5] = [
    "albedo-srgb",
    "normal-xyz",
    "roughness",
    "height",
    "occlusion",
];
const WIDTH: f64 = 1.;

impl Provider for Granite {
    const NAME: &'static str = "lithos.granite";
    const REVISION: u32 = 1;
    type Input = Source;
    type Output = Offer;

    fn generate(owner: u64, source: Source) -> Result<Offer, Invalid> {
        for c in source.reflectance {
            fraction("reflectance", c)?;
        }
        // Use the same wear state as a 100 mm reference clast. These
        // appearance coefficients are a model, not measured rock samples.
        let (rounding, fracture) = super::granite(100., fraction("exposure", source.exposure)?);
        Ok(Offer {
            owner: Self::NAME,
            revision: Self::REVISION,
            seed: keyed(owner, Self::NAME.as_bytes()).to_string(),
            source,
            dry_roughness: 0.84 - 0.26 * rounding,
            relief_m: 0.006 + 0.065 * fracture,
            form: "pbr-tile/1",
            tile_m: WIDTH,
            sides: SIDES,
            channels: CHANNELS,
            frame: "repeat UV, top left, tangent +Y, linear data, unorm8",
            max_raw_bytes: SIDES[2] * SIDES[2] * 9,
        })
    }
}

// Periodic smooth value noise with analytic derivatives in tile units.
fn band(seed: u64, uv: [f64; 2], period: u32) -> [f64; 3] {
    let [x, y] = uv.map(|a| a.rem_euclid(1.) * period as f64);
    let value = |i: u32, j: u32| {
        let ix = (x as u32 + i) % period;
        let iy = (y as u32 + j) % period;
        unit(mixed(seed ^ ((iy as u64) << 32) ^ ix as u64))
    };
    let [a, b, c, d] = [value(0, 0), value(1, 0), value(0, 1), value(1, 1)];
    let smooth = |t: f64| t * t * (3. - 2. * t);
    let slope = |t: f64| 6. * t * (1. - t) * period as f64;
    let (u, v) = (smooth(x.fract()), smooth(y.fract()));
    let cross = a - b - c + d;
    [
        a + u * (b - a) + v * (c - a) + u * v * cross,
        slope(x.fract()) * (b - a + v * cross),
        slope(y.fract()) * (c - a + u * cross),
    ]
}

fn unorm(x: f64) -> u8 {
    (255. * x.clamp(0., 1.)).round() as u8
}
fn srgb(x: f64) -> u8 {
    unorm(if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    })
}

#[derive(Serialize)]
pub struct Maps {
    pub side: usize,
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub roughness: Vec<u8>,
    pub height: Vec<u8>,
    pub occlusion: Vec<u8>,
}

impl Offer {
    // Roughness is absolute. The consumer must not multiply in the
    // wetting response again. All five channels use the same height field.
    fn sample(&self, seed: u64, uv: [f64; 2], roughness: f64) -> [u8; 9] {
        let mut relief = [0.; 3];
        let mut mineral = 0.;
        for (period, weight) in [(4, 0.42), (9, 0.28), (17, 0.20), (29, 0.10)] {
            let noise = band(mixed(seed ^ period as u64), uv, period);
            for k in 0..3 {
                relief[k] += weight * noise[k];
            }
            if period == 29 {
                mineral = noise[0] - 0.5;
            }
        }
        let [h, du, dv] = relief;
        let x = -du * self.relief_m / self.tile_m;
        // Rows advance down the image, opposite the +Y tangent.
        let y = dv * self.relief_m / self.tile_m;
        let iz = 0.5 / (1. + x * x + y * y).sqrt();
        let [r, g, b] = self
            .source
            .reflectance
            .map(|c| srgb(c * (0.58 + 0.84 * h + 0.56 * mineral)));
        [
            r,
            g,
            b,
            unorm(0.5 + x * iz),
            unorm(0.5 + y * iz),
            unorm(0.5 + iz),
            unorm(roughness + 0.12 * (0.5 - h)),
            unorm(h),
            unorm(1. - 0.46 * (0.55 - h).max(0.)),
        ]
    }

    pub fn bake(&self, side: usize, roughness: f64) -> Result<Maps, Invalid> {
        if !SIDES.contains(&side) {
            return Err(Invalid("side"));
        }
        fraction("roughness", roughness)?;
        let seed = self.seed.parse().map_err(|_| Invalid("seed"))?;
        let plane = || Vec::with_capacity(side * side);
        let rgb = || Vec::with_capacity(side * side * 3);
        let mut maps = Maps {
            side,
            albedo: rgb(),
            normal: rgb(),
            roughness: plane(),
            height: plane(),
            occlusion: plane(),
        };
        for y in 0..side {
            for x in 0..side {
                let uv = [x, y].map(|i| (i as f64 + 0.5) / side as f64);
                let p = self.sample(seed, uv, roughness);
                maps.albedo.extend_from_slice(&p[..3]);
                maps.normal.extend_from_slice(&p[3..6]);
                maps.roughness.push(p[6]);
                maps.height.push(p[7]);
                maps.occlusion.push(p[8]);
            }
        }
        Ok(maps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn offer() -> Offer {
        Granite::generate(
            42,
            Source {
                reflectance: [0.27, 0.21, 0.15],
                exposure: 0.3,
            },
        )
        .unwrap()
    }
    #[test]
    fn borders_and_gradients() {
        let o = offer();
        let seed = o.seed.parse().unwrap();
        for i in 0..128 {
            let a = i as f64 / 128.;
            for (p, q) in [
                ([0., a], [1., a]),
                ([a, 0.], [a, 1.]),
                ([-0.25, a], [0.75, a]),
            ] {
                assert_eq!(o.sample(seed, p, 0.7), o.sample(seed, q, 0.7));
            }
            let u = a + 0.0001;
            let grad = band(seed, [u, a], 17)[1];
            let diff = (band(seed, [u + 1e-6, a], 17)[0] - band(seed, [u - 1e-6, a], 17)[0]) / 2e-6;
            assert!((diff - grad).abs() < 1e-6);
        }
    }
    #[test]
    fn bounded_aligned_replay() {
        let o = offer();
        assert!(o.bake(usize::MAX, 0.5).is_err());
        for side in SIDES {
            let dry = o.bake(side, o.dry_roughness).unwrap();
            let wet = o.bake(side, o.dry_roughness - 0.3).unwrap();
            assert_eq!(dry.normal.len(), side * side * 3);
            assert_eq!(wet.height, dry.height);
            assert_eq!(wet.albedo, dry.albedo);
            assert_eq!(wet.normal, dry.normal);
            assert_eq!(wet.occlusion, dry.occlusion);
            // Across the wrap as well as the interior, tangent X opposes
            // the height gradient and tangent Y follows the row gradient.
            let mut correlation = [0_i64; 2];
            for i in 0..side * side {
                let x = i % side;
                let right = i - x + (x + 1) % side;
                let down = (i + side) % dry.height.len();
                for (axis, next) in [right, down].into_iter().enumerate() {
                    let slope = i64::from(dry.height[next]) - i64::from(dry.height[i]);
                    let normal = i64::from(dry.normal[3 * i + axis])
                        + i64::from(dry.normal[3 * next + axis])
                        - 255;
                    correlation[axis] += normal * slope;
                }
            }
            assert!(correlation[0] < 0 && correlation[1] > 0);
            for (h, (r, w)) in dry
                .height
                .iter()
                .zip(dry.roughness.iter().zip(&wet.roughness))
            {
                assert!(
                    ((*r as f64 / 255.) - o.dry_roughness - 0.12 * (0.5 - *h as f64 / 255.)).abs()
                        < 0.003
                );
                assert!((76..=77).contains(&(r - w)));
            }
            let before = dry.height;
            drop(wet);
            assert_eq!(before, offer().bake(side, o.dry_roughness).unwrap().height);
        }
    }
}
