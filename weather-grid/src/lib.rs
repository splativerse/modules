//! Spherical field contract. +Y north, +X at zero longitude, +Z east.
//! The first and last rows repeat their respective pole at each longitude.
pub use glam::DVec3 as V;
use std::f64::consts::PI;
pub const COUNT: usize = 128 * 65;
pub const STEP: f64 = PI / 64.;
pub const SECONDS: f64 = 10800.;
pub type Grid<const N: usize> = Vec<[f32; N]>;

pub fn point(i: usize) -> V {
    let y = ((i / 128) as f64 * STEP - PI / 2.).sin();
    let r = (1. - y * y).sqrt();
    let (s, c) = ((i % 128) as f64 * STEP).sin_cos();
    V::new(c * r, y, s * r)
}
pub fn vec3(a: &[f32]) -> V {
    V::new(a[0] as f64, a[1] as f64, a[2] as f64)
}
pub fn sample<const N: usize>(grid: &[[f32; N]], p: V) -> [f64; N] {
    let u = p.z.atan2(p.x) / STEP + 128.;
    let v = p.y.atan2((p.x * p.x + p.z * p.z).sqrt()) / STEP + 32.;
    let (i, j) = (u as usize, (v as usize).min(63));
    let (du, dv) = (u - i as f64, v - j as f64);
    std::array::from_fn(|k| {
        let row = |r: usize| {
            (1. - du) * grid[r * 128 + i % 128][k] as f64
                + du * grid[r * 128 + (i + 1) % 128][k] as f64
        };
        (1. - dv) * row(j) + dv * row(j + 1)
    })
}

/// Lower wind xyz m/s, temperature C, humidity %, convergence /s, lift km,
/// shear m/s/km and front strength. Hydros also consumes the daily mean
/// and eight velocities at six-hour intervals, newest first.
pub struct Wind {
    pub air: Grid<9>,
    pub daily: Grid<3>,
    /// Mean near-surface air temperature over the available last 24 h.
    pub daily_c: Vec<f32>,
    pub history: [Grid<3>; 8],
    pub storms: Vec<[f64; 6]>,
    pub tick: u32,
    pub radius_m: f64,
    pub gravity: f64,
    pub pressure_hpa: f64,
    pub seed: u32,
    pub humidity: f64,
}
impl Wind {
    pub fn angular_step(&self) -> f64 {
        SECONDS / self.radius_m
    }
}
