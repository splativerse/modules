//! Optional cached elevation sample. Only its detrended slopes are reused.
//! A missing sample cannot silently select a different terrain revision.
use super::*;
use std::sync::Arc;

const SIZE: usize = 320;
fn blur(input: &[f32]) -> Vec<f32> {
    let mut result = vec![0.; input.len()];
    for y in 0..SIZE {
        let at = |x: i32| input[y * SIZE + x.clamp(0, SIZE as i32 - 1) as usize] as f64;
        let mut sum: f64 = (-15..=15).map(at).sum();
        for x in 0..SIZE {
            result[x * SIZE + y] = (sum / 31.) as f32;
            sum += at(x as i32 + 16) - at(x as i32 - 15);
        }
    }
    result
}

fn texture(raw: &[u8], offset: usize) -> Result<Vec<f32>, Invalid> {
    let crop: Vec<_> = (0..SIZE * SIZE)
        .map(|i| {
            let j = 2 * (offset + i % SIZE + 1024 * (i / SIZE));
            i16::from_le_bytes([raw[j], raw[j + 1]]) as f32 / 20.
        })
        .collect();
    let base = blur(&blur(&blur(&blur(&crop))));
    let residual = |i: usize| crop[i] as f64 - base[i] as f64;
    let fade = |i| 0.5 + 0.5 * (PI * i as f64 / 64.).cos();
    let mut data: Vec<_> = (0..65536)
        .map(|k| {
            let (x, y) = (k % 256, k / 256);
            let row = |j| {
                let i = x + SIZE * j;
                if x < 64 {
                    mix(residual(i), residual(i + 256), fade(x))
                } else {
                    residual(i)
                }
            };
            (if y < 64 {
                mix(row(y), row(y + 256), fade(y))
            } else {
                row(y)
            }) as f32
        })
        .collect();
    let rms = (data.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / 65536.).sqrt();
    if rms == 0. {
        return Err(Invalid("flat relief sample"));
    }
    for v in &mut data {
        *v = (*v as f64 / rms) as f32;
    }
    Ok(data)
}

pub struct Relief([Vec<f32>; 3], pub(crate) String);
impl Relief {
    /// One 1024-square block of signed little-endian heights in 5 cm units.
    pub fn decode(raw: &[u8]) -> Result<Self, Invalid> {
        if raw.len() != 1024 * 1024 * 2 {
            return Err(Invalid("relief extent"));
        }
        use sha2::{Digest, Sha256};
        Ok(Self(
            [texture(raw, 0)?, texture(raw, 340)?, texture(raw, 700)?],
            format!("{:x}", Sha256::digest(raw)),
        ))
    }
}
struct Band {
    pitch: f64,
    amp: f64,
    c: f64,
    s: f64,
    u: f64,
    v: f64,
}
pub struct Detail {
    maps: Arc<Relief>,
    bands: [Band; 4],
    gain: f64,
    radius: f64,
    noise: Noise,
}
impl Detail {
    pub fn new(p: Recipe, maps: Arc<Relief>) -> Self {
        let mut rng = Random(p.land_seed ^ 0x71bc);
        let bands = [(870., 124.), (90., 44.), (11., 6.), (1.4, 0.8)].map(|(pitch, amp)| {
            let (s, c) = (2. * PI * rng.next()).sin_cos();
            Band {
                pitch,
                amp,
                c,
                s,
                u: rng.next() * 256.,
                v: rng.next() * 256.,
            }
        });
        Self {
            maps,
            bands,
            gain: p.detail_pct as f64 / 100. * (p.peak_km / 4.).sqrt(),
            radius: p.radius_km * 1000.,
            noise: Noise::new(p.land_seed ^ 0xe16a),
        }
    }
    pub fn height(&self, up: V, h: f64, g: &plates::Crust, fill: f64, footprint: f64) -> f64 {
        if footprint >= 14000. {
            return h;
        }
        let weights = V::from_array(up.to_array().map(|x| x.powi(6)));
        let mut sum = 0.;
        for (
            i,
            &Band {
                pitch,
                amp,
                c,
                s,
                u,
                v,
            },
        ) in self.bands.iter().enumerate()
        {
            let weight = sat(2. - footprint / (pitch * 8.));
            if weight == 0. {
                break;
            }
            let [a, b, d] = (up * (self.radius / pitch)).to_array();
            let du = u + 31. * self.noise.at(a / 142., b / 142., d / 142.);
            let dv = v + 31. * self.noise.at(b / 142. + 17., d / 142., a / 142.);
            let grid = &self.maps.0[i % 3];
            let read = |m: f64, n: f64| {
                let x = m * c - n * s + du;
                let y = n * c + m * s + dv;
                let (x0, y0) = (x.floor() as i64, y.floor() as i64);
                let at = |a: i64, b: i64| grid[((b & 255) * 256 + (a & 255)) as usize] as f64;
                let row = |j| mix(at(x0, j), at(x0 + 1, j), x - x.floor());
                mix(row(y0), row(y0 + 1), y - y.floor())
            };
            sum += weight * amp * weights.dot(V::new(read(b, d), read(d, a), read(a, b)));
        }
        let mountain = sat(1.65 * g.convergence + 0.65 * g.rift + h.max(0.) / 4800.);
        let shelf = (-h.abs() / 240.).exp();
        let relief = mix(
            if h < 0. {
                0.21 + 0.58 * g.rift
            } else {
                0.23 + 0.81 * mountain
            },
            0.83,
            shelf,
        );
        let change = self.gain * relief * (1. - 0.82 * sat(fill / 160.)) * sum / weights.length();
        let limit = h.abs() * 0.85 + shelf * 220.;
        h + limit * change / limit.hypot(change)
    }
}
