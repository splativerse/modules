//! Planet Lab cube-patch.js and patch.js. Inference and drainage run once
//! over fixed survey footprints. Every page samples the same body-space data.
use super::*;
use sha2::{Digest, Sha256};
use std::io::Read;

const FACE: usize = 128 * 128;
const CUBE: usize = 12 * FACE;
const LOCAL: usize = 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Header {
    version: u32,
    terrain_id: String,
    seed: u32,
    model_sha256: String,
    shelf_pct: u8,
    axes: Option<[[f64; 3]; 3]>,
}

pub struct Diffusion {
    header: Header,
    pub(super) digest: String,
    planes: Vec<f32>,
    noise: Noise,
    neighbor: Option<Box<Diffusion>>,
}

impl Terrain {
    /// An index can point to a valid survey for another cell of this body.
    /// Check the online shelf recipe and the accepted window centres.
    pub fn matches_footprint(&self, guides: &[[f64; 3]]) -> bool {
        let Some(field) = &self.diffusion else {
            return false;
        };
        field.matches(guides)
    }

    pub fn matches_join(&self, guides: &[[f64; 3]], neighbor: &[[f64; 3]]) -> bool {
        self.diffusion.as_ref().is_some_and(|field| {
            field.matches(guides) && field.neighbor.as_ref().is_some_and(|b| b.matches(neighbor))
        })
    }
}

impl Diffusion {
    fn matches(&self, guides: &[[f64; 3]]) -> bool {
        match self.header.axes {
            None => guides.is_empty() && self.header.shelf_pct == 0,
            Some(axes) => {
                self.header.shelf_pct == 20
                    && guides
                        .iter()
                        .any(|up| axes[2].iter().zip(up).all(|(x, y)| (x - y).abs() < 1e-9))
            }
        }
    }

    // A pair must agree everywhere outside its two local footprints.
    pub(super) fn join(mut self, other: Self) -> Result<Self, Invalid> {
        if self.digest >= other.digest
            || self.neighbor.is_some()
            || other.neighbor.is_some()
            || self.header.axes.is_none()
            || other.header.axes.is_none()
            || self.header.axes == other.header.axes
            || self.header.seed != other.header.seed
            || self.header.terrain_id != other.header.terrain_id
            || self.header.model_sha256 != other.header.model_sha256
            || self.header.shelf_pct != other.header.shelf_pct
            || self.planes[..CUBE] != other.planes[..CUBE]
        {
            return Err(Invalid("incompatible diffusion surveys"));
        }
        self.neighbor = Some(Box::new(other));
        Ok(self)
    }

    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, Invalid> {
        let mut bytes = Vec::new();
        let limit = 4 * (CUBE + 2 * LOCAL) + 4096 + 32;
        std::fs::File::open(path)
            .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
            .map_err(|_| Invalid("unreadable diffusion survey"))?;
        Self::decode(&bytes)
    }

    fn decode(bytes: &[u8]) -> Result<Self, Invalid> {
        let end = bytes
            .iter()
            .take(4096)
            .position(|&b| b == b'\n')
            .ok_or(Invalid("diffusion header"))?;
        let header: Header =
            serde_json::from_slice(&bytes[..end]).map_err(|_| Invalid("diffusion metadata"))?;
        let count = CUBE + if header.axes.is_some() { 2 * LOCAL } else { 0 };
        if header.version != 1
            || header.shelf_pct > 100
            || bytes.len() != end + 1 + 4 * count + 32
            || header.model_sha256.len() != 64
            || !header.model_sha256.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(Invalid("diffusion layout"));
        }
        let (data, checksum) = bytes.split_at(bytes.len() - 32);
        let digest = Sha256::digest(data);
        if &digest[..] != checksum {
            return Err(Invalid("diffusion checksum"));
        }
        if let Some(axes) = header.axes {
            let [x, y, z] = axes.map(V::from_array);
            if ![x, y, z]
                .iter()
                .all(|v| v.is_finite() && (v.length_squared() - 1.).abs() < 1e-9)
                || x.dot(y).abs() > 1e-9
                || x.cross(y).distance(z) > 1e-9
            {
                return Err(Invalid("diffusion tangent frame"));
            }
        }
        let mut planes: Vec<_> = data[end + 1..]
            .chunks_exact(4)
            .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
            .collect();
        if !planes.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
            || (header.axes.is_some()
                && !planes[CUBE + LOCAL..]
                    .iter()
                    .all(|v| (0.0..=1.0).contains(v)))
        {
            return Err(Invalid("diffusion planes"));
        }
        if header.axes.is_some() {
            // Keep-coast target from the same fixed 65-tap tent as Planet Lab.
            let raw = &planes[CUBE..CUBE + LOCAL];
            let base = blur(&blur(&blur(&blur(raw))));
            let residual: Vec<_> = raw.iter().zip(base).map(|(a, b)| a - b).collect();
            planes.reserve_exact(LOCAL);
            planes.extend(residual);
        }
        Ok(Self {
            neighbor: None,
            noise: Noise::new(header.seed ^ 0x74c1ab),
            header,
            digest: format!("{digest:x}"),
            planes,
        })
    }

    pub(super) fn bind(&self, mut recipe: Recipe, id: &mut String) -> Result<(), Invalid> {
        recipe.relief_model = None;
        if recipe.terrain_id() != self.header.terrain_id || recipe.land_seed != self.header.seed {
            return Err(Invalid("diffusion belongs to another terrain"));
        }
        id.push('/');
        id.push_str(&self.digest);
        if let Some(other) = &self.neighbor {
            id.push('/');
            id.push_str(&other.digest);
        }
        Ok(())
    }

    fn guide(&self, up: V) -> (f64, f64) {
        let (mut sum, mut height, mut lower) = (0., 0., 0.);
        for face in 0..6 {
            let Some((u, v)) = cube::project(up, face) else {
                continue;
            };
            let (x, y) = (112. * u, 112. * v);
            let edge = |p: f64| smooth((6. + p.min(112. - p)) / 12.);
            let w = edge(x) * edge(y);
            if w == 0. {
                continue;
            }
            let (x, y) = (x + 7.5, y + 7.5);
            let k = 2 * face * FACE + (y as usize) * 128 + x as usize;
            let sample = |k| {
                let row = |i: usize| cubic(|j| self.planes[i + j - 1] as f64, x.fract());
                cubic(|j| row(k + 128 * j - 128), y.fract())
            };
            height += w * sample(k);
            lower += w * sample(k + FACE);
            sum += w;
        }
        (height / sum, lower / sum)
    }

    fn regional(&self, up: V, broad: f64, radius: f64, roughness: f64) -> f64 {
        if broad <= 0. {
            return broad;
        }
        let (h, lower) = self.guide(up);
        let envelope = broad / (broad + 120.);
        let regional = broad + 0.55 * envelope * (h.max(0.) - broad);
        let mut p = up;
        let mut detail = 0.;
        let mut wavelength: f64 = 24000.;
        while roughness > 0. && wavelength >= 3. {
            let r = 2. * p.element_sum() / 3.;
            p = V::new(r - p.x, r - p.z, p.y - r);
            let q = p * (radius / wavelength) + V::new(1., -1., 1.) * (detail * 0.7);
            detail += (wavelength / 24000.).powf(1.13) * self.noise.at(q.x, q.y, q.z);
            wavelength *= 0.35;
        }
        let amplitude = (0.45 * regional).min(14. + 0.24 * (h - lower).max(0.));
        (regional + envelope * amplitude * detail * roughness).max(0.01)
    }

    pub(super) fn height(
        &self,
        up: V,
        broad: f64,
        radius: f64,
        fine: Option<(&Landforms, f64)>,
        procedural: impl FnOnce() -> f64,
    ) -> f64 {
        let Some(other) = &self.neighbor else {
            return self.single_height(up, broad, radius, fine, procedural).1;
        };
        // Each chart tapers back to the same guide at -32 pixels. Ease
        // each axis independently so the diagonal carries no crease.
        let weight = |field: &Self| {
            let [x, y, z] = field.header.axes.unwrap().map(|a| up.dot(V::from_array(a)));
            if z <= 0. {
                return 0.;
            }
            let along = |t: f64| smooth((543.5 - t.abs().atan2(z) * (radius / 90.)) / 384.);
            along(x) * along(y)
        };
        let (a, b) = (weight(self), weight(other));
        if b == 0. {
            return self.single_height(up, broad, radius, fine, procedural).1;
        }
        if a == 0. {
            return other.single_height(up, broad, radius, fine, procedural).1;
        }
        let original = std::cell::LazyCell::new(procedural);
        let sample = |field: &Self| field.single_height(up, broad, radius, fine, || *original);
        let (bed_a, height_a) = sample(self);
        let (bed_b, height_b) = sample(other);
        let t = b / (a + b);
        let bed = mix(bed_a, bed_b, t);
        // When the two predictions disagree about the shore, fine dry
        // detail must never emerge through the submerged joined bed.
        if bed <= 2. {
            return bed;
        }
        let detail = mix(height_a - bed_a, height_b - bed_b, t);
        bed + detail.clamp(-0.5 * (bed - 2.), 0.5 * (bed - 2.))
    }

    // Return the signed bed and its filtered height from one chart lookup.
    fn single_height(
        &self,
        up: V,
        broad: f64,
        radius: f64,
        fine: Option<(&Landforms, f64)>,
        procedural: impl FnOnce() -> f64,
    ) -> (f64, f64) {
        let flat = |h| (h, h);
        let roughness = fine.map_or(1., |(forms, _)| 1. - forms.smooth_floor);
        let original = || self.regional(up, broad, radius, roughness) as f32 as f64;
        let Some(axes) = self.header.axes else {
            return flat(original());
        };
        let [x, y, z] = axes.map(|a| up.dot(V::from_array(a)));
        if z <= 0. {
            return flat(original());
        }
        let u = x.atan2(z) * (radius / 90.) + 511.5;
        let v = (-y).atan2(z) * (radius / 90.) + 511.5;
        let edge = u.min(v).min(1023. - u).min(1023. - v);
        // Outside the prediction, return smoothly from the Lab's procedural
        // reference to the shared six-face guide over a second 32-cell strip.
        if edge <= -32. {
            return flat(original());
        }
        if edge <= 0. {
            let reference = if broad <= 0. {
                broad
            } else {
                procedural().max(0.01)
            };
            return flat(mix(
                reference as f32 as f64,
                original(),
                smooth(-edge / 32.),
            ));
        }
        let k = CUBE + u as usize + 1024 * v as usize;
        let sample = |i: usize| {
            let row = |j: usize| mix(self.planes[j] as f64, self.planes[j + 1] as f64, u.fract());
            mix(row(i), row(i + 1024), v.fract())
        };
        let raw = sample(k);
        let weight = sample(k + LOCAL);
        let pct = f64::from(self.header.shelf_pct) / 100.;
        // Keep wet cells, the shore, fan deposits and level floors fixed.
        // Central differences of the bilinear field vary continuously across
        // sample boundaries. The edge taper leaves room for both neighbours.
        let finish = |h: f64| {
            let Some((forms, footprint)) = fine else {
                return flat(h);
            };
            if h <= 2. || edge <= 1. || weight >= 0.5 || footprint >= 90. || roughness <= 0. {
                return flat(h);
            }
            let dx = sample(k + 1) - sample(k - 1);
            let dy = sample(k + 1024) - sample(k - 1024);
            let grade = dx.hypot(dy) / 180.;
            if grade <= 0.005 {
                return flat(h);
            }
            let gain = smooth((grade - 0.005) / 0.045)
                * smooth((edge - 1.) / 31.)
                * smooth((h - 2.) / 10.)
                * (1. - smooth(2. * weight));
            // The raster's row axis runs south. Transform the two chart
            // derivatives back to a body-space tangent for oriented relief.
            let [east, north, centre] = axes.map(V::from_array);
            let fall = ((centre * x - east * z) * (dx / (x * x + z * z))
                + (north * z - centre * y) * (dy / (y * y + z * z)))
                .normalize();
            (
                h,
                h + gain * forms.fine(&self.noise, up * radius, h, footprint, grade, fall),
            )
        };
        if edge >= 32. && (weight == 0. || pct == 0.) {
            return finish(raw);
        }
        // Planet Lab region.js selects the unrefined signed path at zero.
        let reference = if broad <= 0. {
            broad
        } else if pct == 0. {
            procedural().max(0.01)
        } else {
            let h = broad.max(0.01);
            let old = procedural();
            let locked = (h + sample(k + 2 * LOCAL) * h / (h + 60.)).max(0.01);
            mix(old, locked, 0.5 * smooth(edge / 64.)).max(0.01)
        } as f32 as f64;
        let w = smooth(edge / 32.);
        let signed = mix(reference, raw, w);
        let shelf = raw + 30. * weight * ((reference - raw) / 30.).tanh();
        finish(mix(signed, mix(reference, shelf, w), pct) as f32 as f64)
    }
}

fn cubic(f: impl Fn(usize) -> f64, t: f64) -> f64 {
    let [a, b, c, d] = [0, 1, 2, 3].map(f);
    b + 0.5 * t * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
}

fn blur(src: &[f32]) -> Vec<f32> {
    let mut out = vec![0.; LOCAL];
    for y in 0..1024 {
        let at = |x: i32| src[y * 1024 + x.clamp(0, 1023) as usize] as f64;
        let mut sum: f64 = (-32..=32).map(at).sum();
        for x in 0..1024 {
            out[x * 1024 + y] = (sum / 65.) as f32;
            sum += at(x as i32 + 33) - at(x as i32 - 32);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(recipe: Recipe) -> Vec<u8> {
        let mut bytes = serde_json::to_vec(&serde_json::json!({
            "version": 1, "seed":recipe.land_seed, "terrainId":recipe.terrain_id(),
            "modelSha256":"a".repeat(64), "shelfPct":20, "axes":[[1,0,0],[0,1,0],[0,0,1]]
        }))
        .unwrap();
        bytes.push(b'\n');
        bytes.resize(bytes.len() + 4 * CUBE, 0);
        for value in [-4.0_f32, 1.] {
            bytes.extend(value.to_le_bytes().repeat(LOCAL));
        }
        bytes.extend(Sha256::digest(&bytes));
        bytes
    }

    #[test]
    fn only_unresolved_dry_relief() {
        let mut field = Diffusion::decode(&fixture(crate::checks::mixed())).unwrap();
        field.header.shelf_pct = 0;
        field.planes[CUBE + LOCAL..CUBE + 2 * LOCAL].fill(0.);
        let radius = 6371000.;
        let at = |field: &Diffusion, dx: f64, smooth_floor: f64, footprint: f64| {
            let forms = Landforms {
                smooth_floor,
                ridge: 1.,
                ..Landforms::default()
            };
            let angle = dx / radius;
            field.height(
                V::new(angle.sin(), 0., angle.cos()),
                100.,
                radius,
                Some((&forms, footprint)),
                || 100.,
            )
        };
        field.planes[CUBE..CUBE + LOCAL].fill(100.);
        assert_eq!(at(&field, 0., 0., 0.), 100.);
        for row in field.planes[CUBE..CUBE + LOCAL].chunks_exact_mut(1024) {
            for (i, h) in row.iter_mut().enumerate() {
                *h = 100. + 9. * (i as f32 - 511.5);
            }
        }
        let reference = at(&field, 0., 0., 90.);
        assert_eq!(reference, 100.);
        assert_eq!(at(&field, 0., 1., 0.), reference);
        assert_eq!(at(&field, 0., 0., 0.), at(&field, 0., 0., 0.));
        assert!((at(&field, 0., 0., 0.) - reference).abs() > 0.001);
        for dx in [-1200., -990., -980.] {
            assert_eq!(at(&field, dx, 0., 0.), at(&field, dx, 0., 90.));
        }
        field.planes[CUBE + LOCAL..CUBE + 2 * LOCAL].fill(1.);
        assert_eq!(at(&field, 0., 0., 0.), reference);
    }

    #[test]
    fn conflicting_shores_and_chart_edges() {
        let bytes = fixture(crate::checks::mixed());
        let radius = 6371000.;
        let chart = |offset: f64, level: f32, id: &str| {
            let mut field = Diffusion::decode(&bytes).unwrap();
            field.digest = id.to_string();
            let (s, c) = (offset / radius).sin_cos();
            field.header.axes = Some([[c, 0., -s], [0., 1., 0.], [s, 0., c]]);
            field.planes[CUBE + LOCAL..CUBE + 2 * LOCAL].fill(0.);
            for row in field.planes[CUBE..CUBE + LOCAL].chunks_exact_mut(1024) {
                for (i, h) in row.iter_mut().enumerate() {
                    *h = level + (i as f32 - 511.5);
                }
            }
            field
        };
        let left = chart(-24000., -300., "a");
        let right = chart(24000., 300., "b");
        let pair = left.join(right).unwrap();
        let forms = Landforms {
            ridge: 1.,
            ..Landforms::default()
        };
        let height = |x: f64, width| {
            let (s, c) = (x / radius).sin_cos();
            pair.height(
                V::new(s, 0., c),
                100.,
                radius,
                Some((&forms, width)),
                || 100.,
            )
        };
        assert!(height(-1000., 0.) < 0. && height(1000., 0.) > 0.);
        for x in -1000..=1000 {
            let h = height(x as f64, 90.);
            let fine = height(x as f64, 0.);
            assert_eq!(h <= 0., fine <= 0.);
            if h <= 2. {
                assert_eq!(h, fine);
            }
        }
        for x in [0., 543.5 * 90. - 24000., 543.5 * 90. + 24000.] {
            for sign in [-1., 1.] {
                let at = |dx| height(sign * x + dx, 90.);
                assert!((at(0.001) - at(-0.001)).abs() < 0.001);
                assert!((at(0.1) + at(-0.1) - 2. * at(0.)).abs() < 0.001);
            }
        }
        let mut wrong = chart(24000., 300., "b");
        wrong.planes[0] += 1.;
        assert!(chart(-24000., -300., "a").join(wrong).is_err());
    }

    #[test]
    fn immutable_site_and_taper() {
        let p = Recipe {
            detail_pct: 0,
            ..crate::checks::mixed()
        };
        let mut bytes = fixture(p);
        let mut field = Diffusion::decode(&bytes).unwrap();
        let mut id = String::new();
        field.bind(p, &mut id).unwrap();
        assert!(field.bind(Recipe { coverage: 44, ..p }, &mut id).is_err());
        bytes[4100] ^= 1;
        assert!(Diffusion::decode(&bytes).is_err());
        assert!(Diffusion::decode(&bytes[..100]).is_err());

        let radius = p.radius_km * 1000.;
        let sample = |field: &Diffusion, x: f64| {
            let angle = x * 90. / radius;
            field.height(
                V::new(angle.sin(), 0., angle.cos()),
                250.,
                radius,
                None,
                || 250.,
            )
        };
        let mid = sample(&field, 0.);
        field.header.shelf_pct = 100;
        let full = sample(&field, 0.);
        field.header.shelf_pct = 0;
        let raw = sample(&field, 0.);
        assert_eq!(raw, -4.);
        assert!((mid - mix(raw, full, 0.2)).abs() < 1e-5);
        assert!(mid - raw <= 6. && full - raw <= 30.);
        for edge in [479.5, 511.5, 543.5] {
            let delta = sample(&field, edge + 1e-6) - sample(&field, edge - 1e-6);
            assert!(delta.abs() < 0.001, "{edge}: {delta}");
        }
    }
}
