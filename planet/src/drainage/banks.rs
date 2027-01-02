//! Optional bank cross sections on the final survey. The cut is dry
//! geometry, independent of discharge, ice and the current weather tick.
//! The original terrain and the regional routing network stay immutable.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub from: u32,
    pub to: u32,
    pub station: usize,
    pub width_m: f64,
    pub cut_m: f64,
    pub level_m: Option<f64>,
    pub contained: bool,
    pub span: Option<Span>,
    pub points: Vec<BankPoint>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankPoint {
    pub up: [f64; 3],
    pub offset_m: f64,
    pub original_m: f32,
    pub ground_m: f64,
    pub depth_m: f64,
}

/// Sampled evidence for the segment up to the next station. Negative
/// bank clearance means that the proposed surface escaped a shoulder.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    /// Positive depth through the shoreline, where dry shoulders end.
    pub sea_contact: bool,
    pub contained: bool,
    pub intervals: usize,
    pub spacing_m: f64,
    pub min_depth_m: f64,
    pub min_bank_m: f64,
}

pub(super) fn floor(h: f32, cut: f64) -> f64 {
    let z = h as f64;
    if z > 0. {
        (z - cut).max(0.01).min(z)
    } else {
        z
    }
}

pub(super) struct SectionInput<'a> {
    pub from: u32,
    pub to: u32,
    pub bed: &'a channel::Bed,
    pub sea_outlet: bool,
    pub width_m: f64,
    pub current: Option<&'a Current>,
}

// Distance in vertical metres to the closest end of the declared
// network. Use both directions so a neighbouring short link limits
// incision on either side of a junction, including on tributaries.
fn margins(links: &[(u32, u32, f64)]) -> BTreeMap<u32, f64> {
    let mut heads = BTreeSet::new();
    let mut tails = BTreeSet::new();
    let mut edges = BTreeMap::<u32, Vec<(u32, f64)>>::new();
    for &(a, b, drop) in links {
        heads.insert(a);
        tails.insert(b);
        edges.entry(a).or_default().push((b, drop));
        edges.entry(b).or_default().push((a, drop));
    }
    let mut queue: BinaryHeap<_> = heads
        .symmetric_difference(&tails)
        .map(|&i| Reverse((0u64, i)))
        .collect();
    let mut result = BTreeMap::new();
    while let Some(Reverse((bits, i))) = queue.pop() {
        if result.contains_key(&i) {
            continue;
        }
        let d = f64::from_bits(bits);
        result.insert(i, d);
        for &(j, h) in &edges[&i] {
            queue.push(Reverse(((d + h).to_bits(), j)));
        }
    }
    result
}

// Along each link the distance changes by at most a metre per metre
// of relief. Subtracting this taper preserves the sign of the grade.
fn incision(z: f64, start: (f64, f64), end: (f64, f64), limit: f64) -> f64 {
    let margin = (start.1 + (start.0 - z).abs()).min(end.1 + (end.0 - z).abs());
    limit * smooth(margin.min(z) / (2. * limit))
}

struct Profile {
    coast: Option<usize>,
    cuts: Vec<f64>,
    levels: Option<Vec<f64>>,
}

fn profiles(inputs: &[SectionInput<'_>], limit: f64) -> BTreeMap<u32, Profile> {
    let links: Vec<_> = inputs
        .iter()
        .map(|x| {
            let h = &x.bed.heights;
            (x.from, x.to, (h[0] as f64 - h[h.len() - 1] as f64).abs())
        })
        .collect();
    let distance = margins(&links);
    // At most 64 declared links on an acyclic potential network.
    // Always solve the receiver before a donor. A raised tail controls
    // the upstream waterline even if its bed falls faster than the stage.
    let mut result = BTreeMap::<u32, Profile>::new();
    let mut pending: BTreeSet<_> = inputs.iter().map(|x| x.from).collect();
    while !pending.is_empty() {
        for x in inputs {
            if pending.contains(&x.to) || !pending.remove(&x.from) {
                continue;
            }
            let h = &x.bed.heights;
            let a = (h[0] as f64, distance[&x.from]);
            let b = (h[h.len() - 1] as f64, distance[&x.to]);
            // Follow the connected submerged tail, never an inland dip.
            // Keep the cut through the beach. floor() still preserves the
            // sign of every ground sample, including submerged points.
            let coast = x
                .sea_outlet
                .then(|| h.iter().rposition(|&z| z > 0.))
                .flatten()
                .filter(|&k| k + 1 < h.len());
            let cuts: Vec<_> = h
                .iter()
                .map(|&z| {
                    let z = z as f64;
                    if coast.is_some() {
                        limit * smooth((a.1 + (a.0 - z).abs()) / (2. * limit))
                    } else {
                        incision(z, a, b, limit)
                    }
                })
                .collect();
            let levels = x.current.map(|c| {
                let mut next = result
                    .get(&x.to)
                    .and_then(|p| p.levels.as_ref())
                    .map_or(f64::NEG_INFINITY, |v| v[0]);
                let mut v = c.level_m.clone();
                for (k, (z, &cut)) in v.iter_mut().zip(&cuts).enumerate().rev() {
                    // A rectangular hydraulic section breaks down in
                    // shoaling water. Draw the contact layer toward the
                    // datum while preserving the event discharge at sea.
                    let stage = if let Some(last) = coast {
                        let bed = h[k] as f64;
                        if k > last {
                            0.
                        } else {
                            floor(h[k], cut) + (*z - bed).min(0.15 * bed)
                        }
                    } else {
                        *z - cut
                    };
                    next = next.max(stage);
                    *z = next;
                }
                v
            });
            result.insert(
                x.from,
                Profile {
                    coast,
                    cuts,
                    levels,
                },
            );
        }
    }
    result
}

impl Terrain {
    /// Inspect all stations in one pass through the same survey set used
    /// by the bed. The central nine samples cover the nominal width.
    pub fn bank_sections(
        &self,
        flow: &RunoffMap,
        charts: Option<(&WatershedMap, &[SurveyCell])>,
        id: u32,
        cut_m: f64,
    ) -> Result<Vec<Section>, Invalid> {
        let (network, revision) = if let Some((map, cells)) = charts {
            if self.watershed_revision(cells)? != map.revision() {
                return Err(Invalid("bank survey mismatch"));
            }
            (&map.network, map.revision())
        } else {
            (self.surface_network()?, self.id())
        };
        let inputs = flow.section_inputs(network, revision)?;
        let input = inputs
            .iter()
            .find(|x| x.from == id)
            .ok_or(Invalid("missing channel profile"))?;
        let bed = input.bed;
        let n = bed.heights.len();
        if !(0.01..=100.).contains(&cut_m) || input.width_m > 1000. || n > 65536 / 36 {
            return Err(Invalid("bank section dimensions"));
        }
        let at = |i: usize| V::from_array(bed.directions[i]);
        let radius = self.recipe.radius_km * 1000.;
        let half = input.width_m * 0.5;
        let ramp = 1.5 * cut_m;
        let offsets: [f64; 33] = std::array::from_fn(|i| {
            let k = i as f64 - 16.;
            let a = k.abs();
            k.signum()
                * if a <= 4. {
                    a * half / 4.
                } else {
                    half + (a - 4.) * ramp / 8.
                }
        });
        let mut points = Vec::with_capacity(n * 33);
        for i in 0..n {
            let p = at(i);
            let tangent = at((i + 1).min(n - 1)) - at(i.saturating_sub(1));
            let side = p.cross(tangent).normalize();
            points.extend(offsets.map(|x| {
                if x == 0. {
                    p
                } else {
                    (p + side * (x / radius)).normalize()
                }
            }));
        }
        // Batch the stations and intermediate probes in one survey walk.
        // Limit scratch space even on large planets. Include the spacing
        // in the report so a coarse test cannot imply metre-scale contact.
        let profile = profiles(&inputs, cut_m).remove(&id).unwrap();
        let mut ranges = Vec::with_capacity(n - 1);
        let max_steps = 1 + (65536 - points.len()) / (3 * (n - 1));
        if profile.levels.is_some() {
            for i in 0..n - 1 {
                let a = at(i);
                let b = at(i + 1);
                let length = a.distance(b) * radius;
                let steps = ((length / 2.).ceil() as usize).clamp(2, max_steps);
                let side = a.cross(b).normalize() * ((half + ramp) / radius);
                ranges.push((points.len(), steps, length / steps as f64));
                for k in 1..steps {
                    let p = a.lerp(b, k as f64 / steps as f64).normalize();
                    points.extend([(p - side).normalize(), p, (p + side).normalize()]);
                }
            }
        }
        let heights = if let Some((_, cells)) = charts {
            self.diffusion
                .as_ref()
                .ok_or(Invalid("missing bank surveys"))?
                .drainage_heights(self, cells, &points, 0.)?
        } else {
            points
                .iter()
                .map(|p| self.ground(p.to_array()))
                .collect::<Result<Vec<_>, _>>()?
        };
        let mut sections = Vec::with_capacity(n);
        for station in 0..n {
            let first = station * 33;
            if heights[first + 16] != bed.heights[station] {
                return Err(Invalid("bank and channel bed differ"));
            }
            let cut = profile.cuts[station];
            let level = profile.levels.as_ref().map(|v| v[station]);
            let points: Vec<_> = offsets
                .iter()
                .enumerate()
                .map(|(j, &offset_m)| {
                    let h = heights[first + j];
                    let weight = 1. - smooth((offset_m.abs() - half) / ramp);
                    let ground_m = floor(h, cut * weight);
                    BankPoint {
                        up: points[first + j].to_array(),
                        original_m: h,
                        offset_m,
                        ground_m,
                        depth_m: level.map_or(0., |l| (l - ground_m).max(0.)),
                    }
                })
                .collect();
            let contained =
                points[16].depth_m > 0. && [4, 28].iter().all(|&i| points[i].depth_m == 0.);
            sections.push(Section {
                from: input.from,
                to: input.to,
                station,
                width_m: input.width_m,
                cut_m: cut,
                level_m: level,
                contained,
                span: None,
                points,
            });
        }
        if let Some(levels) = profile.levels {
            for (i, (first, intervals, spacing_m)) in ranges.into_iter().enumerate() {
                let mut min_depth_m = f64::INFINITY;
                let mut min_bank_m = f64::INFINITY;
                for k in 0..=intervals {
                    let t = k as f64 / intervals as f64;
                    let z = mix(levels[i], levels[i + 1], t);
                    let cut = mix(profile.cuts[i], profile.cuts[i + 1], t);
                    let [left, bed, right] = if k == 0 || k == intervals {
                        let offset = (i + usize::from(k > 0)) * 33;
                        [4, 16, 28].map(|j| heights[offset + j])
                    } else {
                        [0, 1, 2].map(|j| heights[first + 3 * (k - 1) + j])
                    };
                    min_depth_m = min_depth_m.min(z - floor(bed, cut));
                    min_bank_m = min_bank_m.min(left.min(right) as f64 - z);
                }
                // The last crossing may open directly into salt water.
                // No disconnected or re-emerging span can use this path.
                let sea_contact = profile.coast == Some(i)
                    && min_depth_m > 0.
                    && sections[i].contained
                    && levels[i + 1] == 0.;
                sections[i].span = Some(Span {
                    sea_contact,
                    intervals,
                    spacing_m,
                    min_depth_m,
                    min_bank_m,
                    contained: min_depth_m > 0. && min_bank_m >= 0.,
                });
            }
        }
        Ok(sections)
    }
}

#[test]
fn taper_preserves_grade_and_junctions() {
    for cut in [0.1, 3., 7., 80.] {
        let bed = |z| z - incision(z, (100., 0.), (20., 0.), cut);
        assert_eq!(bed(100.), 100.);
        assert_eq!(bed(20.), 20.);
        for i in 0..8000 {
            let z = 20. + i as f64 / 100.;
            assert!(bed(z + 0.01) > bed(z));
        }
    }
}

#[test]
fn short_tributary_constrains_both_sides_of_a_junction() {
    let mut links = [(1, 3, 100.), (2, 3, 1.), (3, 4, 8.), (4, 5, 50.)];
    let d = margins(&links);
    assert_eq!([d[&1], d[&2], d[&3], d[&4], d[&5]], [0., 0., 1., 9., 0.]);
    links.reverse();
    assert_eq!(margins(&links), d);
    let cut = incision(60., (61., 0.), (60., d[&3]), 3.);
    assert!(cut > 0. && cut < 1.);
    assert_eq!(cut, incision(60., (60., d[&3]), (52., d[&4]), 3.));
}
