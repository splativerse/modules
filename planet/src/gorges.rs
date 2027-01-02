//! Carve only reaches supported by the planet-wide drainage survey.
use super::*;
use drainage::{center, Drainage};
use std::collections::HashMap;
struct Piece {
    a: V,
    ab: V,
    radius: f64,
    width: f64,
    depth: f64,
    start: f64,
    end: f64,
}
pub struct Gorges {
    noise: Noise,
    radius: f64,
    pitch: f64,
    pieces: Vec<Piece>,
    bins: HashMap<[i32; 3], Vec<usize>>,
}
fn cell(p: V) -> [i32; 3] {
    p.to_array().map(|x| ((x + 1.) * 32.).floor() as i32)
}
impl Gorges {
    pub fn new(graph: &Drainage, p: Recipe) -> Self {
        let seed = p.land_seed ^ p.feature_seed;
        let radius = p.radius_km * 1000.;
        let n = graph.rock.len();
        let pitch = radius * (4. * PI / n as f64).sqrt();
        let mut g = Self {
            radius,
            pitch,
            noise: Noise::new(seed ^ 0x313ff),
            pieces: vec![],
            bins: HashMap::new(),
        };
        if p.gorge_pct == 0 {
            return g;
        }
        let mut candidates = Vec::new();
        let mut trunk = vec![None::<usize>; n];
        for (i, &j) in graph.receiver.iter().enumerate() {
            if j < 0 {
                continue;
            }
            let j = j as usize;
            let area = graph.area[i];
            if trunk[j].is_none_or(|k| area > graph.area[k]) {
                trunk[j] = Some(i);
            }
            let drop = graph.rock[i] as f64 - graph.rock[j] as f64;
            if graph.rock[j] >= 350. && drop >= 130. && area >= 4. * pitch * pitch {
                candidates.push((i, drop * (1. + area / (pitch * pitch)).ln()));
            }
        }
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut occupied = vec![false; n];
        let mut reaches = 0;
        for (i, _) in candidates {
            if reaches == 64 {
                break;
            }
            if occupied[i] {
                continue;
            }
            let mut first = i;
            for _ in 0..3 {
                let Some(k) = trunk[first] else {
                    break;
                };
                if occupied[k] {
                    break;
                }
                first = k;
            }
            let chain: Vec<_> =
                std::iter::successors(Some(first), |&j| usize::try_from(graph.receiver[j]).ok())
                    .take(11)
                    .take_while(|&j| !occupied[j] && graph.rock[j] > 190.)
                    .collect();
            if chain.len() < 4 || !chain.contains(&i) {
                continue;
            }
            reaches += 1;
            for &k in &chain {
                occupied[k] = true;
            }
            let mut rng = Random(seed ^ (i as u32).wrapping_mul(0x40919));
            let width = pitch * (0.08 + 0.12 * rng.next());
            let depth = (width * 0.44).min(p.peak_km * (170. + 230. * rng.next()))
                * p.gorge_pct as f64
                / 100.;
            let path: Vec<_> = chain.into_iter().map(center).collect();
            let mut curve = Vec::new();
            for j in 0..path.len() - 1 {
                let a = path[j.saturating_sub(1)];
                let b = path[j];
                let c = path[j + 1];
                let e = path[(j + 2).min(path.len() - 1)];
                for k in 0..5 {
                    let t = k as f64 / 5.;
                    curve.push(
                        (b + (c - b) * smooth(t)
                            + 0.5 * t * (1. - t) * ((1. - t) * (c - a) - t * (e - b)))
                            .normalize(),
                    );
                }
            }
            curve.push(*path.last().unwrap());
            for (k, pair) in curve.windows(2).enumerate() {
                let a = pair[0];
                let ab = pair[1] - a;
                let r = ab.length() + 1.6 * width / radius;
                let min = cell(a - V::splat(r));
                let max = cell(a + V::splat(r));
                for x in min[0]..=max[0] {
                    for y in min[1]..=max[1] {
                        for z in min[2]..=max[2] {
                            g.bins.entry([x, y, z]).or_default().push(g.pieces.len());
                        }
                    }
                }
                g.pieces.push(Piece {
                    a,
                    ab,
                    radius: r,
                    width,
                    depth,
                    start: k as f64,
                    end: (curve.len() - 1) as f64,
                });
            }
        }
        g
    }
    /// Incision and signed loose deposit from the same winning reach.
    pub fn incision(&self, up: V, h: f64) -> (f64, f64) {
        if h <= 0. {
            return (0., 0.);
        }
        let Some(ids) = self.bins.get(&cell(up)) else {
            return (0., 0.);
        };
        let [x, y, z] = (up * (self.radius / self.pitch)).to_array();
        let offset = |k: f64| {
            0.38 * self.noise.at(3. * x + k * 37., 3. * y, 3. * z)
                + 0.11 * self.noise.at(11. * y, 11. * x + k * 13., 11. * z)
        };
        let bend = V::new(offset(0.), offset(1.), offset(2.));
        let grain = self.noise.at(x * 28., y * 28., z * 28.);
        let mut cut: f64 = 0.;
        let mut loose = 0.;
        for &id in ids {
            let p = &self.pieces[id];
            let delta = up - p.a;
            if delta.length_squared() > p.radius * p.radius {
                continue;
            }
            let q = delta + bend * p.width / self.radius;
            let t = sat(q.dot(p.ab) / p.ab.length_squared());
            let d = (q - p.ab * t).length() * self.radius / p.width * (1. + 0.12 * grain);
            let s = p.start + t;
            let fade = smooth(s.min(p.end - s) / 6.);
            let shape = 0.69 * smooth((1. - d) / 0.78) + 0.31 * smooth((0.25 - d) / 0.19);
            let depth = (0.88 * h).min(p.depth) * fade * shape;
            if depth > cut {
                cut = depth;
                loose = cut * (0.38 * bell(d / 0.15) - 0.18);
            }
        }
        (cut, loose)
    }
}
