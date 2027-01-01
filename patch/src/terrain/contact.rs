//! Immutable contact for one survey worker. Region requests only carry
//! directions and the revision. No flood or climate work per page.
use super::*;
use planet::{BankField, Banks};
use serde::Serialize;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sheet {
    pub link: u32,
    pub half_width_m: f64,
    pub knots: Vec<[f64; 6]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bind {
    recipe: Recipe,
    terrain: String,
    banks: Banks,
    currents: Vec<Sheet>,
    key: String,
}

pub struct Contact {
    key: String,
    owner: u64,
    terrain: Arc<Terrain>,
    pub bed: BankField,
    sheets: Vec<Sheet>,
    radius: f64,
}

static BOUND: Mutex<Option<Arc<Contact>>> = Mutex::new(None);

pub fn bind(owner: u64, b: Bind) -> Result<Value, Invalid> {
    let t = resolve(owner, b.recipe)?;
    let bed = b.banks.compile(&t)?;
    if bed.revision != b.terrain || b.key.is_empty() {
        return Err(Invalid("channel revision mismatch"));
    }
    let mut count = 0;
    for s in &b.currents {
        let strip = b
            .banks
            .strips
            .iter()
            .find(|r| r.from == s.link)
            .ok_or(Invalid("missing channel bed"))?;
        if s.knots.len() < 2
            || !(s.half_width_m > 0.
                && (s.half_width_m - (strip.width_m * 0.5 + strip.ramp_m)).abs() < 1e-8)
        {
            return Err(Invalid("invalid channel footprint"));
        }
        count += s.knots.len() - 1;
        let k = strip
            .knots
            .iter()
            .position(|p| p[..3] == s.knots[0][..3])
            .ok_or(Invalid("unknown channel start"))?;
        if count > 1024
            || k + s.knots.len() > strip.knots.len()
            || s.knots
                .iter()
                .zip(&strip.knots[k..])
                .any(|(a, b)| a[..3] != b[..3] || a[4] <= 0. || !(0. ..=1.).contains(&a[5]))
        {
            return Err(Invalid("current off signed channel"));
        }
    }
    let c = Contact {
        key: b.key,
        owner,
        terrain: t,
        bed,
        sheets: b.currents,
        radius: b.recipe.radius_km * 1000.,
    };
    *BOUND.lock().map_err(|_| Invalid("channel binding"))? = Some(Arc::new(c));
    Ok(json!({"value":count,"terrain":b.terrain}))
}
pub fn get(owner: u64, key: &str) -> Result<Arc<Contact>, Invalid> {
    BOUND
        .lock()
        .map_err(|_| Invalid("channel binding"))?
        .as_ref()
        .filter(|c| c.owner == owner && c.key == key)
        .cloned()
        .ok_or(Invalid("stale channel binding"))
}

// Body-local metres, including across cube edges. A footprint can overlap
// a narrow stream even if its centre falls on dry ground.
pub fn level(sheets: &[Sheet], radius: f64, up: [f64; 3]) -> Option<f64> {
    let mut stage = None;
    visit(sheets, radius, up, 0., |z, _| {
        stage = Some(stage.map_or(z, |v: f64| v.max(z)))
    });
    stage
}
fn visit(
    sheets: &[Sheet],
    radius: f64,
    up: [f64; 3],
    pad: f64,
    mut hit: impl FnMut(f64, [f64; 3]),
) {
    for sheet in sheets {
        let limit = (sheet.half_width_m + pad).powi(2);
        for pair in sheet.knots.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let axis: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let delta: [f64; 3] = std::array::from_fn(|i| up[i] - a[i]);
            let dot = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
            let t = (dot(delta, axis) / dot(axis, axis)).clamp(0., 1.);
            let d = std::array::from_fn(|i| delta[i] - t * axis[i]);
            if dot(d, d) * radius * radius <= limit {
                let z = a[3] + t * (b[3] - a[3]);
                hit(z, d);
            }
        }
    }
}
impl Contact {
    // Test the point in the habitat disk closest to the channel axis.
    // Ray extends the sheet under the shoulders and clips it by depth.
    // Treating this whole width as wet would clear both banks.
    fn overlaps(&self, up: [f64; 3], pad: f64) -> Result<bool, Invalid> {
        if !self.bed.nearby(up, pad) {
            return Ok(false);
        }
        let mut wet = Ok(false);
        visit(&self.sheets, self.radius, up, pad, |stage, d| {
            if !matches!(wet, Ok(false)) {
                return;
            }
            let len = d[0].hypot(d[1]).hypot(d[2]);
            let t = (pad / self.radius).min(len) / len.max(1e-20);
            let mut p: [f64; 3] = std::array::from_fn(|i| up[i] - t * d[i]);
            let r = p[0].hypot(p[1]).hypot(p[2]);
            for v in &mut p {
                *v /= r;
            }
            wet = self
                .terrain
                .ground(p)
                .map(|h| f64::from(self.bed.height(p, h)) < stage);
        });
        wet
    }
    pub fn observe(&self, t: &Terrain, up: [f64; 3]) -> Result<(f64, Option<f64>), Invalid> {
        if self.terrain.id() != t.id() {
            return Err(Invalid("channel base mismatch"));
        }
        Ok((
            self.bed.height(up, t.ground(up)?) as f64,
            if self.bed.nearby(up, 0.) {
                level(&self.sheets, self.radius, up)
            } else {
                None
            },
        ))
    }
}
pub fn mask(owner: u64, key: String, up: Vec<[f64; 3]>, pad: f64) -> Result<Value, Invalid> {
    if up.len() > 100 || !(0. ..=100.).contains(&pad) {
        return Err(Invalid("invalid channel mask"));
    }
    let c = get(owner, &key)?;
    let flags: Vec<_> = up
        .into_iter()
        .map(|p| c.overlaps(p, pad))
        .collect::<Result<_, _>>()?;
    Ok(json!({"value":flags.len(),"mask":flags}))
}
