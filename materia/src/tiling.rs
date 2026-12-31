//! World-space material sampling from the studies' `materials/tiling.js`.
//! Use a shared origin, tile width and seed across adjacent terrain patches.

/// Unwrapped texture coordinates with a top-left image origin.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Tap {
    pub u: f64,
    pub v: f64,
    pub weight: f64,
    /// Rotation from world X/Z into the top-left image frame.
    #[serde(skip_serializing_if = "zero")]
    pub rotation_rad: f64,
}

fn zero(angle: &f64) -> bool {
    *angle == 0.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PatchSamples {
    Grid(Tap),
    World([Tap; 3]),
}

impl PatchSamples {
    pub fn taps(&self) -> &[Tap] {
        match self {
            Self::Grid(tap) => std::slice::from_ref(tap),
            Self::World(taps) => taps,
        }
    }

    /// Select the first strongest tap for discrete features, as in ground.js worldAt.
    pub fn dominant(&self) -> &Tap {
        let taps = self.taps();
        let mut best = &taps[0];
        for tap in &taps[1..] {
            if tap.weight > best.weight {
                best = tap;
            }
        }
        best
    }

    /// Sample all aligned linear channels at each tap. The caller handles UV wrapping.
    pub fn blend<const N: usize>(&self, mut sample: impl FnMut(f64, f64) -> [f64; N]) -> [f64; N] {
        let mut result = [0.0; N];
        for tap in self.taps() {
            for (channel, value) in result.iter_mut().zip(sample(tap.u, tap.v)) {
                *channel += tap.weight * value;
            }
        }
        result
    }
}

fn offset(i: u32, j: u32, seed: u32, rotated: bool) -> (f64, f64) {
    // Math.imul and >>> in the study retain the low 32 bits.
    let x = i.wrapping_mul(1_597_334_677);
    let y = j.wrapping_mul(3_812_015_801);
    let mut h = (if rotated { x.wrapping_add(y) } else { x ^ y }) ^ seed;
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^= h >> 16;
    (f64::from(h & 65535) / 65536.0, f64::from(h >> 16) / 65536.0)
}

/// Translate one tile across a triangular lattice, or sample the regular grid
/// when `world` is false. X and Z are in metres, Y is up. Returns `None` for
/// invalid scales, nonfinite coordinates or lattice indices beyond safe f64 integers.
///
/// ```
/// use materia::tiling::patch_samples;
/// use std::f64::consts::TAU;
///
/// let patch = patch_samples(-0.3, 0.2, 1.0, 1729, true).unwrap();
/// let [height, roughness] = patch.blend(|u, v| {
///     let ridge = (u * TAU).sin() * (v * TAU).cos();
///     [0.5 + 0.5 * ridge, 0.7 - 0.1 * ridge]
/// });
/// assert!((roughness + 0.2 * height - 0.8).abs() < 1e-12);
/// ```
pub fn patch_samples(
    x_m: f64,
    z_m: f64,
    tile_m: f64,
    seed: u32,
    world: bool,
) -> Option<PatchSamples> {
    sample(x_m, z_m, tile_m, seed, world, false)
}

/// Studies worldSampler 2. Bend the weight lattice while preserving the
/// physical scale of each patch. Use each tap's rotation for normal maps.
pub fn rotated_samples(
    x_m: f64,
    z_m: f64,
    tile_m: f64,
    seed: u32,
    world: bool,
) -> Option<PatchSamples> {
    sample(x_m, z_m, tile_m, seed, world, true)
}

fn sample(
    x_m: f64,
    z_m: f64,
    tile_m: f64,
    seed: u32,
    world: bool,
    rotated: bool,
) -> Option<PatchSamples> {
    if !tile_m.is_finite() || tile_m <= 0.0 {
        return None;
    }
    let u = x_m / tile_m;
    let v = z_m / tile_m;
    if !u.is_finite() || !v.is_finite() {
        return None;
    }
    if !world {
        return Some(PatchSamples::Grid(Tap {
            u: u + 0.5,
            v: v + 0.5,
            weight: 1.0,
            rotation_rad: 0.0,
        }));
    }

    let mut a = (u - v * 0.57735026919) * 1.35;
    let mut b = v * 1.55884572681;
    if rotated {
        a += 0.31 * (2.17 * v + 0.51 * u).sin();
        b += 0.27 * (1.43 * u - 0.84 * v).sin();
    }
    let (i, j) = (a.floor(), b.floor());
    if !i.is_finite() || !j.is_finite() || i.abs().max(j.abs()) >= (1_u64 << 53) as f64 {
        return None;
    }
    let (s, t) = (a - i, b - j);
    // Keep signed coordinates for rotation about the lattice vertex.
    let (next_i, next_j) = (i + 1.0, j + 1.0);
    let triangle = if s + t <= 1.0 {
        [(i, j, 1.0 - s - t), (next_i, j, s), (i, next_j, t)]
    } else {
        [
            (next_i, next_j, s + t - 1.0),
            (next_i, j, 1.0 - t),
            (i, next_j, 1.0 - s),
        ]
    };
    let taps = triangle.map(|(i, j, w)| {
        let (du, dv) = offset(i as i64 as u32, j as i64 as u32, seed, rotated);
        let (u, v, rotation_rad) = if rotated {
            let angle = ((du * 7.0).fract() - 0.5) * 1.72;
            let (sin, cos) = angle.sin_cos();
            let x = u - (i + j * 0.5) / 1.35;
            let z = v - j / 1.55884572681;
            (du + cos * x - sin * z, dv + sin * x + cos * z, angle)
        } else {
            (u + 0.5 + du, v + 0.5 + dv, 0.0)
        };
        Tap {
            u,
            v,
            weight: w.powi(4),
            rotation_rad,
        }
    });
    let total = taps.iter().map(|tap| tap.weight).sum::<f64>();
    Some(PatchSamples::World(taps.map(|tap| Tap {
        weight: tap.weight / total,
        ..tap
    })))
}
