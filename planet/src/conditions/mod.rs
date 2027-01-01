//! Compose independent water and atmosphere fields against the signed survey.
use super::Terrain;
pub use atmos::Climate;
use sha2::{Digest, Sha256};
use splat_provider::Invalid;
pub use weather_grid::SECONDS as TICK_SECONDS;
use weather_grid::*;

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
    pub fn generate(terrain: &Terrain, climate: Climate, tick: u32) -> Result<Self, Invalid> {
        Self::build(terrain, climate, tick, false)
    }
    fn build(terrain: &Terrain, climate: Climate, tick: u32, dry: bool) -> Result<Self, Invalid> {
        let wind = climate
            .generate(terrain.recipe.radius_km * 1000., tick)
            .ok_or(Invalid("unsupported water atmosphere"))?;
        let ground = hydros::surface(terrain.boundary(), &wind, dry);
        let waves = (!dry).then(|| hydros::waves(&ground, &wind));
        let sky = atmos::Sky::new(&wind);
        let upper = sky.upper(&wind, &ground);
        let revision = format!(
            "planet-water-air-v2/{}/{}/{}/{}",
            terrain.id(),
            if dry { "dry" } else { "mixed" },
            format_args!("{:x}", Sha256::digest(climate.identity())),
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
        let (kind, base_m, top_m, tau) = match atmos::cloud(&w, &self.wind) {
            None => ("Clear air", None, None, 0.),
            Some((k, b, t, a)) => (k, Some(b), Some(t), a),
        };
        let seed = self
            .wind
            .seed
            .wrapping_add(id.wrapping_add(1).wrapping_mul(0x78b5299d));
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
                hs_m: 4. * ((a[0] + a[1]) / wet / hydros::stiffness(&self.wind)).sqrt(),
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
        match atmos::cloud(&w, &self.wind) {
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
        4. / hydros::stiffness(&self.wind).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{checks::mixed, Planet, Provider, Relief, Source};
    fn reference_climate() -> Climate {
        Climate {
            seed: 1729,
            gravity: 9.81,
            pressure_hpa: 1000.,
            temperature_c: 21.,
            humidity: 74.,
            eddies: 14,
            projection_pct: 7.,
            jet: 1.,
            bands: 1.,
            spin: 1.,
        }
    }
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
                let c = Conditions::build(&terrain, reference_climate(), tick, index == 0).unwrap();
                compare(&control, "fluid", &c.wind.air);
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
