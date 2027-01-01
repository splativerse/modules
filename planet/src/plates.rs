//! Seeded continental blocks and velocities, in the body frame.
use super::*;
const COUNT: usize = 18;
struct Site {
    center: V,
    spin: V,
    axis: V,
    stretch: f64,
    buoyancy: f64,
    age: f64,
}
struct Pair {
    length: f64,
    rate: V,
}
pub struct Plates {
    sites: [Site; COUNT],
    pairs: [[Pair; COUNT]; COUNT],
    noise: Noise,
    pub sea: f64,
}
#[derive(Default)]
pub struct Crust {
    pub plate: u8,
    pub level: f64,
    pub age: f64,
    pub convergence: f64,
    pub rift: f64,
    pub foreland: f64,
    pub regional: f64,
    pub grain: f64,
}

impl Plates {
    pub fn new(seed: u32, coverage: u8) -> Self {
        let mut rng = Random(seed ^ 0x69c31);
        let phase = 2. * PI * rng.next();
        let sites = std::array::from_fn(|i| {
            let angle = phase + i as f64 * 2.39996323 + 0.35 * (rng.next() - 0.5);
            let y = 1. - 2. * (i as f64 + 0.2 + 0.6 * rng.next()) / COUNT as f64;
            let r = (1. - y * y).sqrt();
            let center = V::new(r * angle.cos(), y, r * angle.sin());
            let spin = V::from_array(std::array::from_fn(|_| rng.next() - 0.5));
            Site {
                center,
                spin,
                axis: center.cross(spin).normalize(),
                stretch: 0.35 + rng.next() * 1.55,
                buoyancy: if rng.next() < 0.38 {
                    -0.24
                } else {
                    0.11 + 0.21 * rng.next()
                },
                age: rng.next(),
            }
        });
        let pairs = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let delta = sites[j].center - sites[i].center;
                let length = if i == j { 1. } else { delta.length() };
                Pair {
                    length,
                    rate: (delta / length).cross(sites[i].spin - sites[j].spin),
                }
            })
        });
        let mut p = Self {
            sites,
            pairs,
            noise: Noise::new(seed ^ 0x49723),
            sea: 0.,
        };
        // The quantile is independent of survey resolution and of the viewer.
        let mut levels: Vec<_> = (0..16384)
            .map(|i| {
                let y = 1. - (i as f64 + 0.5) / 8192.;
                let r = (1. - y * y).sqrt();
                let a = i as f64 * 2.39996323;
                p.crust(V::new(r * a.cos(), y, r * a.sin())).level
            })
            .collect();
        p.sea = *levels
            .select_nth_unstable_by(coverage as usize * 16384 / 100, f64::total_cmp)
            .1;
        p
    }
    pub fn crust(&self, up: V) -> Crust {
        let [x, y, z] = up.to_array();
        let n = |a, b, c| self.noise.at(a, b, c);
        let warp = |k| {
            0.13 * n(x * 4. + k, y * 4., z * 4.)
                + 0.053 * n(y * 11., z * 11. + k, x * 11.)
                + 0.019 * n(z * 33., x * 33., y * 33. + k)
        };
        let q = (up + V::new(warp(0.), warp(109.), warp(227.))).normalize();
        let regional = n(x * 6., y * 6., z * 6.);
        let grain = 0.6 * n(z * 21., y * 21., x * 21.)
            + 0.28 * n(x * 62., z * 62., y * 62.)
            + 0.12 * n(x * 174., y * 174., z * 174.);
        let mut result = Crust {
            regional,
            grain,
            ..Default::default()
        };
        let mut scores = [0.; COUNT];
        let mut best = f64::NEG_INFINITY;
        let mut crust = best;
        for (i, s) in self.sites.iter().enumerate() {
            let score = q.dot(s.center);
            scores[i] = score;
            if score > best {
                best = score;
                result.plate = i as u8;
            }
            let core = score - 1. + s.buoyancy - s.stretch * q.dot(s.axis).powi(2);
            let blend = sat(0.5 + (core - crust) / 0.14);
            result.age = mix(result.age, s.age, blend);
            crust = core.max(crust) + 0.14 * blend.min(1. - blend).powi(2);
        }
        let mut weight: f64 = 0.;
        for i in 0..COUNT {
            if best - scores[i] >= 0.19 {
                continue;
            }
            for j in 0..i {
                if best - scores[j] >= 0.19 {
                    continue;
                }
                let pair = &self.pairs[i][j];
                let diff = scores[i] - scores[j];
                let gap = diff / pair.length;
                let along = best - scores[i].max(scores[j]);
                let w = bell(along / 0.032) * smooth((0.19 - diff.abs() - along) / 0.06);
                let speed = pair.rate.dot(up);
                let peak = bell(gap / 0.031);
                weight += w * peak;
                if speed > 0. {
                    result.convergence += speed * w * (0.65 * peak + 0.35 * bell(gap / 0.079));
                    result.foreland += speed * w * bell((gap.abs() - 0.105) / 0.048);
                } else {
                    result.rift -= speed * w * bell(gap / 0.047);
                }
            }
        }
        result.convergence /= weight.max(1.);
        result.rift /= weight.max(1.);
        result.level =
            crust + 0.078 * regional + 0.052 * grain + (0.19 + 0.095 * grain) * result.convergence
                - 0.235 * result.rift
                - 0.061 * result.foreland;
        result
    }
    pub fn bedrock(&self, s: &Crust, peak: f64) -> f64 {
        let t = s.level - self.sea;
        if t <= 0. {
            return -(smooth(-t / 0.11)
                * (4100. + 850. * s.age - 2400. * s.rift + 800. * s.convergence + 660. * s.grain)
                - t * 1600.)
                .max(0.01);
        }
        let plateau = smooth((t - 0.055) / 0.15) * smooth((s.age - 0.33) / 0.38);
        let belt = s.convergence * (0.96 + 0.34 * s.regional + 0.67 * s.grain);
        let base = 0.057
            + 0.052 * s.regional
            + (0.019 + 0.047 * plateau) * s.grain
            + 0.24 * plateau
            + 0.082 * s.age;
        let lift = base + 1.02 * belt - 0.18 * s.rift - 0.15 * s.foreland;
        (1000. * peak * (t / (t + 0.037)) * lift.max(0.008)).max(0.01)
    }
}
