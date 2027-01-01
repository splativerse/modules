//! Compact, weather-independent channel cuts for consumers of signed
//! terrain. The same body-fixed directions work on either side of a tile.
use super::*;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BedStrip {
    pub from: u32,
    pub to: u32,
    pub width_m: f64,
    pub ramp_m: f64,
    // Unit direction followed by depth removed in metres.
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
    a: V,
    axis: V,
    inverse: f64,
    start: f64,
    end: f64,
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
                    || !(0.0..=100.).contains(&p[3])
                    || p[3] * 1.5 > s.ramp_m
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
                    a,
                    axis,
                    inverse: 1. / square,
                    start: pair[0][3],
                    end: pair[1][3],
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
        Ok(BankField {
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
    pub fn height(&self, up: [f64; 3], original_m: f32) -> f32 {
        let p = V::from_array(up) * self.radius;
        if original_m <= 0. || p.cmplt(self.low).any() || p.cmpgt(self.high).any() {
            return original_m;
        }
        let mut cut = 0f64;
        for block in &self.blocks {
            if p.cmplt(block.low).any() || p.cmpgt(block.high).any() {
                continue;
            }
            for s in &self.segments[block.first..block.last] {
                let t = sat((p - s.a).dot(s.axis) * s.inverse);
                let center = (s.a + s.axis * t).normalize() * self.radius;
                let d = center.distance(p);
                let weight = 1. - smooth((d - s.half) / s.ramp);
                cut = cut.max(mix(s.start, s.end, t) * weight);
            }
        }
        banks::floor(original_m, cut) as f32
    }
}
