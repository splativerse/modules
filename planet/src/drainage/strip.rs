//! Compact, weather-independent channel cuts for consumers of signed
//! terrain. The same body-fixed directions work on either side of a tile.
use super::*;
mod sediment;
pub use sediment::{Budget, Deposit, Stock};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BedStrip {
    pub from: u32,
    pub to: u32,
    pub width_m: f64,
    pub ramp_m: f64,
    /// Generated channels use a graded elevation in metres above datum.
    /// Diagnostic strips retain their original relative incision.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub graded: bool,
    // Unit direction followed by elevation or depth removed in metres.
    pub knots: Vec<[f64; 4]>,
}

impl BedStrip {
    pub fn from_sections(sections: &[Section], limit: f64) -> Result<Self, Invalid> {
        let head = sections.first().ok_or(Invalid("empty channel"))?;
        let mut knots = Vec::with_capacity(sections.len());
        for (i, s) in sections.iter().enumerate() {
            if s.from != head.from
                || s.to != head.to
                || s.width_m != head.width_m
                || s.station != i
                || s.points.len() != 33
            {
                return Err(Invalid("inconsistent channel sections"));
            }
            let [x, y, z] = s.points[16].up;
            knots.push([x, y, z, s.cut_m]);
        }
        Ok(Self {
            graded: false,
            from: head.from,
            to: head.to,
            width_m: head.width_m,
            ramp_m: limit * 1.5,
            knots,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Banks {
    pub base: String,
    pub strips: Vec<BedStrip>,
}

struct Segment {
    deposit: Option<Deposit>,
    a: V,
    axis: V,
    inverse: f64,
    start: f64,
    end: f64,
    graded: bool,
    half: f64,
    ramp: f64,
}
struct Block {
    low: V,
    high: V,
    first: usize,
    last: usize,
}

pub struct BankField {
    pub sediment: Budget,
    pub revision: String,
    radius: f64,
    low: V,
    high: V,
    blocks: Vec<Block>,
    segments: Vec<Segment>,
}

impl Banks {
    pub fn compile(&self, terrain: &Terrain) -> Result<BankField, Invalid> {
        use sha2::{Digest, Sha256};
        if self.base != terrain.id()
            || self.strips.is_empty()
            || self.strips.len() > 64
            || self.strips.windows(2).any(|w| w[0].from >= w[1].from)
            || self.strips.iter().map(|s| s.knots.len()).sum::<usize>() > 4096
        {
            return Err(Invalid("invalid bed selection"));
        }
        let radius = terrain.recipe.radius_km * 1000.;
        let mut segments = Vec::new();
        let mut digest = Sha256::new();
        digest.update(self.base.as_bytes());
        for s in &self.strips {
            if s.from as usize >= CELLS
                || s.to as usize >= CELLS
                || s.from == s.to
                || !(0.01..=1000.).contains(&s.width_m)
                || !(0.015..=150.).contains(&s.ramp_m)
                || s.knots.len() < 2
            {
                return Err(Invalid("invalid bed dimensions"));
            }
            if s.graded {
                digest.update(b"graded-v2");
            }
            digest.update(s.from.to_le_bytes());
            digest.update(s.to.to_le_bytes());
            digest.update((s.knots.len() as u32).to_le_bytes());
            digest.update(s.width_m.to_le_bytes());
            digest.update(s.ramp_m.to_le_bytes());
            let point = |p: &[f64; 4]| V::new(p[0], p[1], p[2]);
            for p in &s.knots {
                let up = point(p);
                if !up.is_finite()
                    || (up.length_squared() - 1.).abs() > 1e-8
                    || if s.graded {
                        !(0.0..=100_000.).contains(&p[3])
                    } else {
                        !(0.0..=100.).contains(&p[3]) || p[3] * 1.5 > s.ramp_m
                    }
                {
                    return Err(Invalid("invalid bed knot"));
                }
                for v in p {
                    digest.update(v.to_le_bytes());
                }
            }
            if point(&s.knots[0]).distance(center(s.from as usize)) > 1e-10
                || point(s.knots.last().unwrap()).distance(center(s.to as usize)) > 1e-10
            {
                return Err(Invalid("bed endpoints differ from reach"));
            }
            for pair in s.knots.windows(2) {
                let a = point(&pair[0]) * radius;
                let axis = point(&pair[1]) * radius - a;
                let square = axis.length_squared();
                if !(1e-8..=1e8).contains(&square) {
                    return Err(Invalid("invalid bed step"));
                }
                segments.push(Segment {
                    deposit: None,
                    a,
                    axis,
                    inverse: 1. / square,
                    start: pair[0][3],
                    end: pair[1][3],
                    graded: s.graded,
                    half: s.width_m * 0.5,
                    ramp: s.ramp_m,
                });
            }
        }
        let mut blocks = Vec::new();
        let mut low = V::splat(f64::INFINITY);
        let mut high = -low;
        for (k, chunk) in segments.chunks(16).enumerate() {
            let mut lo = V::splat(f64::INFINITY);
            let mut hi = -lo;
            for s in chunk {
                let pad = V::splat(s.half + s.ramp + s.axis.length_squared() / radius);
                lo = lo.min(s.a.min(s.a + s.axis) - pad);
                hi = hi.max(s.a.max(s.a + s.axis) + pad);
            }
            blocks.push(Block {
                low: lo,
                high: hi,
                first: 16 * k,
                last: 16 * k + chunk.len(),
            });
            low = low.min(lo);
            high = high.max(hi);
        }
        let sediment = sediment::history(terrain, &self.strips, &mut segments)?;
        Ok(BankField {
            sediment,
            revision: format!("banks-v1/{:x}", digest.finalize()),
            radius,
            low,
            high,
            blocks,
            segments,
        })
    }
}

impl BankField {
    pub fn radius_m(&self) -> f64 {
        self.radius
    }
    /// Reject distant footprints before testing individual water spans.
    pub fn nearby(&self, up: [f64; 3], margin_m: f64) -> bool {
        let p = V::from_array(up) * self.radius;
        let pad = V::splat(margin_m);
        let covers = |lo: V, hi: V| !(p.cmplt(lo - pad).any() || p.cmpgt(hi + pad).any());
        covers(self.low, self.high) && self.blocks.iter().any(|b| covers(b.low, b.high))
    }
    pub fn deposits(&self) -> impl Iterator<Item = &Deposit> {
        self.segments.iter().filter_map(|s| s.deposit.as_ref())
    }

    pub fn height(&self, up: [f64; 3], original_m: f32) -> f32 {
        self.contact(up, original_m).0
    }

    /// The same winning cut supplies height and material lineage.
    pub fn contact(&self, up: [f64; 3], original_m: f32) -> (f32, Option<BedContact<'_>>) {
        let p = V::from_array(up) * self.radius;
        if original_m <= 0. || p.cmplt(self.low).any() || p.cmpgt(self.high).any() {
            return (original_m, None);
        }
        let mut cut = 0f64;
        let mut contact = None;
        for block in &self.blocks {
            if p.cmplt(block.low).any() || p.cmpgt(block.high).any() {
                continue;
            }
            for s in &self.segments[block.first..block.last] {
                let t = sat((p - s.a).dot(s.axis) * s.inverse);
                let center = (s.a + s.axis * t).normalize() * self.radius;
                let d = center.distance(p);
                if d >= s.half + s.ramp {
                    continue;
                }
                let z = mix(s.start, s.end, t);
                let depth = if s.graded {
                    (original_m as f64 - z).clamp(0., 100.)
                } else {
                    z
                };
                if depth <= cut {
                    continue;
                }
                let Some(deposit) = &s.deposit else {
                    let weight = 1. - smooth((d - s.half) / s.ramp);
                    if depth * weight > cut {
                        cut = depth * weight;
                        contact = None;
                    }
                    continue;
                };
                // Vary bank retreat along the exposed flank. The thalweg
                // and the outside shoulder are fixed. World positions
                // preserve the phase through page and cube boundaries.
                let undulation = 0.5
                    + 0.27 * (p.dot(V::new(0.052, 0.096, -0.071))).sin()
                    + 0.15 * (p.dot(V::new(-0.17, 0.31, 0.12))).sin()
                    + 0.08 * (p.dot(V::new(0.9, 0.58, -0.37))).sin();
                let width = s.half * (0.57 + 0.78 * undulation);
                let width = width.min(s.half + s.ramp * 0.4);
                let flank = smooth((d - width) / (s.half + s.ramp - width));
                let cross = d / width;
                let toe = smooth((cross - 0.65) / 0.5) * (1. - smooth(flank / 0.48));
                let bar = smooth((cross - 0.13) / 0.43) * (1. - smooth((cross - 0.72) / 0.48));
                let length = s.axis.length();
                let packed = |mass: f64, band: f64| mass / (1800. * length * band);
                let apron = packed(deposit.toe.kg(), width * 0.6);
                let bed = packed(deposit.bar.kg(), width);
                let settled = (toe * apron + bar * bed).min(0.35 * depth);
                let removed = (depth - settled) * (1. - flank);
                if removed > cut {
                    cut = removed;
                    contact = Some(BedContact {
                        deposit,
                        t,
                        wall: 4. * flank * (1. - flank),
                        toe: toe * sat(apron / 0.025),
                        bar: bar * sat(bed / 0.006),
                        settled_m: settled * (1. - flank),
                    });
                }
            }
        }
        (banks::floor(original_m, cut) as f32, contact)
    }
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BedContact<'a> {
    pub deposit: &'a Deposit,
    pub t: f64,
    pub wall: f64,
    pub toe: f64,
    pub bar: f64,
    pub settled_m: f64,
}
