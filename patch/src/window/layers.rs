//! Layered ground uses the same owner addresses and coarse proposals
//! as ground/1. Higher detail can only use ground left by earlier layers.
use super::*;
use botanist::understory::{self, ShortGrass};
use plantae::grass::{Grass, GrassEnvelope};

#[derive(Deserialize, serde::Serialize)]
pub(super) struct Disk {
    pub id: String,
    body_m: [f64; 3],
    radius_m: f64,
}

#[derive(Deserialize)]
pub(super) struct Layers {
    pub infill: bool,
    #[serde(default)]
    pub tallgrass: bool,
    pub exclusions: Vec<Disk>,
}

#[derive(Default)]
pub(super) struct Evidence {
    pub variant: Option<u8>,
    pub shelter: f64,
    pub source: Option<Box<forest::Source>>,
    pub crown: f64,
    pub canopy: f64,
    pub open_probability: f64,
    pub shade: f64,
    pub shade_source: Option<usize>,
    pub exclusion: Option<usize>,
}

#[derive(Default)]
pub(super) struct Work {
    pub pairs: usize,
    pub skipped: usize,
    pub cleared_plots: usize,
    pub clear: Vec<Value>,
    pub occupied: f64,
}

impl Layers {
    pub fn append(
        &self,
        window: &Window,
        plot: &Plot,
        rows: &mut Vec<Candidate>,
        work: &mut Work,
    ) -> Result<(), Invalid> {
        // The norm of each angular partial of the normalized tangent
        // cube is at most one. Two half-steps reach any point in a plot.
        let centre = plot.point(window.side, window.sphere, [0.5; 2]);
        let arc = window.sphere * std::f64::consts::FRAC_PI_2 / window.side as f64;
        if let Some(d) = self
            .exclusions
            .iter()
            .find(|d| squared(centre, d.body_m).sqrt() + arc <= d.radius_m)
        {
            let stones = if plot.stone.is_some() {
                lithos::trial_count()
            } else {
                0
            };
            let roots = plot
                .plants
                .map_or(0, |[_, density]| botanist::trial_count(density));
            let n = stones
                + roots * (1 + usize::from(self.infill))
                + plot
                    .forest
                    .and_then(|i| window.forests.get(i))
                    .map_or(0, forest::Cell::trials);
            work.skipped += n;
            if let Some([face, left, top, right, bottom]) = window.draw {
                let ([f, x, z], _) = window.chart(plot.owner, [0.5; 2]);
                if f == face && (left..right).contains(&x) && (top..bottom).contains(&z) {
                    work.cleared_plots += 1;
                }
                return Ok(());
            }
            work.clear
                .push(json!({"owner":plot.owner,"scene":d.id,"skipped":n}));
            return Ok(());
        }
        let start = rows.len();
        plot.append(rows, window.side, window.sphere, self.tallgrass)?;
        let mut crown = 0.;
        if let Some([moisture, density]) = plot.plants {
            let seed = plot.seed.parse().map_err(|_| Invalid("seed"))?;
            let grass =
                |form| GrassEnvelope::generate(seed, plantae::grass::Site { moisture, form });
            if rows[start..].iter().any(|r| r.kind == "tuft") {
                crown = grass(if self.tallgrass {
                    TallMeadow::FORM
                } else {
                    Grass::Perennial
                })?
                .crown_radius_m;
            }
            if self.infill && botanist::trial_count(density) > 0 {
                let g = grass(Grass::Grama)?;
                for p in ShortGrass::generate(
                    seed,
                    understory::Site {
                        moisture,
                        density,
                        radius_m: g.radius_m,
                    },
                )? {
                    let uv = [p.x, p.y];
                    let [face, x, z] = plot.owner;
                    rows.push(Candidate {
                        id: format!("ground-1/{face}/{x}/{z}/{seed}/short/{}", p.id),
                        owner: plot.owner,
                        uv,
                        point: plot.point(window.side, window.sphere, uv),
                        kind: "short",
                        radius: p.radius_m,
                        height: g.height_m,
                        draw: p.draw,
                        probability: p.probability,
                        reason: p.reason,
                        blocker: None,
                        extra: Evidence::default(),
                    });
                }
            }
        }
        if let Some(index) = plot.forest {
            window
                .forests
                .get(index)
                .ok_or(Invalid("forest index"))?
                .append(window, plot, rows)?;
        }
        for c in &mut rows[start..] {
            if c.kind != "stone" && c.extra.variant.is_none() {
                c.extra.open_probability = c.probability;
                c.extra.canopy =
                    splat_provider::fraction("canopy", plot.canopy.ok_or(Invalid("canopy"))?)?;
                if c.kind == "tuft" {
                    c.extra.crown = crown;
                }
                c.probability =
                    understory::establishment(c.probability, c.extra.canopy, 0., c.kind == "short");
                if c.reason == "admitted" && c.draw >= c.probability {
                    c.reason = "canopy_shade";
                }
            }
            if let Some(i) = self
                .exclusions
                .iter()
                .position(|d| squared(d.body_m, c.point) <= (c.radius + d.radius_m).powi(2))
            {
                c.reason = "authored_exclusion";
                c.extra.exclusion = Some(i);
            }
        }
        Ok(())
    }
    pub fn describe(&self, c: &Candidate, rows: &[Candidate], v: &mut Value) {
        if let Some(i) = c.extra.exclusion {
            v["excluded_by"] = json!(self.exclusions[i].id);
        }
        if c.kind == "stone" {
            v["burial_m"] = json!(2. * c.radius - c.height);
        } else if let Some(variant) = c.extra.variant {
            v["variant"] = json!(variant);
            if let Some(source) = &c.extra.source {
                source.describe(v, c.kind);
            } else {
                v["wash_shelter"] = json!(c.extra.shelter);
            }
            v["canopy"] = json!(c.extra.canopy);
        } else {
            v["open_probability"] = json!(c.extra.open_probability);
            v["canopy"] = json!(c.extra.canopy);
            v["shade"] = json!(c.extra.shade);
            if let Some(i) = c.extra.shade_source {
                v["shaded_by"] = json!(rows[i].id);
            }
            if c.kind == "tuft" {
                v["crown_radius_m"] = json!(c.extra.crown);
            }
        }
        v["footprint_m2"] = json!(std::f64::consts::PI * c.radius * c.radius);
    }
}

// Only admitted tall tufts shade short grass. Keep the strongest
// interception and break ties by ID for order-independent explanations.
pub(super) fn shade(rows: &mut [Candidate], work: &mut Work) {
    let key = |p: [f64; 3]| p.map(|v| (v / understory::MAX_SHADE_M).floor() as i32);
    let mut bins: BTreeMap<Bucket, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        if r.reason == "admitted" && r.extra.crown > 0. {
            bins.entry(key(r.point)).or_default().push(i);
        }
    }
    for i in 0..rows.len() {
        let c = &rows[i];
        if c.kind != "short" || c.reason != "admitted" {
            continue;
        }
        let source = nearby(key(c.point))
            .filter_map(|k| bins.get(&k))
            .flatten()
            .filter_map(|&j| {
                work.pairs += 1;
                let b = &rows[j];
                if b.height <= c.height {
                    return None;
                }
                let shade = understory::shade(squared(c.point, b.point).sqrt(), b.extra.crown);
                (shade > 0.).then_some((shade, j))
            })
            .max_by(|(a, i), (b, j)| a.total_cmp(b).then_with(|| rows[*j].id.cmp(&rows[*i].id)));
        if let Some((shade, j)) = source {
            let r = &mut rows[i];
            r.extra.shade = shade;
            r.extra.shade_source = Some(j);
            r.probability =
                understory::establishment(r.extra.open_probability, r.extra.canopy, shade, true);
            if r.draw >= r.probability {
                r.reason = "local_shade";
            }
        }
    }
}
