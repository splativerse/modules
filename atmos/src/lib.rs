//! Two-layer water atmosphere. Accepts a surface field independent of its producer.
use std::{collections::HashMap, f64::consts::PI};
use weather_grid::*;
mod column;
pub use column::{cloud, cloud_row, lower_row, sounding, Column, Veil, LOWER, UPPER};
mod flow;
pub use flow::{BodyClimate, Climate};
mod projection;
mod storm;
pub use storm::StormBand;
fn sat(x: f64) -> f64 {
    x.clamp(0., 1.)
}

struct Stream(u32);
impl Stream {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut n = self.0;
        n = (n ^ (n >> 16)).wrapping_mul(0x21f0aaad);
        n = (n ^ (n >> 15)).wrapping_mul(0x735a2d97);
        (n ^ (n >> 15)) as f64 / 4294967296.
    }
}

// Simplex noise with the same seeded gradient table as the Studies driver.
struct Noise([usize; 256]);
impl Noise {
    fn new(seed: u32) -> Self {
        let mut rng = Stream(seed);
        Self(std::array::from_fn(|_| (rng.next() * 256.) as usize))
    }
    fn at(&self, p: V) -> f64 {
        let cell = (p + p.element_sum() / 3.).floor();
        let d = p - cell + cell.element_sum() / 6.;
        let rank = V::new(
            (d.x >= d.y) as u8 as f64 + (d.x >= d.z) as u8 as f64,
            (d.y > d.x) as u8 as f64 + (d.y >= d.z) as u8 as f64,
            (d.z > d.x) as u8 as f64 + (d.z > d.y) as u8 as f64,
        );
        let corner = |step: f64| {
            let shift = (rank + step - 2.).clamp(V::ZERO, V::ONE);
            let q = d - shift + step / 6.;
            let t = 0.6 - q.length_squared();
            if t <= 0. {
                return 0.;
            }
            let [x, y, z] = (cell + shift)
                .as_ivec3()
                .to_array()
                .map(|x| x as usize & 255);
            let h = self.0[(x + self.0[(y + self.0[z]) & 255]) & 255] % 12;
            let (a, b) = match h / 4 {
                0 => (q.x, q.y),
                1 => (q.x, q.z),
                _ => (q.y, q.z),
            };
            let sign = |bit: usize| if h & bit == 0 { 1. } else { -1. };
            t.powi(4) * (sign(1) * a + sign(2) * b)
        };
        32. * (corner(0.) + corner(1.) + corner(2.) + corner(3.))
    }
}

#[derive(Clone, Copy)]
struct Eddy {
    axis: V,
    inv_area: f64,
    turn: f64,
}
type Bins = HashMap<[i32; 3], Vec<Eddy>>;
fn bin(p: V) -> [i32; 3] {
    ((p.clamp(V::NEG_ONE, V::ONE) + 1.) * 22.)
        .as_ivec3()
        .to_array()
}
fn vortices(wind: &Wind) -> Bins {
    let mut bins = Bins::new();
    let mut add = |axis: V, r: f64, turn: f64| {
        let item = Eddy {
            axis,
            inv_area: 1. / (r * r),
            turn: turn.clamp(-4., 4.),
        };
        let [a, b, c] = bin(axis - r);
        let [x, y, z] = bin(axis + r);
        for i in a..=x {
            for j in b..=y {
                for k in c..=z {
                    bins.entry([i, j, k]).or_default().push(item);
                }
            }
        }
    };
    for [x, y, z, r, s, w] in wind.storms.iter().copied() {
        add(V::new(x, y, z), r * 0.56, s * 5. * w);
    }
    let mut rng = Stream(wind.seed ^ 0x19834);
    for (n, size) in [(1200, 0.08), (4200, 0.036)] {
        for _ in 0..n {
            let y = 2. * rng.next() - 1.;
            let r = (1. - y * y).sqrt();
            let a = 2. * PI * rng.next() + wind.tick as f64 * (0.004 + 0.003 * y);
            let turn = (rng.next() - 0.5) * 8. * 0.8;
            add(
                V::new(r * a.cos(), y, r * a.sin()),
                size * (0.67 + 0.6 * rng.next()),
                turn,
            );
        }
    }
    bins
}

pub struct Sky {
    noise: Noise,
    dye: Noise,
    bins: Bins,
}
pub struct Local {
    pub wind: V,
    pub rh: f64,
    pub temp: f64,
    pub lift: f64,
    pub lapse: f64,
    pub cap: f64,
    pub cover: f64,
    pub tower: f64,
    pub ground_m: f64,
}

impl Local {
    /// Planet Lab deposits.js water delivery proxy, liquid and solid water
    /// equivalent in kg/m² per 24 hours. Sample the field before selecting
    /// any individual cloud shapes for a view.
    pub fn precipitation(&self) -> [f64; 2] {
        let total = 8.
            * self.cover
            * sat((self.rh - 40.) / 55.)
            * sat(self.lift / 2.5)
            * (0.45 + 0.55 * self.tower);
        let snow = total * sat(0.5 - self.temp / 4.);
        [total - snow, snow]
    }
}

#[test]
fn planet_lab_water_delivery() {
    // precipitation(w, 'water') from Planet Lab at three temperatures.
    let mut w = Local {
        wind: V::ZERO,
        temp: 0.75,
        rh: 57.,
        lapse: 5.8,
        lift: 1.95,
        cap: 3.4,
        cover: 0.29,
        tower: 0.35,
        ground_m: 225.,
    };
    let [rain, snow] = w.precipitation();
    assert!((rain - 0.24706695).abs() < 1e-14);
    assert!((snow - 0.11230315909090907).abs() < 1e-14);
    w.temp = -3.;
    assert_eq!(w.precipitation(), [0., rain + snow]);
    w.temp = 8.;
    assert_eq!(w.precipitation(), [rain + snow, 0.]);
    w.cover = 0.;
    assert_eq!(w.precipitation(), [0., 0.]);
}

fn tangent(wind: &Wind, p: V) -> ([f64; 9], V) {
    let a = sample(&wind.air, p);
    let v = V::from_slice(&a);
    (a, v - p * (v.dot(p) / p.length_squared()))
}
fn rotate(p: V, t: f64) -> V {
    let (s, c) = t.sin_cos();
    V::new(c * p.x + s * p.z, p.y, c * p.z - s * p.x)
}
impl Sky {
    pub fn new(wind: &Wind) -> Self {
        Self {
            noise: Noise::new(wind.seed ^ 0x9ec1),
            dye: Noise::new(wind.seed ^ 0x9d733),
            bins: vortices(wind),
        }
    }
    fn trace(&self, wind: &Wind, mut p: V) -> f64 {
        for _ in 0..4 {
            let coarse = tangent(wind, p).1 * (2.1 * wind.angular_step());
            let velocity = |q: V| {
                let mut v = coarse;
                if let Some(items) = self.bins.get(&bin(q)) {
                    for e in items {
                        let u = 1. - 2. * (1. - e.axis.dot(q)) * e.inv_area;
                        if u > 0. {
                            v += e.axis.cross(q) * (e.turn * u * u);
                        }
                    }
                }
                v
            };
            let mid = (p - velocity(p) * 0.125).normalize();
            p = (p - velocity(mid) * 0.25).normalize();
        }
        let q = rotate(p, wind.tick as f64 * 0.006);
        let dye = |k: f64| self.dye.at(q * k);
        let plume = 0.65 * dye(12.) + 0.4 * dye(28.) + 0.22 * dye(60.);
        let fine = 0.45 * dye(98.) + 0.35 * dye(195.) + 0.2 * dye(380.);
        0.82 * plume + 0.55 * fine + 0.21 * dye(43.)
    }
    pub fn local(&self, wind: &Wind, ground: &Grid<11>, p: V) -> Local {
        let ([_, _, _, temp, rh, _, ascent, shear, front], v) = tangent(wind, p);
        let mut q = rotate(
            p - v * (wind.angular_step() * (1.55 + 0.14 * shear)),
            wind.tick as f64 * 0.012,
        );
        q.y += 0.022 * front + 0.007 * temp;
        let turbulence = self.noise.at(q * 10.);
        let mut m = q * 21.;
        m.y += 0.96 * turbulence;
        let base = 0.51 * turbulence
            + 0.43 * self.noise.at(m)
            + 0.33 * self.noise.at(m * 2.7)
            + 0.21 * self.noise.at(m * 6.);
        let detail = base + 0.42 * (self.trace(wind, p) - 0.51 * base);
        let [wet, _, height, _, _, fetch, rise, ..] = sample(ground, p);
        let lee = (-rise).max(0.);
        let rh = (rh + 0.255 * wind.humidity * detail).clamp(0., 100.);
        let rh = (0.84 * rh + wind.humidity * 0.46 * fetch - 10. * lee).clamp(0., 100.);
        let thermal = 0.68 * (1. - wet) * sat((temp - 5.) / 22.) * sat(1. - shear / 9.);
        let lift = ((ascent + detail * 0.83).clamp(0., 4.) + 0.88 * rise + 0.34 * fetch + thermal)
            .clamp(0., 4.);
        let warming = 4. * (fetch - 0.35 * wet) - 3. * height + 2. * lee;
        let lapse = ((5.7 + 0.108 * temp + 0.57 * detail - 0.4 * shear - 0.64 * front)
            .clamp(3., 9.5)
            + 0.11 * warming)
            .clamp(3., 9.5);
        let cap = ((3.2 + 0.18 * temp - 0.5 * shear + detail).clamp(1., 11.) + 0.18 * warming)
            .clamp(1., 11.);
        let temp = (temp + warming).clamp(-5., 38.);
        let dew = 17.67 * temp / (243.5 + temp) + (rh.max(1.) / 100.).ln();
        let base = 0.125 * (temp - 243.5 * dew / (17.67 - dew)).max(0.);
        let cover = if rh >= 35. {
            sat((lift - base) * 1.6)
        } else {
            0.
        };
        let tower = sat((lapse - 6.4) * 0.66) * sat(cap / 4.);
        Local {
            wind: v,
            rh,
            temp,
            lift,
            lapse,
            cap,
            cover,
            tower,
            ground_m: height * 1000.,
        }
    }
    pub fn upper(&self, wind: &Wind, ground: &Grid<11>) -> Grid<5> {
        let mut upper: Grid<5> = (0..COUNT)
            .map(|i| {
                let p = point(i);
                let w = self.local(wind, ground, p);
                let v = vec3(&wind.air[i]) + V::new(-p.z, 0., p.x) * 32.;
                let loft = 0.8 * w.cover * (0.24 + 0.76 * w.tower) * w.rh / 100.;
                [v.x, v.y, v.z, loft, 0.].map(|x| x as f32)
            })
            .collect();
        for i in 0..COUNT {
            let p = point(i);
            let v = vec3(&upper[i]);
            let veil = (1..=4)
                .map(|j| sample(&upper, p - v * (j as f64 * wind.angular_step() / 4.))[3] * 0.25)
                .sum::<f64>();
            upper[i][4] = veil as f32;
        }
        upper
    }
}
