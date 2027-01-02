//! Whole-planet priority flood. A tile edge is never a drainage outlet.
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
mod strip;
pub use strip::{BankField, Banks, BedContact, BedStrip, Budget as SedimentBudget, Deposit, Stock};
mod course;
pub use course::Course;
mod banks;
pub use banks::{BankPoint, Section, Span};
mod channel;
pub use channel::Channel;
mod runoff;
pub use runoff::{Current, RunoffMap};

pub const N: usize = 192;
const CELLS: usize = 6 * N * N;
pub struct Drainage {
    pub rock: Vec<f32>,
    pub receiver: Vec<i32>,
    pub area: Vec<f64>,
    #[cfg(test)]
    pub change: Vec<f32>,
    pub erosion: cube::Grid,
    pub exposure: cube::Grid,
    pub depression: cube::Grid,
}
pub fn center(i: usize) -> V {
    cube::direction(
        i / (N * N),
        ((i % N) as f64 + 0.5) / N as f64,
        ((i / N % N) as f64 + 0.5) / N as f64,
    )
}
fn adjacent(i: usize, dx: i32, dz: i32) -> Option<usize> {
    cube::neighbor(i / (N * N), (i % N) as i32 + dx, (i / N % N) as i32 + dz, N)
}
// A monotone integer rank keeps equal-height flood ties in cell ID order.
fn rank(x: f32) -> u32 {
    let b = if x == 0. { 0 } else { x.to_bits() };
    if x < 0. {
        !b
    } else {
        b ^ (1 << 31)
    }
}

// Shared by historical transport and the post-relief surface. Sink levels
// and adjacency belong to the mesh. Never infer a sink from a missing neighbour.
pub(super) struct Routes {
    pub receiver: Vec<i32>,
    pub spill: Vec<f32>,
    order: Vec<usize>,
}

impl Routes {
    pub fn flood(
        rock: &[f32],
        sink: impl Fn(usize) -> Option<f32>,
        neighbour: impl Fn(usize, i32, i32) -> Option<usize>,
    ) -> Result<Self, Invalid> {
        let size = rock.len();
        if size > i32::MAX as usize || rock.iter().any(|h| !h.is_finite()) {
            return Err(Invalid("invalid drainage mesh"));
        }
        let mut spill = vec![0f32; size];
        let mut receiver = vec![-2; size];
        let mut heap = BinaryHeap::new();
        for (i, &h) in rock.iter().enumerate() {
            if let Some(base) = sink(i) {
                if !base.is_finite() {
                    return Err(Invalid("invalid sink level"));
                }
                receiver[i] = -1;
                spill[i] = h.max(base);
                heap.push(Reverse((rank(spill[i]), rank(h), i)));
            }
        }
        if heap.is_empty() {
            return Err(Invalid("no ocean sink"));
        }
        let mut order = Vec::with_capacity(size);
        while let Some(Reverse((_, _, i))) = heap.pop() {
            order.push(i);
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let Some(j) = neighbour(i, dx, dz) else {
                        continue;
                    };
                    if receiver[j] != -2 {
                        continue;
                    }
                    receiver[j] = i as i32;
                    spill[j] = rock[j].max(spill[i]);
                    heap.push(Reverse((rank(spill[j]), rank(rock[j]), j)));
                }
            }
        }

        if order.len() != size {
            return Err(Invalid("unrouted drainage cells"));
        }
        Ok(Self {
            receiver,
            spill,
            order,
        })
    }

    pub fn accumulate(&self, input: &mut [f64]) {
        assert_eq!(self.order.len(), input.len());
        for &i in self.order.iter().rev() {
            let down = self.receiver[i];
            if down >= 0 {
                input[down as usize] += input[i];
            }
        }
    }

    pub fn outlets(&self) -> Vec<u32> {
        let mut ids = vec![0; self.order.len()];
        for &i in &self.order {
            let down = self.receiver[i];
            ids[i] = if down < 0 {
                i as u32
            } else {
                ids[down as usize]
            };
        }
        ids
    }
}

fn body(radius: f64, rock: &[f32]) -> Result<(Routes, Vec<f64>), Invalid> {
    // A wholly emerged mesh still has a deterministic terminal floor.
    // Its cell keeps its land area and cannot export water to an ocean.
    let floor = if rock.iter().any(|&h| h <= 0.) {
        None
    } else {
        (0..rock.len()).min_by_key(|&i| rank(rock[i]))
    };
    let routes = Routes::flood(
        rock,
        |i| (rock[i] <= 0. || floor == Some(i)).then_some(0.),
        adjacent,
    )?;
    let mut area = vec![0.; CELLS];
    let slopes: Vec<_> = (0..=N)
        .map(|i| ((i as f64 / N as f64 - 0.5) * PI / 2.).tan())
        .collect();
    let corner = |x: usize, z: usize| {
        let (u, v) = (slopes[x], slopes[z]);
        (u * v).atan2((1. + u * u + v * v).sqrt())
    };

    for (i, &h) in rock.iter().enumerate() {
        if h > 0. {
            let x = i % N;
            let z = i / N % N;
            area[i] = radius
                * radius
                * (corner(x + 1, z + 1) - corner(x, z + 1) - corner(x + 1, z) + corner(x, z));
        }
    }

    routes.accumulate(&mut area);
    Ok((routes, area))
}

impl Drainage {
    pub fn new(radius: f64, bed: impl Fn(V) -> f64) -> Result<Self, Invalid> {
        let rock: Vec<_> = (0..CELLS).map(|i| bed(center(i)) as f32).collect();
        let (
            Routes {
                receiver,
                mut spill,
                ..
            },
            area,
        ) = body(radius, &rock)?;
        let mut exposure = Vec::with_capacity(CELLS);
        for i in 0..CELLS {
            let mut count = 0;
            for dx in -1..=1 {
                for dz in -1..=1 {
                    count += usize::from(rock[adjacent(i, dx, dz).unwrap_or(i)] <= 0.);
                }
            }
            exposure.push(count as f32 / 9.);
        }
        let change = transport(&rock, &spill, &receiver, &area, radius);
        // Depth below the lowest outlet on emerged bedrock. This describes
        // a closed basin independently of the presence of liquid or salts.
        for (level, &bed) in spill.iter_mut().zip(&rock) {
            *level = (*level - bed.max(0.)).max(0.);
        }
        Ok(Self {
            depression: cube::Grid::centered(N, &spill),
            erosion: cube::Grid::centered(N, &change),
            exposure: cube::Grid::centered(N, &exposure),
            rock,
            receiver,
            area,
            #[cfg(test)]
            change,
        })
    }
}

fn transport(rock: &[f32], spill: &[f32], receiver: &[i32], area: &[f64], radius: f64) -> Vec<f32> {
    // Accumulate tributaries before estimating each reach's cut and fill.
    let mut own = area.to_vec();
    let mut pending = vec![0u8; CELLS];
    for (i, &j) in receiver.iter().enumerate() {
        if j >= 0 {
            own[j as usize] -= area[i];
            pending[j as usize] += 1;
        }
    }
    let mut queue: Vec<_> = (0..CELLS).filter(|&i| pending[i] == 0).collect();
    let mut load = vec![0.; CELLS];
    let mut change = vec![0f32; CELLS];
    let cell = 4. * PI * radius.powi(2) / CELLS as f64;
    for k in 0..CELLS {
        let i = queue[k];
        let j = receiver[i];
        if j < 0 {
            change[i] = (load[i] / cell * 0.65).clamp(0., 140.) as f32;
            continue;
        }
        let j = j as usize;
        let slope = (spill[i] as f64 - spill[j] as f64) / own[i].sqrt();
        let flow = sat((area[i] / own[i]).log2() / 8.);
        let cut = (rock[i] as f64 * 0.5).min((18. + 670. * flow) * sat(slope * 100.).sqrt());
        let fill = ((spill[i] as f64 - rock[i] as f64).max(0.) + 55.)
            .min((load[i] / own[i] * 0.35) / (1. + 600. * slope));
        change[i] = (fill - cut) as f32;
        load[j] += load[i] + (cut - fill) * own[i];
        pending[j] -= 1;
        if pending[j] == 0 {
            queue.push(j);
        }
    }
    change
}

/// Potential overflow paths on the final signed surface, independent of
/// precipitation and render LOD. IDs are scoped to (body, width, D8).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Watershed {
    pub width: usize,
    pub cell: u32,
    pub center: [f64; 3],
    pub receiver: Option<u32>,
    pub outlet: u32,
    pub height_m: f32,
    pub spill_m: f32,
    pub area_m2: f64,
}

pub(super) struct SurfaceRoutes {
    beds: std::sync::Mutex<std::collections::BTreeMap<u32, Arc<channel::Bed>>>,
    height: Vec<f32>,
    receiver: Vec<i32>,
    outlet: Vec<u32>,
    spill: Vec<f32>,
    area: Vec<f64>,
}

impl Terrain {
    fn surface_network(&self) -> Result<&SurfaceRoutes, Invalid> {
        self.surface_routes
            .get_or_init(|| {
                // Evaluate the regional surface after protected fans. Exclude
                // sub-90 m visual detail, even for a ground-level observation.
                let mut height = Vec::with_capacity(CELLS);
                for i in 0..CELLS {
                    height.push(self.observe(center(i).to_array(), 90.)?.height_m as f32);
                }
                SurfaceRoutes::new(self.recipe.radius_km * 1000., height)
            })
            .as_ref()
            .map_err(|e| *e)
    }

    /// The first query builds one mesh for this immutable terrain revision.
    /// No cell on a survey boundary becomes an outlet merely by being unloaded.
    pub fn watershed(&self, direction: [f64; 3]) -> Result<Watershed, Invalid> {
        let i = cell(direction)?;
        Ok(self.surface_network()?.at(i))
    }

    /// Enumerate the same regional cells as a point query in stable ID order.
    /// The mesh belongs to this terrain revision, independent of the observer.
    pub fn watersheds(&self) -> Result<impl ExactSizeIterator<Item = Watershed> + '_, Invalid> {
        let network = self.surface_network()?;
        Ok((0..CELLS).map(move |i| network.at(i)))
    }

    /// A graph supplies the complete immutable set covering a reach.
    /// Camera selection may change within that set. A different digest
    /// for a participating cell always requires a new map.
    pub fn watershed_revision(&self, cells: &[SurveyCell]) -> Result<String, Invalid> {
        use sha2::{Digest, Sha256};
        let Some(ReliefModel::Mosaic(active)) = self.recipe.relief_model else {
            return Err(Invalid("watershed charts require a terrain mosaic"));
        };
        if cells.len() > 64
            || cells.windows(2).any(|pair| pair[0].index >= pair[1].index)
            || !active.iter().flatten().all(|c| cells.contains(c))
        {
            return Err(Invalid("inconsistent watershed charts"));
        }
        let mut base = self.recipe;
        base.relief_model = None;
        let mut hash = Sha256::new();
        hash.update(base.terrain_id());
        for c in cells {
            hash.update(c.index.to_le_bytes());
            hash.update(c.digest);
        }
        Ok(format!(
            "{:016x}/planet/{}/d8-{N}-mosaic-v1/{:x}",
            self.owner,
            Planet::REVISION,
            hash.finalize()
        ))
    }

    pub fn watershed_map(&self, cells: &[SurveyCell]) -> Result<WatershedMap, Invalid> {
        let revision = self.watershed_revision(cells)?;
        let field = self
            .diffusion
            .as_ref()
            .ok_or(Invalid("missing terrain mosaic"))?;
        let centres: Vec<_> = (0..CELLS).map(center).collect();
        let height = field.drainage_heights(self, cells, &centres, 90.)?;
        drop(centres);
        Ok(WatershedMap {
            revision,
            network: SurfaceRoutes::new(self.recipe.radius_km * 1000., height)?,
        })
    }
}

pub struct WatershedMap {
    revision: String,
    network: SurfaceRoutes,
}
impl WatershedMap {
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn watershed(&self, direction: [f64; 3]) -> Result<Watershed, Invalid> {
        Ok(self.network.at(cell(direction)?))
    }
}

fn cell(direction: [f64; 3]) -> Result<usize, Invalid> {
    let up = V::from_array(direction);
    if !up.is_finite() || (up.length_squared() - 1.).abs() > 1e-8 {
        return Err(Invalid("watershed direction"));
    }
    let (face, x, z) = cube::locate(up);
    let index = |u: f64| ((u * N as f64) as usize).min(N - 1);
    let i = (face * N + index(z)) * N + index(x);
    Ok(i)
}

impl SurfaceRoutes {
    fn new(radius_m: f64, height: Vec<f32>) -> Result<Self, Invalid> {
        let (routes, area) = body(radius_m, &height)?;
        Ok(SurfaceRoutes {
            beds: Default::default(),
            height,
            outlet: routes.outlets(),
            receiver: routes.receiver,
            spill: routes.spill,
            area,
        })
    }
    fn at(&self, i: usize) -> Watershed {
        Watershed {
            width: N,
            cell: i as u32,
            center: center(i).to_array(),
            receiver: u32::try_from(self.receiver[i]).ok(),
            outlet: self.outlet[i],
            height_m: self.height[i],
            spill_m: self.spill[i],
            area_m2: self.area[i],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flood_preserves_saddles_and_counts_each_source_once() {
        let heights = [-1., 1., 5., 2., 3., 4., 2., 7., 0.];
        let line = |i: usize, dx: i32, dz: i32| {
            i.checked_add_signed(dx as isize)
                .filter(|j| dz == 0 && *j < heights.len())
        };
        let result = Routes::flood(&heights, |i| (heights[i] <= 0.).then_some(0.), line).unwrap();
        assert_eq!(result.spill, [0., 1., 5., 5., 5., 5., 5., 7., 0.]);
        assert_eq!(result.outlets(), [0, 0, 0, 0, 0, 0, 0, 8, 8]);
        let mut input = [0., 1., 1., 1., 1., 1., 1., 1., 0.];
        result.accumulate(&mut input);
        assert_eq!(input[0] + input[8], 7.);
        assert!(Routes::flood(&heights, |_| None, line).is_err());
        assert!(Routes::flood(&heights, |i| (i == 0).then_some(0.), |_, _, _| None).is_err());
        assert_eq!(rank(-0.), rank(0.));
    }

    #[test]
    fn surface_is_lazy_and_all_tributaries_reach_their_reported_outlet() {
        let p = Recipe::from_body(7, 5100., 0.61).unwrap();
        let field = Planet::generate(7, Source::local(p).unwrap()).unwrap();
        assert!(field.watershed([0.; 3]).is_err());
        field.observe(V::X.to_array(), 0.).unwrap();
        assert!(field.surface_routes.get().is_none());
        let net = field.surface_network().unwrap();
        let mut changed = 0;
        let mut across = 0;
        let mut branches = vec![0; CELLS];
        let cells = field.watersheds().unwrap();
        assert_eq!(cells.len(), CELLS);
        for (i, w) in cells.enumerate() {
            assert_eq!(w, field.watershed(center(i).to_array()).unwrap());
            assert_eq!(w.cell as usize, i);
            if i % 257 == 0 {
                assert_eq!(
                    w.height_m,
                    field.observe(w.center, 90.).unwrap().height_m as f32
                );
            }
            changed += usize::from(net.receiver[i] != field.survey.1[i]);
            if let Some(down) = w.receiver {
                let j = down as usize;
                assert!(w.height_m > 0. && net.spill[j] <= w.spill_m);
                assert_eq!(net.outlet[j], w.outlet);
                assert!(net.area[j] >= w.area_m2 && w.area_m2 > 0.);
                branches[j] += 1;
                across += usize::from(i / (N * N) != j / (N * N));
            } else {
                assert_eq!(w.outlet, w.cell);
                assert!(w.height_m <= 0.);
            }
        }
        assert!(changed > 0 && across > 0 && branches.iter().any(|&n| n > 1));
    }
}

#[cfg(test)]
impl Terrain {
    pub(crate) fn compare_basins(&self) {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let net = self.surface_network().unwrap();
        let mut child = Command::new("node")
            .arg("tests/outlets.mjs")
            .arg(std::env::var_os("PLANET_STUDIES").expect("PLANET_STUDIES checkout"))
            .arg(N.to_string())
            .arg((self.recipe.radius_km * 1000.).to_string())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        {
            let mut stream = std::io::BufWriter::new(child.stdin.take().unwrap());
            macro_rules! send {
                ($values:expr) => {
                    for v in &$values {
                        stream.write_all(&v.to_le_bytes()).unwrap();
                    }
                };
            }
            send!(net.height);
            send!(net.receiver);
            send!(net.outlet);
            send!(net.spill);
            send!(net.area);
            stream.flush().unwrap();
        }
        assert!(child.wait().unwrap().success());
    }
}

#[test]
#[ignore = "requires PLANET_STUDIES with Planet Lab basins.js"]
fn compare_final_surface() {
    let p = Recipe::from_body(7, 5100., 0.61).unwrap();
    Planet::generate(7, Source::local(p).unwrap())
        .unwrap()
        .compare_basins();
}

#[cfg(test)]
impl WatershedMap {
    pub(crate) fn compare_all(&self, terrain: &Terrain) {
        let expected = terrain.surface_network().unwrap();
        for i in 0..CELLS {
            assert_eq!(self.network.at(i), expected.at(i), "drainage mesh cell {i}");
        }
    }
}

#[test]
fn upstream_change_leaves_local_heights_and_receiver_fixed() {
    use splat_provider::Provider;
    let owner = 5137668740606745166;
    let recipe = Recipe::from_body(owner, 7366.724, 0.12).unwrap();
    let t = Planet::generate(owner, Source::local(recipe).unwrap()).unwrap();
    let network = t.surface_network().unwrap();
    let (donor, local) = (200580, 200194);
    let original = network.at(local);
    // Open an alternative sink upstream, beyond the downstream 3x3 chart.
    // Recompute the whole parent mesh before extracting the local tile.
    let mut diverted = network.height.clone();
    diverted[donor] = -1.;
    for i in 0..9 {
        let k = adjacent(local, i % 3 - 1, i / 3 - 1).unwrap();
        assert_eq!(network.height[k], diverted[k]);
    }
    let revision = SurfaceRoutes::new(recipe.radius_km * 1000., diverted).unwrap();
    let other = revision.at(local);
    assert_eq!(original.receiver, other.receiver);
    assert_eq!(original.outlet, other.outlet);
    assert_eq!(original.height_m, other.height_m);
    assert!(original.area_m2 > other.area_m2);
    eprintln!(
        "cell {local} fixed elevation {:.3} m, outlet {}, area {:.3} -> {:.3} km²",
        original.height_m,
        original.outlet,
        original.area_m2 * 1e-6,
        other.area_m2 * 1e-6
    );
}

#[test]
fn cross_face_crest_survives_moderate_transport_only() {
    // Calibration target, in regional cell widths. The annular escarpment
    // straddles -X/+Y. Measure the peak from heights on both charts.
    // Outside this isolated experiment the enclosing ground is held fixed.
    let radius = 1_737_400.;
    let pole = V::new(-1., 1., 0.).normalize();
    let pitch = PI / (2. * N as f64);
    let range: Vec<_> = (0..CELLS)
        .map(|i| center(i).angle_between(pole) / pitch)
        .collect();
    let fresh: Vec<f32> = range
        .iter()
        .map(|&r| (320. * (1. - ((r - 10.) / 4.).abs()).max(0.) - 5.) as f32)
        .collect();
    let measure = |rock: &[f32]| {
        let mut crest = [0f32; 2];
        for (i, &z) in rock.iter().enumerate() {
            if range[i] <= 16. {
                let chart = i / (N * N) - 1;
                crest[chart] = crest[chart].max(z);
            } else {
                assert_eq!(z, fresh[i]);
            }
        }
        crest
    };
    let mut rock = fresh.clone();
    let initial = measure(&rock);
    let mut moderate = initial;
    for step in 1..=24 {
        let (routes, area) = body(radius, &rock).unwrap();
        let change = transport(&rock, &routes.spill, &routes.receiver, &area, radius);
        for (i, z) in rock.iter_mut().enumerate() {
            if range[i] <= 16. && *z > 0. {
                *z += change[i];
            }
        }
        if step == 4 {
            moderate = measure(&rock);
        }
    }
    let extreme = measure(&rock);
    eprintln!("Rim crest metres by chart, 0, 4, 24 passes {initial:?} {moderate:?} {extreme:?}");
    for i in 0..2 {
        let recognizable = |h: f32| h > 0.5 * initial[i] && h < 0.9 * initial[i];
        assert!(recognizable(moderate[i]));
        assert!(extreme[i] < 0.5 * initial[i]);
    }
}
