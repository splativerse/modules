//! Body axes are +Y north, +Z at zero longitude and +X east.
use super::*;
const AXES: [[i8; 3]; 6] = [
    [1, -3, -2],
    [-1, 3, -2],
    [2, 1, 3],
    [-2, 1, -3],
    [3, 1, -2],
    [-3, -1, -2],
];
fn index(axis: i8) -> usize {
    axis.unsigned_abs() as usize - 1
}
fn axis(p: V, a: i8) -> f64 {
    a.signum() as f64 * p[index(a)]
}
fn slope(t: f64) -> f64 {
    if t == 0. {
        -1.
    } else if t == 1. {
        1.
    } else {
        ((t - 0.5) * PI / 2.).tan()
    }
}

pub(crate) fn direction(face: usize, x: f64, z: f64) -> V {
    let mut v = V::ZERO;
    for (a, t) in AXES[face].into_iter().zip([1., slope(x), slope(z)]) {
        v[index(a)] = t * (a.signum() as f64);
    }
    v / v.length()
}

// Unclamped tangent coordinates also cover the diffusion model's overlap.
pub(crate) fn project(up: V, face: usize) -> Option<(f64, f64)> {
    let [normal, east, south] = AXES[face];
    let depth = axis(up, normal);
    if depth <= 0. {
        return None;
    }
    let along = |a| 0.5 + 2. * (axis(up, a) / depth).atan() / PI;
    Some((along(east), along(south)))
}

pub(crate) fn locate(up: V) -> (usize, f64, f64) {
    let face = AXES
        .iter()
        .position(|a| axis(up, a[0]) == up.abs().max_element())
        .unwrap();
    let (x, z) = project(up, face).unwrap();
    (face, sat(x), sat(z))
}

pub(crate) fn neighbor(face: usize, x: i32, z: i32, n: usize) -> Option<usize> {
    let size = n as i32;
    let outer = |i| !(0..size).contains(&i);
    let id = |f: usize, u: i32, v: i32| (f * n + v as usize) * n + u as usize;
    let [normal, east, south] = AXES[face];
    let axis = match (outer(x), outer(z)) {
        (true, true) => return None,
        (false, false) => return Some(id(face, x, z)),
        (true, false) => {
            if x < 0 {
                -east
            } else {
                east
            }
        }
        (false, true) => {
            if z < 0 {
                -south
            } else {
                south
            }
        }
    };
    let f = AXES.iter().position(|a| a[0] == axis).unwrap();
    let coord = |a| {
        if a == normal {
            size - 1
        } else if a == -normal {
            0
        } else if a == east {
            x
        } else if a == -east {
            size - 1 - x
        } else if a == south {
            z
        } else {
            size - 1 - z
        }
    };
    Some(id(f, coord(AXES[f][1]), coord(AXES[f][2])))
}

pub(crate) struct Grid {
    n: usize,
    data: Vec<f32>,
}
impl Grid {
    // Each corner has three incident cells. Sample the same vertices on both sides.
    pub fn centered(n: usize, values: &[f32]) -> Self {
        let mut data = Vec::with_capacity(6 * (n + 1) * (n + 1));
        for f in 0..6 {
            for z in 0..=n as i32 {
                for x in 0..=n as i32 {
                    let mut sum = 0.;
                    let mut count = 0.;
                    for dz in -1..=0 {
                        for dx in -1..=0 {
                            if let Some(i) = neighbor(f, x + dx, z + dz, n) {
                                sum += values[i] as f64;
                                count += 1.;
                            }
                        }
                    }
                    data.push((sum / count) as f32);
                }
            }
        }
        Self { n, data }
    }
    pub fn at(&self, up: V) -> f64 {
        let (face, x, z) = locate(up);
        let n = self.n;
        let u = x * n as f64;
        let v = z * n as f64;
        let i = (u as usize).min(n - 1);
        let j = (v as usize).min(n - 1);
        let k = (face * (n + 1) + j) * (n + 1) + i;
        let row = |a: usize| mix(self.data[a] as f64, self.data[a + 1] as f64, u - i as f64);
        mix(row(k), row(k + n + 1), v - j as f64)
    }
}
