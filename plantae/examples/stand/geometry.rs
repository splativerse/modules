use super::{Plant, Stand};
use glam::{Quat, Vec3};
use plantae::organ::Blade;
use std::f32::consts::TAU;

fn v(a: [f64; 3]) -> Vec3 {
    Vec3::from(a.map(|f| f as f32))
}

fn linear(rgb: u32) -> Vec3 {
    let channel = |n: u32| {
        let c = ((rgb >> n) & 255) as f32 / 255.;
        if c < 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(channel(16), channel(8), channel(0))
}

pub fn green(water: f64) -> Vec3 {
    let height = (1.1_f32.log10() + 1.6) / 3.6;
    linear(0x53812c)
        .lerp(linear(0x185744), 0.6)
        .lerp(linear(0x879c76), (1. - height) * 0.35)
        .lerp(linear(0xbd8435), (1. - water as f32).powi(3) * 0.68)
}
fn pigment(blade: &Blade, green: Vec3) -> Vec3 {
    (green * blade.brightness as f32).lerp(linear(0xb7d934), blade.tint as f32)
}

// Same fields as the upright BLADE Record in Studies vulkan/emit.glsl,
// before applying the instance pose. One record per founder blade.
pub fn record(b: &Blade, green: Vec3) -> [[f32; 4]; 4] {
    [
        v(b.origin).extend(b.len as f32).to_array(),
        v(b.dir).extend(b.half as f32).to_array(),
        v(b.side).extend(b.bend as f32).to_array(),
        pigment(b, green).extend(b.twist as f32).to_array(),
    ]
}

#[derive(Default)]
pub struct Mesh {
    pub points: Vec<Vec3>,
    pub colors: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}
pub struct Batch {
    pub mesh: Mesh,
    pub poses: Vec<(Vec3, Quat)>,
}

pub fn model(s: &Stand) -> Vec<Batch> {
    let mut batches = vec![];
    for (i, p) in s.plants.iter().enumerate() {
        batches.push(Batch {
            mesh: plant(
                p,
                if i == 0 {
                    Detail::Focal
                } else {
                    Detail::Neighbor
                },
            ),
            poses: vec![(Vec3::new(p.x as f32, 0., p.z as f32), Quat::IDENTITY)],
        });
        let poses: Vec<_> = s
            .repeats
            .iter()
            .filter(|r| r.source == i)
            .map(|r| {
                (
                    Vec3::new(r.x as f32, 0., r.z as f32),
                    Quat::from_rotation_y(r.turn as f32),
                )
            })
            .collect();
        if !poses.is_empty() {
            batches.push(Batch {
                mesh: plant(p, Detail::Repeat),
                poses,
            });
        }
    }
    batches
}

fn basis(d: Vec3) -> Vec3 {
    d.cross(if d.y.abs() > 0.91 { Vec3::X } else { Vec3::Y })
        .normalize()
}

impl Mesh {
    fn vertex(&mut self, p: Vec3, c: Vec3) -> u32 {
        let i = self.points.len() as u32;
        self.points.push(p);
        self.colors.push(c);
        i
    }
    // Stitch two rings. A single vertex is the pole of the profile.
    fn ring(
        &mut self,
        prev: &mut Option<(u32, u32)>,
        center: Vec3,
        axis: Vec3,
        radius: f32,
        sides: u32,
        color: Vec3,
    ) {
        let n = if radius == 0. { 1 } else { sides };
        let first = self.points.len() as u32;
        let side = basis(axis);
        for i in 0..n {
            let radial = Quat::from_axis_angle(axis, TAU * i as f32 / n as f32) * side;
            self.vertex(center + radius * radial, color);
        }
        if let Some((base, m)) = *prev {
            for i in 0..sides {
                let a = base + i % m;
                let b = base + (i + 1) % m;
                let c = first + i % n;
                let d = first + (i + 1) % n;
                if m > 1 {
                    self.triangles.push([a, b, c]);
                }
                if n > 1 {
                    self.triangles.push([c, b, d]);
                }
            }
        }
        *prev = Some((first, n));
    }
    fn blade(&mut self, b: &Blade, color: Vec3, repeat: bool) {
        let (steps, columns) = if repeat { (3, 2) } else { (6, 3) };
        let base = self.vertex(v(b.origin), color * 0.53);
        for j in 1..steps {
            let t = j as f64 / steps as f64;
            let row = self.points.len() as u32;
            for k in 0..columns {
                let u = 2. * k as f64 / (columns - 1) as f64 - 1.;
                self.vertex(
                    v(b.point(t, u)),
                    color * (0.67 + 0.53 * t as f32 + if u == 0. { 0.22 } else { 0. }),
                );
            }
            for i in row..row + columns - 1 {
                if j == 1 {
                    self.triangles.push([base, i + 1, i]);
                } else {
                    self.triangles.extend([
                        [i - columns, i - columns + 1, i],
                        [i, i - columns + 1, i + 1],
                    ]);
                }
            }
        }
        let tip = self.vertex(v(b.point(1., 0.)), color * 1.34);
        for i in tip - columns..tip - 1 {
            self.triangles.push([i, i + 1, tip]);
        }
    }
}

enum Detail {
    Focal,
    Neighbor,
    Repeat,
}

fn plant(p: &Plant, detail: Detail) -> Mesh {
    let reduced = !matches!(detail, Detail::Focal);
    let mut mesh = Mesh::default();
    let green = green(p.water);
    for b in &p.organs.blades {
        mesh.blade(b, pigment(b, green), reduced);
    }
    for shoot in &p.organs.shoots {
        let mut prev = None;
        let mut side = Vec3::X;
        let length = 18. * v(shoot[1]).length();
        for i in 0usize..=18 {
            if matches!(detail, Detail::Repeat) && i % 4 != 0 && i != 18 {
                continue;
            }
            let axis = (v(shoot[(i + 1).min(18)]) - v(shoot[i.saturating_sub(1)])).normalize();
            let t = i as f32 / 18.;
            let r = length
                * 0.0028
                * (0.07 + 0.93 * (1. - t).powf(0.79))
                * if i == 1 { 1.09 } else { 1. };
            // Transport the cross-section along the stem. Recreating a
            // basis at each node can flip an entire strip of faces.
            if side.dot(axis).abs() > 0.999 {
                side = basis(axis);
            }
            side = (side - axis * side.dot(axis)).normalize();
            let sides = if reduced { 4 } else { 12 };
            let first = mesh.points.len() as u32;
            for k in 0..sides {
                let radial = Quat::from_axis_angle(axis, TAU * k as f32 / sides as f32) * side;
                mesh.vertex(
                    v(shoot[i]) + radial * r,
                    green * (0.55 + 0.53 * i as f32 / 19. + 0.08 * (k % 2) as f32),
                );
                let a = first + k;
                let b = first + (k + 1) % sides;
                if let Some(start) = prev {
                    let old = start + k;
                    let next = start + (k + 1) % sides;
                    mesh.triangles.extend([[old, next, a], [a, next, b]]);
                }
                if !reduced && k > 0 && k + 1 < sides {
                    if i == 0 {
                        mesh.triangles.push([first, b, a]);
                    }
                    if i == 18 {
                        mesh.triangles.push([first, a, b]);
                    }
                }
            }
            prev = Some(first);
        }
    }
    for h in &p.organs.heads {
        let mut prev = None;
        let o = v(p.organs.shoots[h.parent][18]);
        let d = v(h.dir);
        let s = h.size as f32;
        let turn = h.turn as f32;
        let straw = linear(0xcba151).lerp(linear(0xffe6a0), 0.4 + 0.35 * turn.cos());
        for (t, r, light) in [(0., 0.006, 0.52), (0.52, 0.005, 0.86), (1., 0., 1.2)] {
            mesh.ring(&mut prev, o + d * s * t, d, r * s, 4, straw * light);
        }
        let (count, sides, width) = if reduced {
            (9, 3, 0.019)
        } else {
            (18, 4, 0.014)
        };
        for i in 0..count {
            let mut prev = None;
            let t = i as f32 / count as f32;
            let radial = Quat::from_axis_angle(d, turn + 2.75 * i as f32) * basis(d);
            let a = (d + radial * (0.39 - 0.28 * t)).normalize();
            let base = o + d * s * (0.48 + 0.5 * t);
            let len = s * (0.135 - 0.06 * t);
            let w = width * s * (1. - 0.5 * t);
            for (j, r, light) in [
                (0., 0., 0.58),
                (0.45, 1., 1.02),
                (1., 0.15, 1.28),
                (1.65, 0., 1.44),
            ] {
                if reduced && j == 1. {
                    continue;
                }
                mesh.ring(
                    &mut prev,
                    base + a * len * j,
                    a,
                    w * r,
                    sides,
                    straw * light,
                );
            }
        }
    }
    mesh
}
