//! Mixed coast, in Studies axes (+X at the prime meridian, +Y north).
//! Only the atmospheric forcing is external. Build the coupled fields against
//! the same signed survey as the surface pages, once per absolute tick.
use super::{Terrain, PI, V};
use sha2::{Digest, Sha256};
use splat_provider::Invalid;
use std::io::Read;

mod atmos;
mod column;
mod hydros;
const COUNT: usize = 128 * 65;
const STEP: f64 = PI / 64.;
const RADIUS: f64 = 6371000.;
const SECONDS: f64 = 10800.;
const DT: f64 = SECONDS / RADIUS;
type Grid<const N: usize> = Vec<[f32; N]>;

struct Wind {
    air: Grid<9>,
    daily: Grid<3>,
    history: [Grid<3>; 8],
    storms: [[f64; 6]; 14],
    tick: u32,
}
impl Wind {
    fn load(path: &std::path::Path, tick: u32) -> Result<Self, Invalid> {
        // Pin the external solver inputs, including velocity history and
        // storm axes. No placement decisions or rendered fields in the file.
        let expected = match tick {
            64 => "42b1ac80537735f4365e3c87d7329d152e9bfe4e4ebf14aa9bdfc974401a1c4c",
            65 => "322d4cd9df0b97d3ba1c960e2cdd23b458333728b015ff1c4c6a9231fe314d20",
            _ => return Err(Invalid("unsupported wind tick")),
        };
        let mut bytes = Vec::new();
        std::fs::File::open(path.join(format!("wind-{tick}.bin")))
            .and_then(|f| {
                f.take((COUNT * 36 * 4 + 14 * 6 * 8 + 1) as u64)
                    .read_to_end(&mut bytes)
            })
            .map_err(|_| Invalid("missing wind forcing"))?;
        if format!("{:x}", Sha256::digest(&bytes)) != expected {
            return Err(Invalid("wrong wind forcing"));
        }
        let (rows, tracks) = bytes.split_at(COUNT * 36 * 4);
        let mut a = rows
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(f32::from_le_bytes);
        let mut b = tracks
            .as_chunks::<8>()
            .0
            .iter()
            .copied()
            .map(f64::from_le_bytes);
        Ok(Self {
            air: (0..COUNT)
                .map(|_| std::array::from_fn(|_| a.next().unwrap()))
                .collect(),
            daily: (0..COUNT)
                .map(|_| std::array::from_fn(|_| a.next().unwrap()))
                .collect(),
            history: std::array::from_fn(|_| {
                (0..COUNT)
                    .map(|_| std::array::from_fn(|_| a.next().unwrap()))
                    .collect()
            }),
            storms: std::array::from_fn(|_| std::array::from_fn(|_| b.next().unwrap())),
            tick,
        })
    }
}

fn point(i: usize) -> V {
    let y = ((i / 128) as f64 * STEP - PI / 2.).sin();
    let r = (1. - y * y).sqrt();
    let (s, c) = ((i % 128) as f64 * STEP).sin_cos();
    V::new(c * r, y, s * r)
}
fn vec3(a: &[f32]) -> V {
    V::new(a[0] as f64, a[1] as f64, a[2] as f64)
}
fn sample<const N: usize>(grid: &[[f32; N]], p: V) -> [f64; N] {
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
#[derive(serde::Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Parcel {
    pub id: u32,
    pub seed: u32,
    pub kind: &'static str,
    pub ground_m: f64,
    pub base_m: Option<f64>,
    pub top_m: Option<f64>,
    pub tau: f64,
    pub veil: f64,
    pub wind_ms: [f64; 3],
    pub rh: f64,
    pub temp_c: f64,
    pub lift_km: f64,
}
#[derive(serde::Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Water {
    pub current_ms: [f64; 3],
    pub wind_sea_jm2: f64,
    pub swell_jm2: f64,
    pub flux_wm: [f64; 3],
    pub hs_m: f64,
}
#[derive(serde::Serialize, Debug)]
pub struct Observation {
    pub water: Option<Water>,
    pub parcel: Parcel,
}

/// One self-contained weather snapshot. Public directions and vectors are
/// in host body axes, +Z at zero longitude. Local fields stay in Studies axes.
pub struct Conditions {
    wind: Wind,
    sky: atmos::Sky,
    ground: Grid<11>,
    upper: Grid<5>,
    waves: Option<Grid<8>>,
    pub revision: String,
}
fn axes(p: V) -> V {
    V::new(p.z, p.y, p.x)
}
impl Conditions {
    pub fn local(terrain: &Terrain, tick: u32) -> Result<Self, Invalid> {
        let dir = std::env::var_os("SPLATIVERSE_PLANET_FORCING")
            .ok_or(Invalid("missing wind directory"))?;
        Self::build(terrain, Wind::load(dir.as_ref(), tick)?, false)
    }
    fn build(terrain: &Terrain, wind: Wind, dry: bool) -> Result<Self, Invalid> {
        if terrain.recipe.radius_km * 1000. != RADIUS {
            return Err(Invalid("wind forcing radius"));
        }
        let ground = hydros::surface(terrain, &wind, dry);
        let waves = (!dry).then(|| hydros::waves(&ground, &wind));
        let sky = atmos::Sky::new(&wind);
        let upper = sky.upper(&wind, &ground);
        let revision = format!(
            "planet-water-air-v1/{}/{}/{}/{}",
            terrain.id(),
            if dry { "dry" } else { "mixed" },
            1729,
            wind.tick
        );
        Ok(Self {
            wind,
            sky,
            ground,
            upper,
            waves,
            revision,
        })
    }
    pub fn observe(&self, id: u32, up: [f64; 3]) -> Result<Observation, Invalid> {
        let p = axes(V::from_array(up));
        if !p.is_finite() || (p.length_squared() - 1.).abs() > 1e-8 {
            return Err(Invalid("weather direction"));
        }
        let w = self.sky.local(&self.wind, &self.ground, p);
        let (kind, base_m, top_m, tau) = match column::cloud(&w) {
            None => ("Clear air", None, None, 0.),
            Some((k, b, t, a)) => (k, Some(b), Some(t), a),
        };
        let seed = 1729u32.wrapping_add(id.wrapping_add(1).wrapping_mul(0x78b5299d));
        let parcel = Parcel {
            id,
            seed,
            kind,
            ground_m: w.ground_m,
            base_m,
            top_m,
            tau,
            veil: sample(&self.upper, p)[4],
            wind_ms: axes(w.wind).to_array(),
            rh: w.rh,
            temp_c: w.temp,
            lift_km: w.lift,
        };
        let water = self.waves.as_ref().and_then(|waves| {
            let a = sample(waves, p);
            let wet = a[6] / hydros::DEPTH;
            if wet < 0.5 {
                return None;
            }
            let current = V::from_slice(&sample(&self.ground, p)[8..]);
            let flux = V::from_slice(&a[2..]) / wet;
            Some(Water {
                current_ms: axes(current).to_array(),
                wind_sea_jm2: a[0] / wet,
                swell_jm2: a[1] / wet,
                flux_wm: axes(flux - p * flux.dot(p)).to_array(),
                hs_m: 4. * ((a[0] + a[1]) / wet / hydros::STIFFNESS).sqrt(),
            })
        });
        Ok(Observation { water, parcel })
    }
}

impl Conditions {
    pub const WAVELENGTH_M: f64 = hydros::WAVELENGTH;
    pub const SURFACE_WIND: f64 = hydros::SURFACE_WIND;

    fn cloud_row(&self, p: V) -> [f32; 3] {
        let w = self.sky.local(&self.wind, &self.ground, p);
        match column::cloud(&w) {
            Some((_, b, t, tau)) => [
                (w.cover * (-(-tau).exp_m1())) as f32,
                (w.ground_m + b) as f32,
                (t - b) as f32,
            ],
            None => [0.; 3],
        }
    }

    /// One regional inset for the nonlinear cloud column. The wind grid
    /// alone cannot distinguish a shallow layer from nearby towers.
    pub fn detail(&self, [lat, lon]: [f64; 2]) -> Result<Vec<[f32; 3]>, Invalid> {
        if !(lat.abs() <= 90. && lon.abs() <= 180.) {
            return Err(Invalid("weather anchor"));
        }
        // Local tangent basis in Studies axes. The central spacing is
        // about 4.9 km. Preserve detail through the first 78 km, then
        // widen the lattice continuously to cover the visible region.
        let (a, b) = lat.to_radians().sin_cos();
        let (s, c) = lon.to_radians().sin_cos();
        let center = V::new(b * c, a, b * s);
        let east = V::new(-s, 0., c);
        let north = V::new(-a * c, b, -a * s);
        let offset = |i: i32| {
            let x = (i - 48) as f64;
            let extra = 0.25 * (x.abs() - 16.).max(0.).powi(2);
            (x + extra.copysign(x)) * STEP / 64.
        };
        Ok((0..97 * 97)
            .map(|i| {
                let p = center + east * offset(i % 97) + north * offset(i / 97);
                self.cloud_row(p.normalize())
            })
            .collect())
    }

    /// Regular latitude rows, longitude increasing from zero. The renderer
    /// interpolates the projected cover and shape, never runs the parcel solver.
    /// Vectors are in body axes. Water energy stays extensive across a coastline.
    pub fn rows(&self) -> Vec<[f32; 16]> {
        (0..COUNT)
            .map(|i| {
                let [cover, base, depth] = self.cloud_row(point(i));
                let g = self.ground[i];
                let sea = self.waves.as_ref().map_or([0.; 8], |a| a[i]);
                let [x, y, z] = axes(vec3(&self.wind.air[i])).as_vec3().to_array();
                [
                    cover,
                    base,
                    depth,
                    self.upper[i][4],
                    x,
                    y,
                    z,
                    g[10],
                    g[9],
                    g[8],
                    sea[4],
                    sea[3],
                    sea[2],
                    sea[0],
                    sea[1],
                    g[0],
                ]
            })
            .collect()
    }
    pub fn tick(&self) -> u32 {
        self.wind.tick
    }
    pub fn height_per_sqrt_energy(&self) -> f64 {
        4. / hydros::STIFFNESS.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{checks::mixed, Planet, Provider, Relief, Source};
    fn compare<const N: usize>(dir: &std::path::Path, name: &str, grid: &Grid<N>) {
        let bytes = std::fs::read(dir.join(format!("{name}.f32"))).unwrap();
        assert_eq!(grid.len(), COUNT);
        assert_eq!(bytes.len(), COUNT * N * 4);
        let mut worst = [0f64; N];
        for (i, (&value, word)) in grid
            .iter()
            .flatten()
            .zip(bytes.as_chunks::<4>().0.iter().copied())
            .enumerate()
        {
            let expected = f32::from_le_bytes(word);
            assert!(value.is_finite());
            worst[i % N] = worst[i % N].max((value as f64 - expected as f64).abs());
        }
        eprintln!("{name} max deltas {worst:?}");
        assert!(worst.iter().all(|&x| x < 0.00001));
    }
    #[test]
    fn longitude_wrap_and_poles() {
        let grid: Grid<3> = (0..COUNT).map(|i| point(i).as_vec3().to_array()).collect();
        for p in [V::Y, -V::Y, V::X, -V::X, V::Z, -V::Z] {
            assert!((V::from_array(sample(&grid, p)) - p).length() < 1e-7);
        }
        let side = V::Z * 1e-9;
        for p in [V::X, -V::X] {
            assert!(
                (V::from_array(sample(&grid, p - side)) - V::from_array(sample(&grid, p + side)))
                    .length()
                    < 3e-9
            );
        }
    }
    #[test]
    fn wrong_forcing_rejected_before_decode() {
        let dir = std::env::temp_dir().join(format!("planet-wind-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("wind-64.bin");
        std::fs::write(&path, [0; 16]).unwrap();
        assert!(Wind::load(&dir, 64).is_err());
        assert!(Wind::load(&dir, 63).is_err());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    #[ignore = "generate Studies field controls and wind forcing"]
    fn compare_fields() {
        let path = |k| std::path::PathBuf::from(std::env::var_os(k).unwrap());
        let dir = path("PLANET_FIELDS");
        let relief =
            Relief::decode(&std::fs::read(path("PLANET_REFERENCE").join("coast.i16")).unwrap())
                .unwrap();
        let terrain = Planet::generate(
            7,
            Source {
                recipe: mixed(),
                relief: Some(std::sync::Arc::new(relief)),
            },
        )
        .unwrap();
        for tick in [64, 65, 64] {
            let now = std::time::Instant::now();
            let control = dir.join(tick.to_string());
            let expected: serde_json::Value =
                serde_json::from_slice(&std::fs::read(control.join("manifest.json")).unwrap())
                    .unwrap();
            for (index, side) in ["left", "right"].into_iter().enumerate() {
                let c = Conditions::build(&terrain, Wind::load(&dir, tick).unwrap(), index == 0)
                    .unwrap();
                compare(&control, &format!("{side}-surface"), &c.ground);
                compare(&control, &format!("{side}-upper"), &c.upper);
                if let Some(grid) = &c.waves {
                    compare(&control, "right-waves", grid);
                }
                let sites = expected["sides"][index]["sites"].as_array().unwrap();
                assert_eq!(sites.len(), 512);
                let mut clouds = 0;
                for site in sites {
                    let up = axes(V::from_array(
                        serde_json::from_value(site["xyz"].clone()).unwrap(),
                    ));
                    let parcel = c
                        .observe(site["id"].as_u64().unwrap() as u32, up.to_array())
                        .unwrap()
                        .parcel;
                    clouds += usize::from(parcel.base_m.is_some());
                    let actual = serde_json::to_value(parcel).unwrap();
                    for key in ["kind", "id", "seed"] {
                        assert_eq!(actual[key], site[key], "{site}");
                    }
                    for key in ["groundM", "baseM", "topM", "tau", "veil"] {
                        if site[key].is_null() {
                            assert!(actual[key].is_null())
                        } else {
                            assert!(
                                (actual[key].as_f64().unwrap() - site[key].as_f64().unwrap()).abs()
                                    < 1e-6,
                                "{key}: {actual} vs {site}"
                            );
                        }
                    }
                }
                eprintln!("{side} {clouds} cloudy");
            }
            eprintln!("tick {tick} {:?}", now.elapsed());
        }
    }
}
