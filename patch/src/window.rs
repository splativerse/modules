//! Resolve a bounded disk on the tangent cube. Each plot supplies proposals
//! independently. Clip by centre only after resolving footprint contacts.
mod forest;
mod layers;
use botanist::provider::RootTrials;
use lithos::provider::FragmentTrials;
use plantae::provider::{Meadow, TallMeadow};
use serde::Deserialize;
use serde_json::{json, Value};
use splat_provider::{Invalid, Provider};
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(crate) struct Window {
    centre: [f64; 3],
    radius: f64,
    sphere: f64,
    side: u32,
    plots: Vec<Plot>,
    #[serde(default)]
    forests: Vec<forest::Cell>,
    layers: Option<layers::Layers>,
    // Half-open global owner bounds. Neighbours outside still compete.
    draw: Option<[u32; 5]>,
    // Draw bounds use Ray's fixed chart. Proposal plots get their own
    // resolution so the physical density survives a change in radius.
    chart_side: Option<u32>,
}

#[derive(Deserialize)]
struct Plot {
    owner: [u32; 3],
    axes: [i32; 3],
    seed: String,
    stone: Option<[f64; 2]>,
    materials: Option<[u8; 4]>,
    bank: Option<f64>,
    plants: Option<[f64; 2]>,
    canopy: Option<f64>,
    forest: Option<usize>,
}

struct Candidate {
    id: String,
    owner: [u32; 3],
    uv: [f64; 2],
    point: [f64; 3],
    kind: &'static str,
    radius: f64,
    height: f64,
    draw: f64,
    probability: f64,
    reason: &'static str,
    blocker: Option<usize>,
    extra: layers::Evidence,
}

impl Plot {
    fn point(&self, side: u32, sphere: f64, uv: [f64; 2]) -> [f64; 3] {
        let slope = |i: u32, d: f64| {
            (((f64::from(i) + d) / f64::from(side) - 0.5) * std::f64::consts::FRAC_PI_2).tan()
        };
        let u = slope(self.owner[1], uv[0]);
        let v = slope(self.owner[2], uv[1]);
        let length = sphere / (1.0 + u * u + v * v).sqrt();
        let mut point = [0.; 3];
        for (axis, value) in self.axes.into_iter().zip([1., u, v]) {
            point[axis.unsigned_abs() as usize - 1] = f64::from(axis.signum()) * value * length;
        }
        point
    }

    fn append(
        &self,
        out: &mut Vec<Candidate>,
        side: u32,
        sphere: f64,
        tallgrass: bool,
    ) -> Result<(), Invalid> {
        let seed = self.seed.parse().map_err(|_| Invalid("seed"))?;
        let mut add = |id: u64, uv, kind, radius, height, draw, probability, reason| {
            // Keys retain owner coordinates even if two random streams collide.
            let [face, x, z] = self.owner;
            out.push(Candidate {
                id: format!("ground-1/{face}/{x}/{z}/{seed}/{kind}/{id}"),
                owner: self.owner,
                uv,
                point: self.point(side, sphere, uv),
                kind,
                radius,
                height,
                draw,
                probability,
                reason,
                blocker: None,
                extra: Default::default(),
            });
        };
        if let Some([mineral_share, wet_share]) = self.stone {
            use lithos::provider::Site;
            let mineral_share =
                lithos::provider::fragment_share(mineral_share, self.materials, self.bank)?;
            for f in FragmentTrials::generate(
                seed,
                Site {
                    mineral_share,
                    wet_share,
                },
            )? {
                add(
                    f.id,
                    [f.x, f.y],
                    "stone",
                    f.radius_m,
                    2. * f.radius_m - f.burial_m,
                    f.mineral_draw,
                    mineral_share,
                    f.reason,
                );
            }
        }
        if let Some([moisture, density]) = self.plants {
            use botanist::provider::Site;
            let input = plantae::provider::Site { moisture };
            let g = if tallgrass {
                TallMeadow::generate(seed, input)?
            } else {
                Meadow::generate(seed, input)?
            };
            let site = Site {
                moisture,
                density,
                tuft_radius_m: g.tuft_radius_m,
                flower_radius_m: g.flower_radius_m,
            };
            for p in RootTrials::generate(seed, site)? {
                let (kind, height) = if p.flower {
                    ("flower", g.flower_height_m)
                } else {
                    ("tuft", g.tuft_height_m)
                };
                add(
                    p.id,
                    [p.x, p.y],
                    kind,
                    p.radius_m,
                    height,
                    p.draw,
                    p.probability,
                    p.reason,
                );
            }
        }
        Ok(())
    }
}

fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

// Maximum footprint diameter in this revision. The host includes three
// diameters of support for root -> root -> stone -> stone dependencies.
const DIAMETER: f64 = 0.2;
type Bucket = [i32; 3];

fn bucket(p: [f64; 3]) -> Bucket {
    p.map(|x| (x / DIAMETER).floor() as i32)
}

fn nearby(key: Bucket) -> impl Iterator<Item = Bucket> {
    let [x, y, z] = key;
    (-1..=1).flat_map(move |dx| {
        (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [x + dx, y + dy, z + dz]))
    })
}

// Within a layer, an eligible larger disk reserves priority even if
// another disk beats it. This local rule bounds the dependency chain.
// Only admitted stones and deposits occupy ground before recruitment.
fn layer(c: &Candidate) -> u8 {
    match c.kind {
        "stone" => 0,
        "litter" | "deadwood" => 1,
        "short" => 3,
        _ => 2,
    }
}

fn resolve(rows: &mut [Candidate], work: &mut layers::Work) {
    let mut buckets: BTreeMap<Bucket, Vec<usize>> = BTreeMap::new();
    for (i, c) in rows.iter().enumerate() {
        if c.reason == "admitted" {
            buckets.entry(bucket(c.point)).or_default().push(i);
        }
    }
    let deposits = rows.iter().any(|r| layer(r) == 1);
    let fine = rows.iter().any(|r| r.kind == "short");
    for (source, target, reason) in [
        (0, 0, "stone_priority"),
        (0, 1, "stone_contact"),
        (1, 1, "deposit_priority"),
        (0, 2, "stone_contact"),
        (1, 2, "surface_deposit"),
        (2, 2, "root_priority"),
        (0, 3, "stone_contact"),
        (1, 3, "surface_deposit"),
        (2, 3, "protected_root"),
        (3, 3, "short_priority"),
    ] {
        if !deposits && (target == 1 || source == 1) {
            continue;
        }
        if target == 3 && !fine {
            break;
        }
        if source == 3 {
            layers::shade(rows, work);
        }
        let mut conflicts = Vec::new();
        for (i, c) in rows.iter().enumerate() {
            if c.reason != "admitted" || layer(c) != target {
                continue;
            }
            let blocker = nearby(bucket(c.point))
                .filter_map(|k| buckets.get(&k))
                .flatten()
                .copied()
                .filter(|&j| {
                    let b = &rows[j];
                    work.pairs += 1;
                    if j == i || b.reason != "admitted" || layer(b) != source {
                        return false;
                    }
                    let earlier = b.radius > c.radius || (b.radius == c.radius && b.id < c.id);
                    (source != target || earlier)
                        && squared(c.point, b.point) <= (b.radius + c.radius).powi(2)
                })
                .min_by(|&j, &k| rows[j].id.cmp(&rows[k].id));
            if let Some(j) = blocker {
                conflicts.push((i, j));
            }
        }
        for (i, j) in conflicts {
            rows[i].reason = reason;
            rows[i].blocker = Some(j);
        }
    }
}

impl Window {
    fn chart(&self, [face, x, z]: [u32; 3], uv: [f64; 2]) -> ([u32; 3], [f64; 2]) {
        let chart = self.chart_side.unwrap_or(self.side);
        if chart == self.side {
            return ([face, x, z], uv);
        }
        let axis = |i, u: f64| (f64::from(i) + u) * f64::from(chart) / f64::from(self.side);
        let (u, v) = (axis(x, uv[0]), axis(z, uv[1]));
        ([face, u as u32, v as u32], [u.fract(), v.fract()])
    }

    pub(crate) fn evaluate(self) -> Result<Value, Invalid> {
        let mut generators = BTreeMap::new();
        let mut work = layers::Work::default();
        let mut rows = vec![];
        for plot in &self.plots {
            if let Some(l) = &self.layers {
                l.append(&self, plot, &mut rows, &mut work)?;
            } else {
                plot.append(&mut rows, self.side, self.sphere, false)?;
            }
        }
        if rows.iter().any(|r| r.kind == "stone") {
            generators.insert(FragmentTrials::NAME, FragmentTrials::REVISION);
        }
        if !self.forests.is_empty() {
            use botanist::understory::ForestFloor;
            generators.insert(ForestFloor::NAME, ForestFloor::REVISION);
        }
        if rows.iter().any(|r| r.extra.source.is_some()) {
            use plantae::provider::Shedding;
            generators.insert(Shedding::NAME, Shedding::REVISION);
        }
        if rows
            .iter()
            .any(|r| matches!(r.kind, "tuft" | "flower" | "short"))
        {
            if self.layers.as_ref().is_some_and(|l| l.tallgrass) {
                generators.insert(TallMeadow::NAME, TallMeadow::REVISION);
            } else {
                generators.insert(Meadow::NAME, Meadow::REVISION);
            }
            generators.insert(RootTrials::NAME, RootTrials::REVISION);
        }
        if rows.iter().any(|r| r.radius * 2. > DIAMETER) {
            return Err(Invalid("contact diameter"));
        }
        resolve(&mut rows, &mut work);
        if self.layers.is_some() {
            use botanist::understory::ShortGrass;
            use plantae::grass::GrassEnvelope;
            if rows.iter().any(|r| r.kind == "tuft" || r.kind == "short") {
                generators.insert(GrassEnvelope::NAME, GrassEnvelope::REVISION);
            }
            if rows.iter().any(|r| r.kind == "short") {
                generators.insert(ShortGrass::NAME, ShortGrass::REVISION);
            }
        }
        if let Some([face, left, top, right, bottom]) = self.draw {
            let mut placements = Vec::new();
            // Neighbours participate in contacts but only local owners count
            // towards the window. Keep totals, never the full rejected set.
            let mut decisions = BTreeMap::<_, BTreeMap<_, usize>>::new();
            for r in &rows {
                let (owner, uv) = self.chart(r.owner, r.uv);
                let [f, x, z] = owner;
                if f != face || !(left..right).contains(&x) || !(top..bottom).contains(&z) {
                    continue;
                }
                let counts = decisions.entry(r.kind).or_default();
                *counts.entry(r.reason).or_default() += 1;
                if r.reason == "admitted" {
                    let mut placement = json!({"id":r.id,"owner":owner,"uv":uv,
                                          "kind":r.kind,"height_m":r.height});
                    if let Some(variant) = r.extra.variant {
                        placement["variant"] = json!(variant);
                    }
                    placements.push(placement);
                }
            }
            return Ok(json!({"value":placements.len(),"placements":placements,
                            "decisions":decisions,"clearedPlots":work.cleared_plots,"generators":generators,
                            "plots":self.plots.len(),"examined":rows.len()}));
        }
        let mut decisions = Vec::new();
        let mut count = 0;
        for r in &rows {
            if squared(r.point, self.centre) > self.radius.powi(2) {
                continue;
            }
            let admitted = r.reason == "admitted";
            if admitted {
                count += 1;
            }
            let mut decision = json!({
                "id":r.id, "owner":r.owner, "uv":r.uv, "body_m":r.point, "kind":r.kind,
                "radius_m":r.radius, "height_m":r.height, "draw":r.draw,"probability":r.probability,
                "reason":r.reason,"admitted":admitted,"blocked_by":r.blocker.map(|i|&rows[i].id),
            });
            if let Some(l) = &self.layers {
                l.describe(r, &rows, &mut decision);
                // The blocking deposit can lie just outside the inspection disk.
                if let Some(i) = r.blocker.filter(|&i| layer(&rows[i]) == 1) {
                    if let Some(source) = &rows[i].extra.source {
                        decision["blocked_by_parent"] = json!(source.id);
                    }
                }
                if admitted {
                    work.occupied += std::f64::consts::PI * r.radius * r.radius;
                }
            }
            decisions.push(decision);
        }
        if let Some(l) = &self.layers {
            return Ok(
                json!({"value":count,"decisions":decisions,"plots":self.plots.len(),"examined":rows.len(),
                "generators":generators,"infill":l.infill,"exclusions":l.exclusions,"cleared":work.clear,
                "skipped":work.skipped,"neighbour_visits":work.pairs,"occupied_m2":work.occupied}),
            );
        }
        Ok(
            json!({"value":count,"decisions":decisions,"plots":self.plots.len(),"examined":rows.len(),"generators":generators}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treeless_wash_draws_the_same_shrubs_as_inspection() {
        let plots: Vec<_> = (0..64)
            .map(|n| {
                json!({
                    "owner":[4,500+n%8,500+n/8], "axes":[3,1,-2], "seed":n.to_string(),
                    "canopy":0., "forest":0
                })
            })
            .collect();
        let mut request = json!({
            "plots":plots,"side":1000,"sphere":1000.,"centre":[0.,0.,1000.],"radius":25.,
            "layers":{"infill":false,"exclusions":[]},
            "forests":[{"crowns":[],"moisture":0.2,"density":0.7,"shelter":1.}]
        });
        let evaluate = |q: &Value| {
            serde_json::from_value::<Window>(q.clone())
                .unwrap()
                .evaluate()
                .unwrap()
        };
        let survey = evaluate(&request);
        assert!(survey["generators"].get("plantae.shedding").is_none());
        let decisions = survey["decisions"].as_array().unwrap();
        assert_eq!(decisions.len(), 64);
        assert!(decisions.iter().all(|r| r["kind"] == "shrub"
            && r["wash_shelter"] == 1.
            && r.get("sheltered_by").is_none()
            && r.get("parent_id").is_none()));
        request["draw"] = json!([4, 500, 500, 508, 508]);
        let draw = evaluate(&request);
        let placements = draw["placements"].as_array().unwrap();
        assert!(!placements.is_empty());
        assert_eq!(placements.len(), survey["value"].as_u64().unwrap() as usize);
        for r in placements {
            let d = decisions.iter().find(|d| d["id"] == r["id"]).unwrap();
            assert_eq!(d["admitted"], true);
            for k in ["variant", "height_m", "owner", "uv"] {
                assert_eq!(d[k], r[k]);
            }
        }
        request["layers"]["exclusions"] =
            json!([{"id":"clear","body_m":[0.,0.,1000.],"radius_m":30.}]);
        assert_eq!(evaluate(&request)["value"], 0);
        request["layers"]["exclusions"] = json!([]);
        request["forests"][0]["density"] = json!(0.);
        assert_eq!(evaluate(&request)["value"], 0);
    }

    #[test]
    fn only_admitted_deposits_reserve_ground() {
        let candidate = |kind: &'static str, x: f64, radius| Candidate {
            id: kind.into(),
            owner: [0; 3],
            uv: [0.; 2],
            point: [x, 0., 0.],
            kind,
            radius,
            height: 0.04,
            draw: 0.,
            probability: 1.,
            reason: "admitted",
            blocker: None,
            extra: Default::default(),
        };
        for root in ["fern", "shrub", "tuft", "short"] {
            let mut rows = [candidate("litter", 0., 0.075), candidate(root, 0.1, 0.09)];
            resolve(&mut rows, &mut Default::default());
            assert_eq!(
                (rows[1].reason, rows[1].blocker),
                ("surface_deposit", Some(0))
            );
            let mut rows = [
                candidate("deadwood", 0., 0.1),
                candidate(root, 0.1, 0.09),
                candidate("stone", -0.11, 0.06),
            ];
            resolve(&mut rows, &mut Default::default());
            assert_eq!(rows[0].reason, "stone_contact");
            assert_eq!(rows[1].reason, "admitted");
        }
    }

    // Independent all-pairs enumeration, with no spatial index or
    // dependence on iteration order. Check blockers as well as admissions.
    #[test]
    fn overlapping_plots_match_reference_after_reordering() {
        let mut rows = vec![];
        for n in 0..9 {
            let plot = Plot {
                owner: [4, 4194304 + n % 3, 4194304 + n / 3],
                axes: [3, 1, -2],
                seed: (n + 700).to_string(),
                plants: Some([0.9, 1.0]),
                canopy: None,
                forest: None,
                stone: Some([0.8, 0.0]),
                materials: None,
                bank: None,
            };
            plot.append(&mut rows, 8388608, 6371000., false).unwrap();
        }
        let initial: Vec<_> = rows.iter().filter(|c| c.reason == "admitted").collect();
        let blocks = |a: &Candidate, b: &Candidate| {
            let [dx, dy, dz] = std::array::from_fn(|i| a.point[i] - b.point[i]);
            a.id != b.id && dx.hypot(dy).hypot(dz) <= a.radius + b.radius
        };
        let wins = |a: &Candidate, b: &Candidate| {
            a.radius > b.radius || (a.radius == b.radius && a.id < b.id)
        };
        let rocks: Vec<_> = initial
            .iter()
            .copied()
            .filter(|c| c.kind == "stone")
            .collect();
        let surviving: Vec<_> = rocks
            .iter()
            .copied()
            .filter(|c| !rocks.iter().any(|a| blocks(a, c) && wins(a, c)))
            .collect();
        let open: Vec<_> = initial
            .iter()
            .copied()
            .filter(|c| c.kind != "stone" && !surviving.iter().any(|a| blocks(a, c)))
            .collect();
        let mut expected = BTreeMap::new();
        let mut across = 0;
        for c in initial {
            let (layer, reason) = if c.kind == "stone" {
                (&rocks, "stone_priority")
            } else if surviving.iter().any(|a| blocks(a, c)) {
                (&surviving, "stone_contact")
            } else {
                (&open, "root_priority")
            };
            if let Some(a) = layer
                .iter()
                .filter(|a| blocks(a, c) && (reason == "stone_contact" || wins(a, c)))
                .min_by_key(|a| &a.id)
            {
                across += usize::from(a.owner != c.owner);
                expected.insert(c.id.clone(), (reason, a.id.clone()));
            }
        }
        assert!(across > 0);
        rows.reverse();
        resolve(&mut rows, &mut layers::Work::default());
        for c in &rows {
            if let Some((reason, id)) = expected.remove(&c.id) {
                assert_eq!(c.reason, reason);
                assert_eq!(rows[c.blocker.unwrap()].id, id);
            } else {
                assert_eq!(c.blocker, None);
            }
        }
        assert!(expected.is_empty());
    }
}
