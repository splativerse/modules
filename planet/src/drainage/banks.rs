//! Optional bank cross sections on the final survey. The cut is dry
//! geometry, independent of discharge, ice and the current weather tick.
//! The original terrain and the regional routing network stay immutable.
use super::*;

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

pub(super) struct SectionInput<'a> {
    pub from: u32,
    pub to: u32,
    pub bed: &'a channel::Bed,
    pub width_m: f64,
    pub current: Option<&'a Current>,
}

/// Preserve both regional endpoints. On a descending link the floor
/// z - cut(z) stays descending because |d cut/d z| is at most 0.75.
/// The resulting height cannot cross the sea datum.
fn incision(z: f64, start: f64, end: f64, limit: f64) -> f64 {
    limit * smooth((start - z).min(z - end.max(0.)) / (2. * limit))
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
        let input = flow.section_input(id, network, revision)?;
        let bed = input.bed;
        let n = bed.heights.len();
        if !(0.01..=100.).contains(&cut_m) || input.width_m > 1000. || n > 65536 / 33 {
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
        // The same reverse pass as the current keeps the shifted surface
        // nonincreasing, even over a long pool interrupted by a local rise.
        let mut next = f64::NEG_INFINITY;
        for station in (0..n).rev() {
            let first = station * 33;
            if heights[first + 16] != bed.heights[station] {
                return Err(Invalid("bank and channel bed differ"));
            }
            let z = bed.heights[station] as f64;
            let cut = incision(z, bed.heights[0] as f64, bed.heights[n - 1] as f64, cut_m);
            let level = input.current.map(|c| {
                next = next.max(c.level_m[station] - cut);
                next
            });
            let points: Vec<_> = offsets
                .iter()
                .enumerate()
                .map(|(j, &offset_m)| {
                    let h = heights[first + j];
                    let weight = 1. - smooth((offset_m.abs() - half) / ramp);
                    let ground_m = if h > 0. {
                        (h as f64 - cut * weight).max(0.01).min(h as f64)
                    } else {
                        h as f64
                    };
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
                points,
            });
        }
        sections.reverse();
        Ok(sections)
    }
}

#[test]
fn taper_preserves_grade_and_junctions() {
    for cut in [0.1, 3., 7., 80.] {
        let bed = |z| z - incision(z, 100., 20., cut);
        assert_eq!(bed(100.), 100.);
        assert_eq!(bed(20.), 20.);
        for i in 0..8000 {
            let z = 20. + i as f64 / 100.;
            assert!(bed(z + 0.01) > bed(z));
        }
    }
}
