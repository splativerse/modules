//! Studies Atmos pressure projection. Transform periodic longitude, then
//! keep the divergence-free vector harmonics on the 65 latitude rows.
use std::{f64::consts::PI, sync::OnceLock};
use weather_grid::{Grid, STEP};
const W: usize = 128;
const H: usize = 65;
const LIMIT: usize = 32;
type Line = [[f64; 2]; W];
struct Mode {
    d: [f64; H],
    q: [f64; H],
    decay: f64,
}
struct Basis {
    modes: Vec<Vec<Mode>>,
    lat: [f64; H],
    radius: [f64; H],
    weights: [f64; H],
    angles: [(f64, f64); W],
}
fn basis() -> Basis {
    let lat = std::array::from_fn(|j| -(STEP * j as f64).cos());
    let radius = lat.map(|y| (1. - y * y).sqrt());
    // Clenshaw-Curtis quadrature on sin(latitude).
    let weights = std::array::from_fn(|j| {
        if j == 0 || j == 64 {
            return 0.5 / 4095.;
        }
        let mut w = 1. - (PI * j as f64).cos() / 4095.;
        for k in 1..32 {
            w -= 2. * (2. * STEP * (j * k) as f64).cos() / ((4 * k * k - 1) as f64);
        }
        w / 64.
    });
    let mut modes = Vec::new();
    for m in 0..=LIMIT {
        let mut group: Vec<_> = (m.max(1)..=LIMIT)
            .map(|l| Mode {
                d: [0.; H],
                q: [0.; H],
                decay: (-0.00012 * ((l * (l + 1) - 2) as f64)).exp(),
            })
            .collect();
        for j in 0..H {
            let (r, y) = (radius[j], lat[j]);
            // Associated Legendre recurrence with its derivative and
            // longitude quotient propagated together to avoid polar division.
            let (mut p, mut d, mut q) = (1., 0., 0.);
            for k in 1..=m {
                let f = (((2 * k + 1) as f64) / (2 * k) as f64).sqrt();
                q = k as f64 * f * p;
                d = f * (r * d - y * p);
                p *= f * r;
            }
            let (mut p0, mut d0, mut q0) = (0., 0., 0.);
            for l in m..=LIMIT {
                if l > 0 {
                    let mode = &mut group[l - m.max(1)];
                    let norm = ((l * (l + 1)) as f64).sqrt();
                    mode.d[j] = d / norm;
                    mode.q[j] = q / norm;
                }
                let denom = ((l + 1).pow(2) - m * m) as f64;
                let a = (((2 * l + 1) * (2 * l + 3)) as f64 / denom).sqrt();
                let b = if l == 0 {
                    0.
                } else {
                    (((2 * l + 3) * (l * l - m * m)) as f64 / ((2 * l - 1) as f64 * denom)).sqrt()
                };
                (p0, d0, q0, p, d, q) = (
                    p,
                    d,
                    q,
                    a * y * p - b * p0,
                    a * (r * p + y * d) - b * d0,
                    a * y * q - b * q0,
                );
            }
        }
        modes.push(group);
    }
    Basis {
        lat,
        radius,
        weights,
        modes,
        angles: std::array::from_fn(|i| (STEP * i as f64).sin_cos()),
    }
}
impl Basis {
    fn fft(&self, line: &mut Line, inverse: bool) {
        for j in 0..W {
            let k = j.reverse_bits() >> (usize::BITS - W.ilog2());
            if k > j {
                line.swap(j, k);
            }
        }
        let mut half = 1;
        while half < W {
            for block in line.chunks_exact_mut(2 * half) {
                for j in 0..half {
                    let (s, c) = self.angles[j * W / (2 * half)];
                    let s = if inverse { s } else { -s };
                    let [r, i] = block[j + half];
                    let (x, y) = (r * c - i * s, r * s + i * c);
                    let [a, b] = block[j];
                    block[j + half] = [a - x, b - y];
                    block[j] = [a + x, b + y];
                }
            }
            half *= 2;
        }
    }
    fn invert(&self, line: &mut Line) {
        line[LIMIT + 1..W - LIMIT].fill([0.; 2]);
        for m in 1..=LIMIT {
            line[W - m] = [line[m][0], -line[m][1]];
        }
        self.fft(line, true);
    }
}
pub fn apply(raw: &mut Grid<5>, strength: f64) {
    if strength == 0. {
        return;
    }
    static BASIS: OnceLock<Basis> = OnceLock::new();
    let b = BASIS.get_or_init(basis);
    let mut east = vec![[[0.; 2]; W]; H];
    let mut north = east.clone();
    for j in 0..H {
        for i in 0..W {
            let [x, y, z, ..] = raw[j * W + i].map(f64::from);
            let (s, c) = b.angles[i];
            east[j][i][0] = c * z - s * x;
            north[j][i][0] = b.radius[j] * y - b.lat[j] * (c * x + s * z);
        }
        b.fft(&mut east[j], false);
        b.fft(&mut north[j], false);
    }
    for (m, group) in b.modes.iter().enumerate() {
        let mut work = [[0.; 4]; H];
        for mode in group {
            let (mut tr, mut ti) = (0., 0.);
            for j in 0..H {
                let (d, q) = (b.weights[j] * mode.d[j], b.weights[j] * mode.q[j]);
                tr += d * east[j][m][0] - q * north[j][m][1];
                ti += d * east[j][m][1] + q * north[j][m][0];
            }
            for (j, w) in work.iter_mut().enumerate() {
                let (d, q) = (mode.d[j] * mode.decay, mode.q[j] * mode.decay);
                w[0] += d * tr;
                w[1] += d * ti;
                w[2] += q * ti;
                w[3] -= q * tr;
            }
        }
        for (j, [er, ei, nr, ni]) in work.into_iter().enumerate() {
            east[j][m] = [er, ei];
            north[j][m] = [nr, ni];
        }
    }
    for j in 0..H {
        b.invert(&mut east[j]);
        b.invert(&mut north[j]);
        for i in 0..W {
            let k = j * W + i;
            if i > 0 && (j == 0 || j == H - 1) {
                for axis in 0..3 {
                    raw[k][axis] = raw[j * W][axis];
                }
                continue;
            }
            let e = east[j][i][0] / W as f64;
            let v = north[j][i][0] / W as f64;
            let (s, c) = b.angles[i];
            let [x, y, z, ..] = raw[k].map(f64::from);
            let keep = 1. - strength;
            raw[k][0] = (keep * x + strength * (-s * e - b.lat[j] * c * v)) as f32;
            raw[k][1] = (keep * y + strength * b.radius[j] * v) as f32;
            raw[k][2] = (keep * z + strength * (c * e - b.lat[j] * s * v)) as f32;
        }
    }
}
