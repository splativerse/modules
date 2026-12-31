//! Illustrative geometry in metres. Y is up, X east and -Z north.
//! These are open, thin surfaces for inspection, without wind or LOD.

use super::{Growth, Stream, Vector};
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

const MATERIALS: &str = "newmtl stalk
Kd 0.108 0.25 0.026
newmtl blade
Kd 0.175 0.335 0.035
newmtl lime
Kd 0.31 0.405 0.052
newmtl straw
Kd 0.48 0.37 0.102
newmtl ivory
Kd 0.99 0.965 0.875
newmtl porcelain
Kd 0.95 0.96 0.985
newmtl pollen
Kd 1 0.57 0.013
newmtl amber
Kd 0.79 0.28 0.005
";

#[derive(Default)]
struct Obj {
    text: String,
    count: usize,
    faces: usize,
    start: usize,
    pieces: Vec<(usize, usize)>,
}

/// OBJ and material library plus contiguous (first triangle, count)
/// ranges. Each range represents one organ or bundle in one material.
pub type GroupedMesh = ((String, String), Vec<(usize, usize)>);

impl Obj {
    fn boundary(&mut self) {
        if self.faces > self.start {
            self.pieces.push((self.start, self.faces - self.start));
            self.start = self.faces;
        }
    }

    fn finish(mut self) -> GroupedMesh {
        self.boundary();
        ((self.text, MATERIALS.to_owned()), self.pieces)
    }

    fn material(&mut self, name: &str) {
        self.boundary();
        writeln!(self.text, "usemtl {name}").unwrap();
    }

    fn vertex(&mut self, [x, y, z]: Vector) -> usize {
        self.count += 1;
        writeln!(self.text, "v {x} {y} {z}").unwrap();
        self.count
    }

    // Sweep a section along a path. Share vertices between adjacent facets.
    fn grid(&mut self, rows: usize, cols: usize, point: impl Fn(f64, f64) -> Vector) {
        for row in 0..=rows {
            for col in 0..=cols {
                let d = self.vertex(point(row as f64 / rows as f64, col as f64 / cols as f64));
                if row > 0 && col > 0 {
                    let (a, b, c) = (d - cols - 2, d - cols - 1, d - 1);
                    self.faces += 2;
                    writeln!(self.text, "f {a} {c} {d}\nf {a} {d} {b}").unwrap();
                }
            }
        }
    }

    fn dome(&mut self, centre: Vector, radius: f64, rise: f64, sides: usize) {
        let top = self.vertex(offset(centre, 0., 0., rise, 0.));
        for i in 0..=sides {
            let n = self.vertex(offset(
                centre,
                TAU * i as f64 / sides as f64,
                radius,
                0.,
                0.,
            ));
            if i > 0 {
                self.faces += 1;
                writeln!(self.text, "f {top} {} {n}", n - 1).unwrap();
            }
        }
    }
}

fn offset([x, y, z]: Vector, angle: f64, length: f64, height: f64, lateral: f64) -> Vector {
    let (s, c) = angle.sin_cos();
    [
        x + c * length - s * lateral,
        y + height,
        z - s * length - c * lateral,
    ]
}

fn daisy(obj: &mut Obj, g: &Growth, rng: &mut Stream, phase: f64) {
    let [east, north, h] = g.flower_tip_m;
    let tip = [east, h, -north];
    let r = g.bloom_size_m;
    let stem = |t: f64| {
        if t == 1. {
            return tip;
        }
        offset(
            [east * t * t, h * t, -north * t * t],
            phase,
            0.033 * h * (TAU * t).sin(),
            0.,
            0.,
        )
    };
    obj.material("stalk");
    obj.dome([0.; 3], 0.0022, 0., 8);
    obj.grid(16, 8, |t, u| {
        offset(stem(t), -u * TAU, 0.0022 - 0.001 * t, 0., 0.)
    });
    obj.dome(tip, 0.0012, 0., 8);

    for i in 0..8 {
        let t = 0.11 + i as f64 * 0.099;
        let length = h * (0.12 + 0.08 * rng.draw()) * (1. - 0.55 * t);
        let a = phase + i as f64 * 2.39996323;
        obj.material(if i % 2 == 0 { "blade" } else { "stalk" });
        obj.grid(7, 4, |s, u| {
            let w = (2. * u - 1.) * (0.01 + (PI * s).sin()) * length * 0.103;
            offset(
                stem(t),
                a + 0.18 * s,
                length * s,
                length * s * (1.08 - 0.93 * s) + w.abs() * 0.38,
                w,
            )
        });
    }

    // A fluted, cupped corolla with slightly uneven tips.
    for i in 0..19 {
        let a = phase + TAU * (i as f64 + 0.1 * rng.draw()) / 19.;
        let length = r * (0.83 + 0.17 * rng.draw());
        let lift = 0.23 * rng.draw() - 0.17;
        obj.material(if i % 2 == 0 { "ivory" } else { "porcelain" });
        obj.grid(6, 4, |t, u| {
            let side = 2. * u - 1.;
            let width = r * (0.025 + 0.108 * (PI * t.powf(1.55)).sin().sqrt());
            let rise = r * (0.092 * (PI * t).sin() + lift * t * t + 0.032 * side * side * t);
            offset(tip, a, r * 0.11 + length * t, rise, side * width)
        });
    }
    obj.material("amber");
    obj.dome(tip, 0.31 * r, 0.17 * r, 24);
    obj.material("pollen");
    for i in 0..42 {
        let d = (i as f64 / 42.).sqrt();
        let centre = offset(
            tip,
            phase + i as f64 * 2.39996323,
            r * 0.266 * d,
            r * 0.16 * (1. - d * 0.85),
            0.,
        );
        obj.dome(centre, 0.044 * r, 0.064 * r, 5);
    }
}

fn tuft(obj: &mut Obj, g: &Growth, rng: &mut Stream, phase: f64) {
    for i in 0..g.tuft_shoots {
        let angle = phase + i as f64 * 2.39996323;
        let h = g.tuft_height_m * if i == 0 { 1. } else { 0.56 + 0.44 * rng.draw() };
        let reach = h * (0.07 + 0.21 * rng.draw());
        let twist = 1.6 * rng.draw() - 0.8;
        let width = 0.003 + 0.003 * rng.draw();
        let root = if i == 0 {
            0.
        } else {
            g.tuft_radius_m * rng.draw()
        };
        let axis = |t: f64| offset([0.; 3], angle, root + reach * t * t, h * t, 0.);
        obj.material(["blade", "stalk", "lime", "blade", "straw"][rng.next() as usize % 5]);
        // Folded, tapered blade and a drooping flag leaf on the same axis.
        for branch in [false, true] {
            obj.grid(9, 2, |t, u| {
                let w = (2. * u - 1.) * width * (1. - 0.997 * t * t);
                let p = if branch {
                    offset(
                        axis(0.45),
                        angle + 1.65,
                        h * 0.19 * t,
                        h * t * (0.60 - 0.51 * t),
                        0.,
                    )
                } else {
                    axis(t)
                };
                offset(
                    p,
                    angle + twist * t + if branch { 1.65 } else { 0. },
                    -0.42 * w.abs(),
                    0.,
                    w,
                )
            });
        }
    }
}

/// Return OBJ and MTL text. The caller supplies the OBJ's mtllib path.
/// The placement ID varies the geometry around the shared growth envelope.
pub fn wavefront(seed: u64, growth: &Growth, flower: bool) -> (String, String) {
    wavefront_pieces(seed, growth, flower).0
}

pub fn wavefront_pieces(seed: u64, growth: &Growth, flower: bool) -> GroupedMesh {
    let mut rng = Stream(seed as u32 ^ ((seed >> 32) as u32).wrapping_mul(0x9e3779b9));
    let phase = rng.draw() * TAU;
    let mut obj = Obj::default();
    if flower {
        daisy(&mut obj, growth, &mut rng, phase);
    } else {
        tuft(&mut obj, growth, &mut rng, phase);
    }
    obj.finish()
}

/// Low tessellation of the provider's shoot paths, blade curves and seed heads.
/// Each blade tapers to a single vertex at both ends.
pub fn ribbons(organs: &super::organ::Organs) -> (String, String) {
    ribbons_pieces(organs).0
}

pub fn ribbons_pieces(organs: &super::organ::Organs) -> GroupedMesh {
    let mut obj = Obj::default();
    obj.material("stalk");
    for (i, path) in organs.shoots.iter().enumerate() {
        obj.boundary();
        let (s, c) = (i as f64 * 2.4).sin_cos();
        obj.grid(3, 1, |t, u| {
            let [x, y, z] = path[(18. * t).round() as usize];
            let w = (u - 0.5) * 0.003;
            [x + c * w, y, z + s * w]
        });
    }
    for blade in &organs.blades {
        obj.material(if blade.brightness > 1. {
            "lime"
        } else {
            "blade"
        });
        let a = obj.vertex(blade.point(0., 0.));
        let b = obj.vertex(blade.point(0.32, -1.));
        let c = obj.vertex(blade.point(0.32, 1.));
        let d = obj.vertex(blade.point(0.68, -1.));
        let e = obj.vertex(blade.point(0.68, 1.));
        let f = obj.vertex(blade.point(1., 0.));
        obj.faces += 4;
        writeln!(
            obj.text,
            "f {a} {b} {c}\nf {b} {d} {c}\nf {d} {e} {c}\nf {d} {f} {e}"
        )
        .unwrap();
    }
    obj.material("straw");
    for h in &organs.heads {
        obj.boundary();
        let origin = organs.shoots[h.parent][18];
        obj.grid(3, 1, |t, u| {
            let p = std::array::from_fn(|i| origin[i] + t * h.size * h.dir[i]);
            let w = (u - 0.5) * h.size * (0.012 + 0.055 * (t * PI).sin());
            offset(p, h.turn, 0., 0., w)
        });
    }
    obj.finish()
}

/// Regional sward silhouette, shared by many placements. Sample the same
/// shoots as the close model. Wider strips represent bundles of blades.
/// Root skirts overlap the ground when the local tangent plane tilts.
pub fn stand(seed: u64, organs: &super::organ::Organs, dense: bool) -> (String, String) {
    stand_pieces(seed, organs, dense).0
}

pub fn stand_pieces(seed: u64, organs: &super::organ::Organs, dense: bool) -> GroupedMesh {
    let mut rng = Stream(seed as u32 ^ (seed >> 32) as u32);
    let mut obj = Obj::default();
    let (count, radius) = if dense { (108, 4.45) } else { (58, 3.7) };
    for i in 0..count {
        let angle = i as f64 * 2.399963 + rng.draw() * 0.29;
        let r = radius * ((i as f64 + rng.draw()) / count as f64).sqrt();
        let root = offset([0.; 3], angle, r, -0.06, 0.);
        let turn = rng.draw() * TAU;
        let scale = 0.77 + 0.35 * rng.draw();
        let local = |[x, y, z]: Vector| offset(root, turn, x * scale, y * scale, -z * scale);
        // Keep one tapered face for each bundle. At this scale a conventional
        // blade mesh spends most of its vertices on subpixel curvature.
        obj.material(if i % 3 == 0 { "lime" } else { "blade" });
        let mut bundle = |from: Vector, to: Vector, yaw: f64, half: f64| {
            let a = obj.vertex(offset(from, yaw, 0., 0., -half));
            let b = obj.vertex(offset(from, yaw, 0., 0., half));
            let c = obj.vertex(to);
            obj.faces += 1;
            writeln!(obj.text, "f {a} {b} {c}").unwrap();
        };
        for j in 0..9 {
            let Some(b) = organs
                .blades
                .get((rng.draw() * organs.blades.len() as f64) as usize)
            else {
                break;
            };
            bundle(
                root,
                local(b.point(1., 0.)),
                turn + j as f64 * 2.4,
                0.021 + rng.draw() * 0.021,
            );
        }
        if let Some(h) = organs.heads.get(i % organs.heads.len().max(1)) {
            let p = organs.shoots[h.parent][18];
            let tip = local(std::array::from_fn(|k| p[k] + h.size * h.dir[k]));
            obj.material("straw");
            obj.grid(1, 1, |t, u| {
                offset(
                    if t == 0. { root } else { tip },
                    turn,
                    0.,
                    0.,
                    (u - 0.5) * 0.012,
                )
            });
        }
    }
    obj.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stand_is_repeatable_and_bounded_for_clearance() {
        use crate::grass::{seed_grass, Grass};
        let (_, organs) = seed_grass(42, 0.85, 1., Grass::Perennial).unwrap();
        for dense in [false, true] {
            let (mesh, materials) = stand(42, &organs, dense);
            assert_eq!(mesh, stand(42, &organs, dense).0);
            let mut faces = 0;
            for line in mesh.lines() {
                if let Some(name) = line.strip_prefix("usemtl ") {
                    assert!(materials.contains(&format!("newmtl {name}")));
                } else if let Some(v) = line.strip_prefix("v ") {
                    let p: Vec<f64> = v.split_whitespace().map(|n| n.parse().unwrap()).collect();
                    assert!(p[0].hypot(p[2]) < 6. && p[1].is_finite());
                } else if line.starts_with("f ") {
                    faces += 1;
                }
            }
            assert!((500..=1200).contains(&faces));
        }
    }

    #[test]
    fn mesh_matches_envelope_and_has_valid_faces() {
        let g = super::super::grow(1729, 0.5);
        for flower in [true, false] {
            let (obj, _) = wavefront(34, &g, flower);
            let mut vertices: Vec<Vector> = vec![];
            let mut triangles = 0;
            for line in obj.lines() {
                let mut words = line.split_whitespace();
                match words.next().unwrap() {
                    "v" => vertices.push(std::array::from_fn(|_| {
                        words.next().unwrap().parse().unwrap()
                    })),
                    "f" => {
                        let [a, b, c]: [Vector; 3] = std::array::from_fn(|_| {
                            vertices[words.next().unwrap().parse::<usize>().unwrap() - 1]
                        });
                        let delta = |v: Vector| std::array::from_fn(|i| v[i] - a[i]);
                        let normal = super::super::cross(delta(b), delta(c));
                        assert!(normal.iter().map(|x| x * x).sum::<f64>() > 1e-26);
                        triangles += 1;
                    }
                    "usemtl" => (),
                    _ => panic!(),
                }
            }
            assert!((1..=2000).contains(&triangles));
            let [x, y, h] = g.flower_tip_m;
            if flower {
                assert!(vertices.contains(&[x, h, -y]));
            } else {
                assert_eq!(
                    vertices.iter().map(|p| p[1]).fold(0., f64::max),
                    g.tuft_height_m
                );
            }
        }
    }
}
