//! Compose independent water and atmosphere fields against the signed survey.
use super::Terrain;
pub use atmos::{BodyClimate, Climate, LOWER, UPPER};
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
    pub lower: Option<atmos::Column>,
    pub upper: atmos::Veil,
    pub condensates: [&'static str; 2],
    pub wind_ms: [f64; 3],
    pub upper_wind_ms: [f64; 3],
    pub humid_fetch: f64,
    pub orographic_rise_km: f64,
    pub rain_kg_m2_day: f64,
    pub snow_kg_m2_day: f64,
    pub rh: f64,
    pub temp_c: f64,
    pub lift_km: f64,
}
#[derive(serde::Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Water {
    pub ice_fraction: f64,
    pub supply: f64,
    pub evaporation_kg_m2: f64,
    pub fetch_m: f64,
    pub surface_speed_ms: f64,
    pub temperature_k: f64,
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

/// Boundary condition for the water reservoir.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reservoir {
    #[default]
    Prescribed,
    AirTemperature,
}

/// One self-contained weather snapshot. Public directions and vectors are
/// in host body axes, +Z at zero longitude. Local fields stay in Studies axes.
pub struct Conditions {
    pub(crate) terrain_id: String,
    clear: bool,
    wind: Wind,
    sky: atmos::Sky,
    ground: Grid<11>,
    upper: Grid<5>,
    waves: Option<Grid<8>>,
    delivery: std::sync::OnceLock<Grid<3>>,
    pub revision: String,
}
fn axes(p: V) -> V {
    V::new(p.z, p.y, p.x)
}
impl Conditions {
    pub fn generate(terrain: &Terrain, climate: Climate, tick: u32) -> Result<Self, Invalid> {
        Self::build(terrain, climate, tick, false, Reservoir::AirTemperature)
    }
    pub fn with_reservoir(
        terrain: &Terrain,
        climate: Climate,
        tick: u32,
        reservoir: Reservoir,
    ) -> Result<Self, Invalid> {
        Self::build(terrain, climate, tick, false, reservoir)
    }
    fn build(
        terrain: &Terrain,
        climate: Climate,
        tick: u32,
        dry: bool,
        reservoir: Reservoir,
    ) -> Result<Self, Invalid> {
        let wind = climate
            .generate(terrain.recipe.radius_km * 1000., tick)
            .ok_or(Invalid("unsupported water atmosphere"))?;
        let thermal = reservoir == Reservoir::AirTemperature;
        let ground = hydros::surface(terrain.boundary(), &wind, dry, thermal);
        let waves = (!dry).then(|| hydros::waves(&ground, &wind));
        let sky = atmos::Sky::new(&wind);
        let upper = sky.upper(&wind, &ground);
        // A four-survey ID plus the climate key exceeds the 512-byte
        // weather-grid header limit. Keep the full ID on the surface offer.
        let ground_id = match terrain.recipe.relief_model {
            Some(super::ReliefModel::Mosaic(_)) => {
                format!("sha256-{:x}", Sha256::digest(terrain.id()))
            }
            _ => terrain.id().to_owned(),
        };
        let revision = format!(
            "planet-water-air-v3/{}/{}/{}/{}",
            ground_id,
            if dry {
                "dry"
            } else if thermal {
                "thermal-v1"
            } else {
                "mixed"
            },
            format_args!("{:x}", Sha256::digest(climate.identity())),
            wind.tick
        );
        Ok(Self {
            terrain_id: terrain.id().to_owned(),
            clear: false,
            wind,
            sky,
            ground,
            upper,
            waves,
            delivery: std::sync::OnceLock::new(),
            revision,
        })
    }
    pub fn clear(&self) -> bool {
        self.clear
    }
    /// A known zero cloud fraction excludes both layers, including the
    /// nonlinear inset. The upper wind still transports air over the sea.
    pub fn without_clouds(mut self) -> Self {
        if !self.clear {
            self.revision.push_str("/clear-v1");
            self.clear = true;
            self.delivery.take();
            for row in self.upper.iter_mut() {
                row[4] = 0.;
            }
        }
        self
    }
    fn veil(&self, w: &atmos::Local, loft: f64) -> atmos::Veil {
        let mut upper = atmos::Veil::from_local(w, loft);
        if self.clear {
            upper.tau = 0.;
        }
        upper
    }
    fn lower(&self, w: &atmos::Local, loft: f64, veil: f64) -> Option<atmos::Column> {
        if self.clear {
            return None;
        }
        atmos::cloud(w, &self.wind, loft, veil)
    }
    pub fn observe(&self, id: u32, up: [f64; 3]) -> Result<Observation, Invalid> {
        let p = axes(V::from_array(up));
        if !p.is_finite() || (p.length_squared() - 1.).abs() > 1e-8 {
            return Err(Invalid("weather direction"));
        }
        let w = self.sky.local(&self.wind, &self.ground, p);
        let [uz, uy, ux, loft, veil] = sample(&self.upper, p);
        let ground = sample(&self.ground, p);
        let delivery = self.precipitation()(V::from_array(up));
        let lower = self.lower(&w, loft, veil);
        let (kind, base_m, top_m, tau) = match lower {
            None => ("Clear air", None, None, 0.),
            Some(c) => (c.kind, Some(c.base_m), Some(c.top_m), c.tau),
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
            veil,
            lower,
            upper: self.veil(&w, loft),
            condensates: [LOWER, UPPER],
            wind_ms: axes(w.wind).to_array(),
            upper_wind_ms: [ux, uy, uz],
            humid_fetch: ground[5],
            orographic_rise_km: ground[6],
            rain_kg_m2_day: delivery.rain_kg_m2_day,
            snow_kg_m2_day: delivery.snow_kg_m2_day,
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
            let current = V::from_slice(&ground[8..]);
            let flux = V::from_slice(&a[2..]) / wet;
            Some(Water {
                ice_fraction: (ground[1] / wet).clamp(0., 1.),
                temperature_k: ground[7] / wet,
                supply: ground[4] / wet,
                evaporation_kg_m2: ground[3] / wet,
                fetch_m: a[5] / wet,
                surface_speed_ms: a[7] / wet,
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

    // Unattenuated fractional coverage and through-cloud optical depth
    // remain separate. Form the transmission before spatial filtering.
    fn cloud_row(&self, w: &atmos::Local, loft: f64, veil: f64) -> [f32; 7] {
        atmos::lower_row(self.lower(w, loft, veil), w.ground_m)
    }

    /// One regional inset for the nonlinear cloud column. The wind grid
    /// alone cannot distinguish a shallow layer from nearby towers.
    pub fn detail(&self, [lat, lon]: [f64; 2]) -> Result<Vec<[f32; 7]>, Invalid> {
        if !(lat.abs() <= 90. && lon.abs() <= 180.) {
            return Err(Invalid("weather anchor"));
        }
        if self.clear {
            return Ok(vec![[0.; 7]; 97 * 97]);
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
                let p = p.normalize();
                let w = self.sky.local(&self.wind, &self.ground, p);
                let [_, _, _, loft, veil] = sample(&self.upper, p);
                self.cloud_row(&w, loft, veil)
            })
            .collect())
    }

    /// Regular latitude rows, longitude increasing from zero. The renderer
    /// interpolates the projected cover and shape, never runs the parcel solver.
    /// Vectors are in body axes. Water energy stays extensive across a coastline.
    pub fn rows(&self) -> Vec<[f32; 26]> {
        (0..COUNT)
            .map(|i| {
                let w = self.sky.local(&self.wind, &self.ground, point(i));
                let [uz, uy, ux, loft, veil] = self.upper[i];
                let upper = self.veil(&w, loft as f64);
                let lower = self.cloud_row(&w, loft as f64, veil as f64);
                let g = self.ground[i];
                let sea = self.waves.as_ref().map_or([0.; 8], |a| a[i]);
                let wind = axes(vec3(&self.wind.air[i])).as_vec3().to_array();
                let sky = atmos::cloud_row(lower, wind, veil, upper, [ux, uy, uz]);
                let mut row = [0.; 26];
                row[..7].copy_from_slice(&sky[..7]);
                row[7..16].copy_from_slice(&[
                    g[10], g[9], g[8], sea[4], sea[3], sea[2], sea[0], sea[1], g[0],
                ]);
                row[16..].copy_from_slice(&sky[7..]);
                row
            })
            .collect()
    }
    /// Ice-covered area per cell. Divide by the interpolated wet area
    /// only after filtering, so a coastline does not dilute the ice.
    pub fn sea_ice(&self) -> Vec<f32> {
        self.ground.iter().map(|row| row[1]).collect()
    }
    pub(crate) fn gravity(&self) -> f64 {
        self.wind.gravity
    }
    pub fn tick(&self) -> u32 {
        self.wind.tick
    }
    /// Sample delivery once per weather cell before interpolation, as in
    /// Planet Lab precipitationGrid. Supply unit directions in Planet axes.
    /// Rain and snow are water equivalent in kg/m²/day, as used by runoff.
    pub fn precipitation(&self) -> impl Fn(V) -> hydros::runoff::Weather + '_ {
        let grid = self.delivery.get_or_init(|| {
            (0..COUNT)
                .map(|i| {
                    let w = self.sky.local(&self.wind, &self.ground, point(i));
                    let [rain, snow] = if self.clear {
                        [0.; 2]
                    } else {
                        w.precipitation()
                    };
                    [rain as f32, snow as f32, w.temp as f32]
                })
                .collect()
        });
        move |up| {
            let [rain_kg_m2_day, snow_kg_m2_day, temp_c] = sample(grid, axes(up));
            hydros::runoff::Weather {
                rain_kg_m2_day,
                snow_kg_m2_day,
                temp_c,
            }
        }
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
    #[test]
    fn rain_shadow_uplift_at_windward_site() {
        // Planet Lab Rain shadow, site 163. Swap the lab's X and Z axes.
        let up = [0.9304257327391244, 0.361328125, -0.06123676951675108];
        let climate = Climate {
            jet: 1.7,
            projection_pct: 0.,
            ..reference_climate()
        };
        let run = |super_uplift_pct| {
            let p = crate::Recipe {
                land_seed: 35,
                coverage: 42,
                peak_km: 6.,
                uplift_pct: 32,
                super_uplift_pct,
                basin_pct: 0,
                margin_pct: 30,
                gorge_pct: 50,
                detail_pct: 0,
                ..mixed()
            };
            let terrain = Planet::generate(7, Source::local(p).unwrap()).unwrap();
            let observe = |tick| {
                Conditions::generate(&terrain, climate, tick)
                    .unwrap()
                    .observe(163, up)
                    .unwrap()
                    .parcel
            };
            let a = observe(71);
            let _ = observe(72);
            assert_eq!(
                serde_json::to_value(&a).unwrap(),
                serde_json::to_value(observe(71)).unwrap()
            );
            a
        };
        let low = run(0);
        let high = run(94);
        eprintln!(
            "windward lift {} -> {} km, {} -> {}",
            low.lift_km, high.lift_km, low.kind, high.kind
        );
        assert_eq!(low.kind, "Clear air");
        assert_eq!(high.kind, "Shallow layer");
        assert_eq!(low.wind_ms, high.wind_ms);
        assert_eq!(low.rh, high.rh);
        assert!((low.lift_km - 0.92031).abs() < 0.0001);
        assert!((high.lift_km - 1.02962).abs() < 0.0001);
    }
    #[test]
    fn windward_delivery_responds_to_moisture_and_lift() {
        // Generated wet coast. Remove only one term at a time after the
        // common wind, thermal, water and boundary surveys have settled.
        let owner = 5137668740606745166;
        let t = Planet::generate(
            owner,
            Source::local(crate::Recipe::from_body(owner, 7366.724, 0.12).unwrap()).unwrap(),
        )
        .unwrap();
        let climate = Climate {
            seed: 4090570883,
            gravity: 12.5834,
            pressure_hpa: 975.774,
            temperature_c: 1.636,
            humidity: 80.,
            eddies: 12,
            projection_pct: 7.,
            jet: -0.8817170548582749,
            bands: 0.8817170548582749,
            spin: -0.8817170548582749,
        };
        let up = crate::drainage::center(200580).to_array();
        let sample = |omit: Option<usize>| {
            let mut air = Conditions::generate(&t, climate, 4).unwrap();
            if let Some(k) = omit {
                for g in &mut air.ground {
                    g[k] = 0.;
                }
            }
            air.observe(0, up).unwrap().parcel
        };
        let a = sample(None);
        let dry = sample(Some(5));
        let flat = sample(Some(6));
        for p in [&a, &dry, &flat] {
            eprintln!("humid fetch {:.5}, rise {:.5} km, RH {:.3}%, lift {:.3} km, tau {:.3}, rain {:.5} kg/m2/day",
                p.humid_fetch,p.orographic_rise_km,p.rh,p.lift_km,p.tau,p.rain_kg_m2_day);
            assert_eq!(a.wind_ms, p.wind_ms);
            assert_eq!(a.ground_m, p.ground_m);
        }
        assert!(a.rh > dry.rh && a.rain_kg_m2_day > dry.rain_kg_m2_day);
        assert!(a.lift_km > flat.lift_km && a.rain_kg_m2_day > flat.rain_kg_m2_day);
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
    fn reservoir_tracks_air_and_replays_after_seek() {
        let terrain = Planet::generate(
            7,
            Source {
                recipe: crate::Recipe::from_body(7, 5100., 0.61).unwrap(),
                diffusion: None,
                relief: None,
            },
        )
        .unwrap();
        let climate = Climate {
            temperature_c: 4.,
            ..reference_climate()
        };
        let at = |tick| Conditions::generate(&terrain, climate, tick).unwrap();
        let a = at(31);
        let other = at(1_000_001);
        let b = at(31);
        let control =
            Conditions::with_reservoir(&terrain, climate, 31, Reservoir::Prescribed).unwrap();
        assert_eq!(a.revision, b.revision);
        assert_eq!(a.sea_ice(), b.sea_ice());
        assert_eq!(a.rows(), b.rows());
        assert_ne!(a.sea_ice(), other.sea_ice());
        assert_ne!(a.revision, control.revision);
        assert_eq!(a.wind.air, control.wind.air);
        assert_ne!(a.upper, control.upper);
        assert_ne!(a.ground, control.ground);
        let mut open = 0;
        let mut packed = 0;
        let mut mixed = 0;
        for (i, g) in a.ground.iter().enumerate() {
            if g[0] == 0. {
                assert_eq!((g[1], g[4]), (0., 0.));
            } else if g[1] == 1. {
                packed += 1;
                assert_eq!((g[3], g[4]), (0., 0.));
                assert_eq!(&g[8..], &[0.; 3]);
                assert_eq!(&a.waves.as_ref().unwrap()[i][..5], &[0.; 5]);
            } else if g[1] == 0. {
                open += 1;
                assert!(g[3] > 0. && g[4] > 0.);
            } else {
                mixed += 1;
                assert!((0.0..1.0).contains(&g[1]));
            }
        }
        eprintln!("reservoir open {open}, partial {mixed}, frozen {packed}");
        assert!(open > 0 && mixed > 0 && packed > 0);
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
                diffusion: None,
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
                let c = Conditions::build(
                    &terrain,
                    reference_climate(),
                    tick,
                    index == 0,
                    Reservoir::Prescribed,
                )
                .unwrap();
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
                    assert_eq!(parcel.condensates, ["drops", "ice"]);
                    assert!(parcel.upper.tau > 0. && parcel.upper.tau < 1.);
                    assert!(parcel.upper.base_m + parcel.upper.depth_m <= 20_400.);
                    // Accept the compact controls and the unmodified Studies manifest.
                    let spread = site["spread"]
                        .as_f64()
                        .or_else(|| site["recipe"]["params"]["outflow"]["spread"].as_f64());
                    if let Some(column) = parcel.lower {
                        let expected = spread.expect("Studies outflow");
                        assert!((column.spread - expected).abs() < 1e-6, "{site}");
                        assert!((0.0..=1.0).contains(&column.center));
                        assert!((0.0..=1.0).contains(&column.free));
                    } else {
                        assert!(spread.is_none());
                    }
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
