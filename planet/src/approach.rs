//! Address predictions by fixed body coordinates. A change of camera within
//! a cell cannot change the conditioning guide or the seed.
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn key(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

// Planet Lab guide.js uses review.js windowFor on the saved site. The
// tangent is the centre of an 8 by 6 window snapped to even page starts.
pub(super) fn guide_centres(radius_km: f64, face: usize, x: f64, z: f64) -> Vec<[f64; 3]> {
    let level = (6. + (6371. / radius_km).log2()).floor().clamp(0., 13.);
    let n = 65536. / 2f64.powi(level as i32);
    // A centre exactly on a snap boundary can round either way in the
    // latitude/longitude round trip through JS. Accept only those windows.
    let centres = |v: f64, half: f64| {
        let t = (v * n - half + 1.) / 2.;
        let snapped = |i: f64| ((2. * i).clamp(0., n - 2. * half) + half) / n;
        let mut values = vec![snapped(t.floor())];
        if (t - t.round()).abs() < 1e-9 {
            values.push(snapped(t.floor() - 1.));
            values.dedup();
        }
        values
    };
    let mut guides = vec![];
    for u in centres(x, 4.) {
        for v in centres(z, 3.) {
            guides.push(cube::direction(face, u, v).to_array());
        }
    }
    guides
}

fn footprint(
    terrain: &str,
    radius: f64,
    n: usize,
    index: usize,
) -> (String, [f64; 2], Vec<[f64; 3]>) {
    let (face, x, z) = (index / (n * n), index % n, index / n % n);
    let centre = |v: usize| (v as f64 + 0.5) / n as f64;
    let up = cube::direction(face, centre(x), centre(z));
    (
        key(&format!("{terrain}/{face}/{n}/{x}/{z}")),
        [up.y.asin().to_degrees(), up.x.atan2(up.z).to_degrees()],
        guide_centres(radius, face, centre(x), centre(z)),
    )
}

pub(super) fn resolution(radius_km: f64) -> usize {
    (radius_km * PI / 96.).ceil() as usize
}

// Keep work bounded by the cells incident on a single vertex. A cube
// corner has three. The nearest edge comes first for useful partial hits.
pub(super) fn incident(face: usize, x: i32, z: i32, dx: f64, dz: f64, n: usize) -> Vec<usize> {
    let (i, j) = (if dx < 0.5 { -1 } else { 1 }, if dz < 0.5 { -1 } else { 1 });
    let (a, b) = (dx.min(1. - dx), dz.min(1. - dz));
    let mut cells = vec![(x, z)];
    let mut edges = [(x + i, z), (x, z + j)];
    if b < a {
        edges.swap(0, 1);
    }
    cells.push(edges[0]);
    // Beyond the overlap of the second axis the other two weights
    // are zero. Don't run two more predictions on an ordinary crossing.
    if a.max(b) <= 0.375 {
        cells.push(edges[1]);
        cells.push((x + i, z + j));
    }
    cells
        .into_iter()
        .filter_map(|(u, v)| cube::neighbor(face, u, v, n))
        .collect()
}

pub(super) const STAGES: [&str; 4] = ["local", "neighbor", "side", "diagonal"];

impl Recipe {
    pub fn approach(&self, owner: u64, site: Option<[f64; 2]>) -> Value {
        let terrain = format!(
            "{owner:016x}/{}/{}/{}",
            Planet::NAME,
            Planet::REVISION,
            self.terrain_id()
        );
        let mut request = json!({"global":key(&terrain), "height":{
            "owner":owner.to_string(),"revision":Planet::REVISION,"terrain":terrain,"recipe":self
        }});
        if let Some([latitude, longitude]) = site.filter(|[lat, lon]| {
            (1.0..=100000.).contains(&self.radius_km) && lat.abs() <= 90. && lon.abs() <= 180.
        }) {
            let longitude = if latitude.abs() == 90. {
                0.
            } else if longitude == 180. {
                -180.
            } else {
                longitude
            };
            let (a, b) = (latitude.to_radians(), longitude.to_radians());
            let up = V::new(a.cos() * b.sin(), a.sin(), a.cos() * b.cos());
            // A 48 km cell fits inside the 92 km model field with room for
            // the window snap and both transition strips.
            let n = resolution(self.radius_km);
            let (face, u, v) = cube::locate(up);
            let cell = |t: f64| ((t * n as f64) as usize).min(n - 1) as i32;
            let (x, z) = (cell(u), cell(v));
            let dx = u * n as f64 - x as f64;
            let dz = v * n as f64 - z as f64;
            for (stage, index) in STAGES.into_iter().zip(incident(face, x, z, dx, dz, n)) {
                let (id, site, guides) = footprint(&terrain, self.radius_km, n, index);
                request[stage] = json!(id);
                request["cells"][stage] = json!(index);
                request[format!("{stage}Guides")] = json!(guides);
                let site_key = match stage {
                    "local" => "site",
                    "neighbor" => "nextSite",
                    _ => &format!("{stage}Site"),
                };
                request[site_key] = json!(site);
            }
        }
        request
    }

    /// Return candidates, finest first. The caller verifies each binding
    /// and can always retain the procedural survey if preparation failed.
    pub fn prepared(self, request: &Value) -> Vec<(&'static str, Recipe)> {
        let Some(cache) = std::env::var_os("SPLATIVERSE_TERRAIN_CACHE") else {
            return vec![];
        };
        let read = |stage: &str| read_index(Path::new(&cache), request[stage].as_str()?);
        let mut candidates = vec![];
        let mut add = |stage, model| {
            candidates.push((
                stage,
                Recipe {
                    relief_model: Some(model),
                    ..self
                },
            ))
        };
        if let Some(local) = read("local") {
            let mut cells = Vec::new();
            for stage in STAGES {
                let Some(index) = request["cells"][stage].as_u64() else {
                    break;
                };
                if let Some(digest) = read(stage) {
                    cells.push(SurveyCell {
                        index: index as u32,
                        digest,
                    });
                }
            }
            // Prefer every ready chart. If one is damaged, try the nearest
            // pair before falling back to a single survey.
            for count in [cells.len(), 2] {
                if count < 2 || count > cells.len() {
                    continue;
                }
                let mut members = [None; 4];
                let mut sorted = cells[..count].to_vec();
                sorted.sort_by_key(|c| c.index);
                for (slot, cell) in members.iter_mut().zip(sorted) {
                    *slot = Some(cell);
                }
                add("joined", ReliefModel::Mosaic(members));
                if count == 2 {
                    break;
                }
            }
            add("local", ReliefModel::Prepared(local));
        }
        if let Some(global) = read("global") {
            add("global", ReliefModel::Prepared(global));
        }
        candidates
    }
}

fn read_index(cache: &Path, name: &str) -> Option<[u8; 32]> {
    if name.len() != 64 || !name.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(cache.join(name))
        .ok()?
        .take(65)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() != 64 || !bytes.iter().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut digest = [0; 32];
    for (i, pair) in bytes.chunks_exact(2).enumerate() {
        digest[i] = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(digest)
}

pub(super) fn prepared(digest: [u8; 32]) -> Result<Diffusion, Invalid> {
    let dir =
        std::env::var_os("SPLATIVERSE_TERRAIN_CACHE").ok_or(Invalid("missing survey cache"))?;
    let name: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    // Hold the eviction barrier only across binding, never inference.
    // The session lease outlives the short-lived Looks process.
    let lease = std::env::var_os("SPLATIVERSE_TERRAIN_LEASE").map(PathBuf::from);
    let _guard = if let Some(path) = &lease {
        let file = std::fs::File::open(path.join("../../.eviction.lock"))
            .map_err(|_| Invalid("terrain eviction barrier"))?;
        file.lock_shared()
            .map_err(|_| Invalid("terrain eviction barrier"))?;
        Some(file)
    } else {
        None
    };
    let field = Diffusion::load(PathBuf::from(dir).join(format!("{name}.survey")))?;
    if field.digest != name {
        return Err(Invalid("prepared survey digest mismatch"));
    }
    if let Some(path) = lease {
        std::fs::File::create(path.join(&name)).map_err(|_| Invalid("terrain lease"))?;
    }
    Ok(field)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_guide_matches_planet_lab() {
        let p = Recipe::from_body(17, 3902.524, 0.66).unwrap();
        let a = p.approach(17, Some([30., -68.]));
        let up: [f64; 3] = serde_json::from_value(a["localGuides"][0].clone()).unwrap();
        assert_eq!(a["localGuides"].as_array().unwrap().len(), 2);
        assert!(a["localGuides"]
            .as_array()
            .unwrap()
            .iter()
            .all(|up| !a["neighborGuides"].as_array().unwrap().contains(up)));
        let expected = [-0.8023781613937412, 0.4995199105594467, 0.3266024266184835];
        assert!(up.iter().zip(expected).all(|(x, y)| (x - y).abs() < 1e-12));
    }

    #[test]
    fn fixed_cells_and_rotated_neighbors() {
        let p = Recipe::from_body(17, 6371., 0.44).unwrap();
        let at = |lat, lon| p.approach(17, Some([lat, lon]));
        let a = at(20., 44.99999);
        let b = at(20., 45.00001);
        assert_eq!(a["neighbor"], b["local"]);
        assert_eq!(a["local"], b["neighbor"]);
        assert_eq!(a["nextSite"], b["site"]);
        assert_eq!(a["neighborGuides"], b["localGuides"]);
        assert_eq!(a["global"], p.approach(17, None)["global"]);
        assert_ne!(a["global"], p.approach(18, None)["global"]);
        assert_eq!(a["local"], at(20., 44.99998)["local"]);
        assert_eq!(at(89., 179.99)["local"], at(89., 179.98)["local"]);
    }

    #[test]
    #[ignore = "requires a warm SPLATIVERSE_TERRAIN_CACHE namespace with both surveys at each site"]
    fn cached_boundary_replay() {
        for (name, owner, radius, sea, site) in [
            ("fir", 10964399009835241353, 3902.524, 0.66, [30., -68.]),
            (
                "wash",
                10964399009835241353,
                3902.524,
                0.66,
                [35.75657858, -68.01558495],
            ),
            (
                "coast",
                5137668740606745166,
                7366.724,
                0.12,
                [-5.6371012, 67.4764364],
            ),
        ] {
            let recipe = Recipe::from_body(owner, radius, sea).unwrap();
            let request = recipe.approach(owner, Some(site));
            let direction = |key: &str| {
                let [lat, lon] = serde_json::from_value::<[f64; 2]>(request[key].clone())
                    .unwrap()
                    .map(f64::to_radians);
                V::new(lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos())
            };
            let at = |v: V| {
                recipe.approach(
                    owner,
                    Some([v.y.asin().to_degrees(), v.x.atan2(v.z).to_degrees()]),
                )
            };
            let (mut left, mut right) = (direction("site"), direction("nextSite"));
            let across = (right - left).normalize();
            for _ in 0..24 {
                let mid = (left + right).normalize();
                if at(mid)["local"] == request["local"] {
                    left = mid;
                } else {
                    right = mid;
                }
            }
            let (a, b) = (recipe.prepared(&at(left)), recipe.prepared(&at(right)));
            assert!(matches!(a[0].1.relief_model, Some(ReliefModel::Mosaic(_))));
            assert_eq!(a[0].1, b[0].1);
            let local_a = a.iter().find(|x| x.0 == "local").unwrap().1;
            let local_b = b.iter().find(|x| x.0 == "local").unwrap().1;
            assert_ne!(local_a, local_b);
            let center = (left + right).normalize();
            let along = center.cross(across).normalize();
            let sample = |p| {
                let field = Planet::generate(owner, Source::local(p).unwrap()).unwrap();
                let mut result = vec![];
                for i in -200..=200 {
                    for j in -1..=1 {
                        let offset = along * (i as f64 * 90.) + across * (j as f64);
                        let up = (center + offset / (radius * 1000.)).normalize().to_array();
                        let h = [0., 15., 90.].map(|m| field.observe(up, m).unwrap().height_m);
                        assert!(h
                            .iter()
                            .all(|x| x.is_finite() && (*x <= 0.) == (h[2] <= 0.)));
                        result.push(h);
                    }
                }
                result
            };
            let first = sample(local_a);
            let second = sample(local_b);
            let mut max_delta = 0f64;
            let mut changed = 0;
            for (x, y) in first.iter().zip(&second).skip(1).step_by(3) {
                max_delta = max_delta.max((x[2] - y[2]).abs());
                changed += usize::from((x[2] <= 0.) != (y[2] <= 0.));
            }
            let joined = sample(a[0].1);
            assert_eq!(joined, sample(b[0].1));
            let step = joined
                .chunks_exact(3)
                .map(|h| (h[0][2] - h[2][2]).abs())
                .fold(0f64, f64::max);
            eprintln!("{name}: original max delta {max_delta:.3} m, wet disagreements {changed}/401, replay exact, max joined 2 m step {step:.3} m");
        }
    }
    #[test]
    #[ignore = "requires five warm 704/p2 surveys around the +X +Y +Z corner"]
    fn cached_corner_replay() {
        check_corner(0, false);
    }

    #[test]
    #[ignore = "requires PLANET_STUDIES and five warm 704/p2 land surveys around the -X +Y -Z corner"]
    fn cached_land_outlets() {
        check_corner(1, true);
    }

    fn check_corner(face: usize, land: bool) {
        let owner = 10964399009835241353;
        let recipe = Recipe::from_body(owner, 3902.524, 0.66).unwrap();
        let n = resolution(recipe.radius_km);
        let dir = |x: f64, z: f64| cube::direction(face, x / n as f64, z / n as f64);
        let select = |up: V| {
            let site = [up.y.asin().to_degrees(), up.x.atan2(up.z).to_degrees()];
            recipe.prepared(&recipe.approach(owner, Some(site)))[0].1
        };
        let group = |p: Recipe| {
            let Some(ReliefModel::Mosaic(cells)) = p.relief_model else {
                panic!("missing warm fields")
            };
            cells.into_iter().flatten().collect::<Vec<_>>()
        };
        let corner = select(dir(0., 0.));
        let edge = select(dir(0.5, 0.));
        let four = select(dir(1., 0.));
        assert_eq!([corner, edge, four].map(|p| group(p).len()), [3, 2, 4]);
        // Independent reference holds both ends and the middle of this
        // rotated edge resident at once, ignoring the approach selection.
        let mut all = group(corner);
        all.extend(group(four));
        all.sort_by_key(|c| c.index);
        all.dedup_by_key(|c| c.index);
        assert_eq!(all.len(), 5);
        let reference = Planet::generate(
            owner,
            Source {
                recipe: corner,
                relief: None,
                diffusion: Some(Arc::new(Diffusion::mosaic(recipe.radius_km, &all).unwrap())),
            },
        )
        .unwrap();
        if land {
            reference.compare_basins();
        }
        let mut covered = [[false; 9]; 129];
        let mut checks = 0;
        let mut seam = false;
        let mut revision = None;
        let mut profiles = None;
        for p in [corner, edge, four, edge, corner] {
            let field = Planet::generate(owner, Source::local(p).unwrap()).unwrap();
            let map = field.watershed_map(&all).unwrap();
            if let Some(ref id) = revision {
                assert_eq!(map.revision(), id);
            }
            revision = Some(map.revision().to_owned());
            map.compare_all(&reference);
            if land {
                // The first eight potential links from the upstream side of
                // the rotated edge reach the event lake in the graph test.
                let mut up = drainage::center(73728).to_array();
                let mut sections = Vec::new();
                for _ in 0..8 {
                    let bed = field.channel(up, Some((&map, &all))).unwrap().unwrap();
                    assert_eq!(bed.directions[0], up);
                    assert_eq!(bed.bed_m[0], map.watershed(up).unwrap().height_m);
                    up = *bed.directions.last().unwrap();
                    assert_eq!(
                        *bed.bed_m.last().unwrap(),
                        map.watershed(up).unwrap().height_m
                    );
                    sections.push(bed);
                }
                if let Some(previous) = &profiles {
                    assert!(previous == &sections, "channel moved with the camera");
                }
                profiles = Some(sections);
            }
            for i in 0..=128 {
                for j in -4..=4 {
                    let up = dir(i as f64 / 128., j as f64 / 128.);
                    if select(up) != p {
                        continue;
                    }
                    covered[i][(j + 4) as usize] = true;
                    let w = map.watershed(up.to_array()).unwrap();
                    assert_eq!(w, reference.watershed(up.to_array()).unwrap());
                    assert_eq!(w.height_m > 0., land);
                    let owner_face = |i: u32| i / (w.width * w.width) as u32;
                    seam |= w
                        .receiver
                        .is_some_and(|down| owner_face(w.cell) != owner_face(down));
                    // Compare the centre, slopes and steepest descent over
                    // a shared 90 m eight-neighbour stencil.
                    let east = up.cross(V::Y).normalize();
                    let north = east.cross(up);
                    for width in [0., 15., 90.] {
                        let mut expected = [0.; 9];
                        let mut actual = [0.; 9];
                        for k in 0..9 {
                            let d = east * ((k % 3) as f64 - 1.) + north * ((k / 3) as f64 - 1.);
                            let v = (up + d * (0.09 / recipe.radius_km)).normalize();
                            expected[k] = reference.observe(v.to_array(), width).unwrap().height_m;
                            actual[k] = field.observe(v.to_array(), width).unwrap().height_m;
                        }
                        assert_eq!(expected, actual, "at {i}/{j} footprint {width}");
                        checks += 1;
                    }
                }
            }
        }
        assert!(covered.iter().flatten().all(|v| *v));
        assert_eq!(seam, land);
        let mut reversed = all.clone();
        reversed.reverse();
        assert!(reference.watershed_map(&reversed).is_err());
        assert!(reference.watershed_map(&all[1..]).is_err());
        eprintln!(
            "{checks} matched nine-sample stencils, 5 exact drainage meshes, {}",
            revision.unwrap()
        );
    }
}
