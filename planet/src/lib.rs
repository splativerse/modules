//! Planet Lab plate terrain. Resolve the global survey once per physical
//! terrain recipe, independently of the observer, atmosphere and page cache.
mod approach;
pub mod conditions;
mod cube;
mod diffusion;
mod drainage;
pub use diffusion::Diffusion;
pub use drainage::{
    BankField, BankPoint, Banks, BedContact, BedStrip, Channel, Course, Current, Deposit,
    RunoffMap, Section, SedimentBudget, Span as BankSpan, Stock, Watershed, WatershedMap,
};
mod excavation;
mod gorges;
mod grains;
mod landforms;
pub use grains::Grains;
pub use landforms::{Landforms, SiteRelief};
mod page;
mod plates;
pub use page::{Address, Page, SPAN};
mod relief;
use glam::DVec3 as V;
pub use relief::Relief;
use serde::{Deserialize, Serialize};
use splat_provider::{Invalid, Provider};
use std::f64::consts::PI;
use std::sync::Arc;

fn sat(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn smooth(x: f64) -> f64 {
    let t = sat(x);
    t * t * (3. - 2. * t)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn bell(x: f64) -> f64 {
    (-x * x).exp()
}

// Atlas noise in Studies uses f32 storage with f64 interpolation.
struct Random(u32);
impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f64 / 4294967296.
    }
}
struct Noise(Vec<f32>);
impl Noise {
    fn new(seed: u32) -> Self {
        let mut rng = Random(seed);
        Self((0..65536).map(|_| (rng.next() * 2. - 1.) as f32).collect())
    }
    fn at(&self, x: f64, y: f64, z: f64) -> f64 {
        let [i, j, k] = [x, y, z].map(f64::floor);
        let hash = (i as i64 + 173 * j as i64 + 1987 * k as i64) as usize;
        let [u, v, w] = [x - i, y - j, z - k].map(smooth);
        let read = |offset: usize| self.0[hash.wrapping_add(offset) & 65535] as f64;
        let row = |d| mix(read(d), read(d + 1), u);
        mix(mix(row(0), row(173), v), mix(row(1987), row(2160), v), w)
    }
}

/// The solid planet's recipe excludes weather seed, time and view state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recipe {
    pub land_seed: u32,
    pub feature_seed: u32,
    pub radius_km: f64,
    pub peak_km: f64,
    pub coverage: u8,
    pub uplift_pct: u8,
    pub super_uplift_pct: u8,
    pub basin_pct: u8,
    pub margin_pct: u8,
    pub gorge_pct: u8,
    pub detail_pct: u8,
    /// Absent on Studies and on previously published height offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relief_model: Option<ReliefModel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurveyCell {
    pub index: u32,
    pub digest: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ReliefModel {
    #[serde(rename = "geologic-v1")]
    Geologic,
    #[serde(rename = "diffusion-v1")]
    Diffusion,
    #[serde(rename = "prepared-v1")]
    Prepared([u8; 32]),
    /// Sorted immutable survey digests in the same cache generation.
    #[serde(rename = "joined-v1")]
    Joined([[u8; 32]; 2]),
    /// Chart membership and spatial support are part of immutable identity.
    #[serde(rename = "mosaic-v1")]
    Mosaic([Option<SurveyCell>; 4]),
    /// Prescribed ancient abrasion axis in body coordinates, independent of the live wind.
    #[serde(rename = "excavated-v1")]
    Excavated([i16; 3]),
}

impl Recipe {
    /// A survey generated from the owner alone. The graph supplies the
    /// radius and water inventory. Keep this seed stream free of air,
    /// clock, view and any optional relief assets.
    pub fn from_body(owner: u64, radius_km: f64, sea: f64) -> Result<Self, Invalid> {
        // The scene datum and the native height binding use whole metres.
        let radius_km = (radius_km * 1000.).round() / 1000.;
        let coverage = (100. * sea).round();
        if !(1.0..=99.).contains(&coverage) {
            return Err(Invalid("plate survey requires a partial sea"));
        }
        let mut rng = Random((owner as u32) ^ ((owner >> 32) as u32).rotate_left(13));
        let mut seed = || (rng.next() * 4294967296.) as u32;
        Ok(Self {
            land_seed: seed(),
            feature_seed: seed(),
            radius_km,
            peak_km: (radius_km * 0.0007).clamp(0.5, 7.),
            coverage: coverage as u8,
            uplift_pct: (20. + 30. * rng.next()) as u8,
            super_uplift_pct: (25. + 35. * rng.next()) as u8,
            basin_pct: (20. + 50. * rng.next()) as u8,
            margin_pct: (30. + 40. * rng.next()) as u8,
            gorge_pct: (30. + 45. * rng.next()) as u8,
            detail_pct: 0,
            relief_model: Some(ReliefModel::Geologic),
        })
    }
}

pub struct Source {
    pub recipe: Recipe,
    pub relief: Option<Arc<Relief>>,
    pub diffusion: Option<Arc<Diffusion>>,
}
impl Source {
    /// Resolve the relief asset selected by the host, never by scene contents.
    pub fn local(recipe: Recipe) -> Result<Self, Invalid> {
        use std::io::Read;
        let relief = if recipe.detail_pct == 0 {
            None
        } else {
            let path = std::env::var_os("SPLATIVERSE_PLANET_RELIEF")
                .ok_or(Invalid("missing relief sample"))?;
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(2 * 1024 * 1024 + 1).read_to_end(&mut bytes))
                .map_err(|_| Invalid("unreadable relief sample"))?;
            Some(Arc::new(Relief::decode(&bytes)?))
        };
        let diffusion = if recipe.relief_model == Some(ReliefModel::Diffusion) {
            let path = std::env::var_os("SPLATIVERSE_PLANET_DIFFUSION")
                .ok_or(Invalid("missing diffusion survey"))?;
            Some(Arc::new(Diffusion::load(path)?))
        } else if let Some(ReliefModel::Prepared(digest)) = recipe.relief_model {
            Some(Arc::new(approach::prepared(digest)?))
        } else if let Some(ReliefModel::Mosaic(cells)) = recipe.relief_model {
            let members: Vec<_> = cells.into_iter().flatten().collect();
            if cells[..members.len()].contains(&None) {
                return Err(Invalid("missing terrain chart"));
            }
            Some(Arc::new(Diffusion::mosaic(recipe.radius_km, &members)?))
        } else if let Some(ReliefModel::Joined([a, b])) = recipe.relief_model {
            if a >= b {
                return Err(Invalid("unordered terrain join"));
            }
            Some(Arc::new(
                approach::prepared(a)?.join(approach::prepared(b)?)?,
            ))
        } else {
            None
        };
        Ok(Self {
            recipe,
            relief,
            diffusion,
        })
    }
}
pub struct Terrain {
    owner: u64,
    id: String,
    grit: Option<Noise>,
    recipe: Recipe,
    plates: plates::Plates,
    gorges: gorges::Gorges,
    detail: Option<relief::Detail>,
    diffusion: Option<Arc<Diffusion>>,
    surface_routes: std::sync::OnceLock<Result<drainage::SurfaceRoutes, Invalid>>,
    erosion: cube::Grid,
    exposure: cube::Grid,
    depression: cube::Grid,
    #[cfg(test)]
    survey: (Vec<f32>, Vec<i32>, Vec<f32>),
    hills: Noise,
    province: Noise,
}
#[derive(Debug, Serialize)]
pub struct Observation {
    pub plate: u8,
    pub rock_m: f64,
    pub erosion_m: f64,
    pub incision_m: f64,
    pub height_m: f64,
    pub landforms: Landforms,
}
pub struct Planet;
impl Provider for Planet {
    const NAME: &'static str = "planet";
    const REVISION: u32 = 1;
    type Input = Source;
    type Output = Terrain;
    fn generate(owner: u64, source: Source) -> Result<Terrain, Invalid> {
        let p = source.recipe;
        if p.relief_model == Some(ReliefModel::Excavated([0; 3])) {
            return Err(Invalid("zero abrasion axis"));
        }
        if p.relief_model.is_some() && p.detail_pct != 0 {
            return Err(Invalid("select either procedural or sampled relief"));
        }
        if !(1..100).contains(&p.coverage)
            || !(1.0..=100000.).contains(&p.radius_km)
            || !(0.01..=100.).contains(&p.peak_km)
            || [
                p.uplift_pct,
                p.super_uplift_pct,
                p.basin_pct,
                p.margin_pct,
                p.gorge_pct,
                p.detail_pct,
            ]
            .iter()
            .any(|&x| x > 100)
        {
            return Err(Invalid("plate recipe"));
        }
        let mut id = format!(
            "{owner:016x}/{}/{}/{}",
            Self::NAME,
            Self::REVISION,
            p.terrain_id()
        );
        if matches!(
            p.relief_model,
            Some(
                ReliefModel::Diffusion
                    | ReliefModel::Prepared(_)
                    | ReliefModel::Joined(_)
                    | ReliefModel::Mosaic(_)
            )
        ) != source.diffusion.is_some()
        {
            return Err(Invalid("diffusion survey selection"));
        }
        if let Some(field) = &source.diffusion {
            field.bind(p, &mut id)?;
        }
        let detail = if p.detail_pct == 0 {
            None
        } else {
            let maps = source.relief.ok_or(Invalid("missing relief sample"))?;
            id.push_str(&format!("/{}", maps.1));
            Some(relief::Detail::new(p, maps))
        };
        let plates = plates::Plates::new(p.land_seed, p.coverage);
        let drainage = drainage::Drainage::new(p.radius_km * 1000., |v| {
            plates.bedrock(&plates.crust(v), p.peak_km)
        })?;
        let gorges = gorges::Gorges::new(&drainage, p);
        Ok(Terrain {
            owner,
            id,
            grit: (p.detail_pct < 20).then(|| Noise::new(p.land_seed ^ 0x5b621d)),
            recipe: p,
            plates,
            gorges,
            detail,
            diffusion: source.diffusion,
            surface_routes: Default::default(),
            erosion: drainage.erosion,
            exposure: drainage.exposure,
            depression: drainage.depression,
            #[cfg(test)]
            survey: (drainage.rock, drainage.receiver, drainage.change),
            hills: Noise::new(p.land_seed ^ 0x73df),
            province: Noise::new(p.land_seed ^ 0xa2c17),
        })
    }
}

impl Terrain {
    pub fn id(&self) -> &str {
        &self.id
    }
    /// Body-fixed unit direction. Zero footprint includes the finest relief.
    pub fn observe(&self, direction: [f64; 3], footprint_m: f64) -> Result<Observation, Invalid> {
        let up = V::from_array(direction);
        if !up.is_finite()
            || (up.length_squared() - 1.).abs() > 1e-8
            || !footprint_m.is_finite()
            || footprint_m < 0.
        {
            return Err(Invalid("terrain direction or footprint"));
        }
        let (mut g, crust) = self.broad(up);
        if let Some(field) = &self.diffusion {
            // Explicit diffusion profiles remain the exact Planet Lab control.
            let fine = matches!(
                self.recipe.relief_model,
                Some(ReliefModel::Prepared(_) | ReliefModel::Joined(_) | ReliefModel::Mosaic(_))
            )
            .then_some((&g.landforms, footprint_m));
            g.height_m = field.height(up, g.height_m, self.recipe.radius_km * 1000., fine, || {
                self.original(up, g.height_m)
            });
        } else if let Some(detail) = &self.detail {
            g.height_m = detail.height(up, g.height_m, &crust, g.landforms.fill_m, footprint_m);
        } else if let Some(model) = self.recipe.relief_model.filter(|_| g.height_m > 0.) {
            let metres = up * (self.recipe.radius_km * 1000.);
            if let ReliefModel::Excavated(axis) = model {
                g.excavate(&self.hills, metres, axis, footprint_m);
            }
            g.height_m += g.landforms.displacement(
                self.grit.as_ref().unwrap(),
                metres,
                g.height_m,
                footprint_m,
            );
        }
        Ok(g)
    }
    /// Body axes. Adjacent charts share exact directions at coincident corners.
    pub fn vertex(&self, face: u8, x: u32, z: u32, extent: u32) -> Result<f32, Invalid> {
        if face >= 6 || extent == 0 || x > extent || z > extent {
            return Err(Invalid("cube vertex"));
        }
        let up = cube::direction(
            face as usize,
            x as f64 / extent as f64,
            z as f64 / extent as f64,
        );
        self.ground(up.to_array())
    }
    /// Final signed height in metres. Cell size must never move a shared vertex.
    pub fn ground(&self, direction: [f64; 3]) -> Result<f32, Invalid> {
        Ok(self.signed(&self.observe(direction, 0.)?, V::from_array(direction)))
    }
    fn signed(&self, sample: &Observation, up: V) -> f32 {
        let h = sample.height_m;
        if h <= 0. || self.diffusion.is_some() {
            return h as f32;
        }
        if self.recipe.relief_model.is_none() {
            return self.original(up, h).max(0.01) as f32;
        }
        h.max(0.01) as f32
    }
    fn original(&self, up: V, h: f64) -> f64 {
        let mut height = h.max(0.01);
        if let Some(noise) = &self.grit {
            let mut wavelength = 24000.;
            let mut grit = 0.;
            while wavelength >= 3. {
                let p = up * (self.recipe.radius_km * 1000. / wavelength);
                grit += 0.08f64.min(0.000008 * wavelength) * noise.at(p.z, p.y, p.x);
                wavelength *= 0.35;
            }
            height *= 1. + grit * (1. - self.recipe.detail_pct as f64 / 20.);
        }
        height
    }
    /// Air sees the broad ground before applying metre-scale relief.
    pub fn boundary(&self) -> impl Iterator<Item = (bool, f32)> + '_ {
        (0..128 * 65).map(|i| {
            let step = 2. * PI / 128.;
            let y = ((i / 128) as f64 * step - PI / 2.).sin();
            let r = (1. - y * y).sqrt();
            let (sin, cos) = ((i % 128) as f64 * step).sin_cos();
            let m = self.broad(V::new(sin * r, y, cos * r)).0.height_m;
            (m <= 0., (m / 1000.).max(0.) as f32)
        })
    }
    fn broad(&self, up: V) -> (Observation, plates::Crust) {
        let p = &self.recipe;
        let [x, y, z] = up.to_array();
        let s = self.plates.crust(up);
        let rock = self.plates.bedrock(&s, p.peak_km);
        let delta = self.erosion.at(up);
        let hills = 0.64 * self.hills.at(115. * x, 115. * y, 115. * z)
            + 0.36 * self.hills.at(294. * z, 294. * x, 294. * y);
        let roughness =
            p.peak_km * (3. + 100. * s.convergence + 18. * s.rift + 9. * sat(rock / 1800.));
        let h = rock
            + delta
            + hills * roughness * sat(rock.abs() / 450.) * if rock > 0. { 1. } else { 0.18 };
        let scale = p.peak_km * 1000.;
        let inland = smooth((s.level - self.plates.sea + 0.018) / 0.11);
        let broad = self.province.at(x * 4. + 32., y * 4., z * 4.);
        let plateau = smooth((broad + 0.15 + s.age * 0.22) / 0.85);
        let uplift = scale * p.uplift_pct as f64 * 0.0042 * plateau * inland;
        let collision = smooth((s.convergence - 0.29) / 0.48) * smooth(h / (scale * 0.68));
        let orogen = p.super_uplift_pct as f64
            * 0.006
            * scale
            * collision
            * inland
            * (0.86 + 0.28 * s.grain);
        let low = smooth(1. - h / (scale * 0.48)) * smooth(h / 120.);
        let basin = smooth((0.05 - broad + 1.6 * s.foreland) / 0.73) * low * inland;
        let subsidence = scale * p.basin_pct as f64 * 0.0026 * basin;
        let fill = subsidence * (0.56 + 0.37 * low);
        let raised = h + uplift + orogen - subsidence + fill;
        let margin = if raised.abs() < 1300. {
            let ocean = self.exposure.at(up);
            let cliffs =
                sat(0.64 + 0.45 * s.grain + 0.36 * self.province.at(x * 80., y * 80., z * 80.));
            p.margin_pct as f64
                * 0.01
                * (4. * ocean * (1. - ocean))
                * cliffs
                * smooth(1. - raised.abs() / 1300.)
                * (145. * bell((raised + 420.) / 230.) - 245. * bell(raised / 226.))
        } else {
            0.
        };
        let host = h + (uplift + orogen - subsidence + fill + margin);
        let (cut, loose) = self.gorges.incision(up, host);
        (
            Observation {
                plate: s.plate,
                rock_m: rock,
                erosion_m: delta,
                incision_m: cut,
                height_m: host - cut,
                landforms: Landforms {
                    uplift_m: uplift,
                    orogen_m: orogen,
                    subsidence_m: subsidence,
                    fill_m: fill,
                    margin_m: margin,
                    loose_m: fill + margin + loose,
                    depression_m: self.depression.at(up),
                    ..Landforms::default()
                }
                .classify(&s, host - cut, delta, cut),
            },
            s,
        )
    }
}

#[cfg(test)]
mod checks;
