//! Bounded, root-local expansion of one upright founder. Poses belong to
//! the population, so adding another placement does not change this payload.
use crate::organ::{Blade, Organs};
use glam::{Quat, Vec3, Vec4};
use splat_provider::{fraction, Invalid};
use std::f32::consts::{PI, TAU};

fn v(a: [f64; 3]) -> Vec3 {
    Vec3::from(a.map(|f| f as f32))
}

pub fn linear(rgb: u32) -> Vec3 {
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
pub fn pigment(blade: &Blade, green: Vec3) -> Vec3 {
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

pub const LAYOUT: &str = "upright-organs/1";
pub const OUTPUT: &str = "triangle-list.position-margin.normal.linear-rgb/1";
pub const MAX_RECORDS: usize = 4096;
pub const GROUP: usize = 64;
pub const VERTEX_BYTES: usize = 48;
pub const MAX_BYTES: usize = MAX_RECORDS * 96 * VERTEX_BYTES;

type Record = [[f32; 4]; 4];
pub type Vertex = [[f32; 4]; 3];

pub struct Packet {
    records: Vec<Record>,
    tubes: usize,
}

// Two endpoint tangents in one vec4. Offset by two so a zero record
// unambiguously requests a straight segment (the seed head and caps).
fn oct(d: Vec3) -> [f32; 2] {
    let q = d / d.abs().element_sum();
    let fold = |x: f32, y: f32| {
        if d.z >= 0. {
            x
        } else {
            (1. - y.abs()) * if x < 0. { -1. } else { 1. }
        }
    };
    [2. + fold(q.x, q.y), 2. + fold(q.y, q.x)]
}

fn axis([x, y]: [f32; 2]) -> Vec3 {
    let mut d = Vec3::new(x - 2., y - 2., 1. - (x - 2.).abs() - (y - 2.).abs());
    if d.z < 0. {
        d.x += if d.x >= 0. { d.z } else { -d.z };
        d.y += if d.y >= 0. { d.z } else { -d.z };
    }
    d.normalize()
}

fn across(d: Vec3) -> Vec3 {
    d.cross(if d.y.abs() > 0.95 { Vec3::X } else { Vec3::Y })
        .normalize()
}

fn tube(a: Vec3, b: Vec3, r: f32, s: f32, color: Vec3) -> Record {
    [
        a.extend(r).to_array(),
        b.extend(s).to_array(),
        color.extend(0.).to_array(),
        [0.; 4],
    ]
}

impl Packet {
    pub fn pack(organs: &Organs, water: f64) -> Result<Self, Invalid> {
        let green = green(fraction("moisture", water)?);
        let tubes = organs.shoots.len() * 20 + organs.heads.len() * 37;
        let count = tubes + organs.blades.len();
        if count == 0 || count > MAX_RECORDS {
            return Err(Invalid("organ count"));
        }
        let mut records = Vec::with_capacity(count);
        for shoot in &organs.shoots {
            let p = shoot.map(v);
            let radius = (p[1] - p[0]).length() * 18. * 0.0028;
            let mut tangent = (p[1] - p[0]).normalize();
            records.push(tube(
                p[0],
                p[0] - tangent * (radius * 0.01),
                radius,
                0.,
                green * 0.55,
            ));
            let mut prev = radius;
            for i in 1..=18 {
                let t = i as f32 / 18.;
                let r =
                    radius * (0.07 + 0.93 * (1. - t).powf(0.79)) * if i == 1 { 1.09 } else { 1. };
                let next = (p[(i + 1).min(18)] - p[i - 1]).normalize();
                let mut segment = tube(p[i - 1], p[i], prev, r, green * (0.55 + 0.53 * t));
                let [x, y] = oct(tangent);
                let [z, w] = oct(next);
                segment[3] = [x, y, z, w];
                records.push(segment);
                tangent = next;
                prev = r;
            }
            records.push(tube(
                p[18],
                p[18] + tangent * (prev * 0.01),
                prev,
                0.,
                green,
            ));
        }
        for h in &organs.heads {
            let o = v(organs.shoots.get(h.parent).ok_or(Invalid("head parent"))?[18]);
            let d = v(h.dir);
            let s = h.size as f32;
            let turn = h.turn as f32;
            let straw = linear(0xcba151).lerp(linear(0xffe6a0), 0.4 + 0.35 * turn.cos());
            records.push(tube(o, o + s * d, 0.006 * s, 0., straw));
            for i in 0..18 {
                let t = i as f32 / 18.;
                let a = o + d * s * (0.48 + 0.5 * t);
                let radial = Quat::from_axis_angle(d, turn + i as f32 * 2.75) * across(d);
                let delta = (d + radial * (0.39 - 0.28 * t)).normalize() * s * (0.135 - 0.06 * t);
                let w = 0.014 * s * (1. - 0.5 * t);
                records.push(tube(a, a + 0.45 * delta, 0., w, straw));
                records.push(tube(
                    a + 0.45 * delta,
                    a + 1.65 * delta,
                    w,
                    0.,
                    straw * 1.32,
                ));
            }
        }
        records.extend(organs.blades.iter().map(|blade| record(blade, green)));
        if !records.iter().flatten().flatten().all(|v| v.is_finite()) {
            return Err(Invalid("non-finite organ"));
        }
        Ok(Self { records, tubes })
    }
    pub fn vertex_count(&self) -> usize {
        (self.records.len() * 2 - self.tubes) * 48
    }
    pub fn groups(&self) -> usize {
        self.vertex_count().div_ceil(GROUP)
    }
    pub fn input(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(16 + 64 * self.records.len());
        for word in [
            self.tubes as u32,
            (self.records.len() - self.tubes) as u32,
            1,
            0,
        ] {
            bytes.extend(word.to_le_bytes());
        }
        for word in self.records.iter().flatten().flatten() {
            bytes.extend(word.to_le_bytes());
        }
        bytes
    }

    /// CPU fallback and reference for the kernel. Zero normal asks for
    /// a geometric face normal. Upright stems and blades have no cutouts.
    pub fn vertices(&self, limit: usize) -> Result<impl Iterator<Item = Vertex> + '_, Invalid> {
        if self.vertex_count() * VERTEX_BYTES > limit {
            return Err(Invalid("vertex budget"));
        }
        Ok(self.records.iter().enumerate().flat_map(|(i, r)| {
            let stem = i < self.tubes;
            (0..if stem { 48 } else { 96 }).map(move |j| expand(*r, stem, j))
        }))
    }
}

fn expand(record: Record, stem: bool, j: usize) -> Vertex {
    let [a, b, c, d] = record.map(Vec4::from_array);
    let (x, y) = [(0, 0), (1, 0), (0, 1), (0, 1), (1, 0), (1, 1)][j % 6];
    let (point, normal, color) = if stem {
        let dir = if d.x == 0. {
            (b - a).truncate().normalize()
        } else if y == 0 {
            axis([d.x, d.y])
        } else {
            axis([d.z, d.w])
        };
        let n = Quat::from_axis_angle(dir, TAU * ((j / 6 + x) % 8) as f32 / 8.) * across(dir);
        let ring = if y == 0 { a } else { b };
        (
            ring.truncate() + n * ring.w,
            (n * (b - a).truncate().length() + dir * (a.w - b.w)).normalize(),
            c.truncate() * (0.94 + 0.12 * y as f32),
        )
    } else {
        let t = (j / 12 + y) as f32 / 8.;
        let u = ((j / 6) % 2 + x) as f32 - 1.;
        let w = b.w * (PI * t).sin().max(0.).powf(0.72) * (1. - 0.33 * t);
        let dir = b.truncate();
        let side = Quat::from_axis_angle(dir, d.w * t * 0.49) * c.truncate();
        let mut pos = a.truncate() + dir * t * a.w;
        pos.y -= c.w * t * t * a.w;
        pos += w * (u * side + side.cross(dir) * u.abs() * (0.24 + 0.12 * (8. * t).sin()));
        pos.y = pos.y.max(0.);
        (
            pos,
            Vec3::ZERO,
            d.truncate() * (0.67 + 0.53 * t + if u == 0. { 0.22 } else { 0. }),
        )
    };
    [
        point.extend(1.).to_array(),
        normal.extend(0.).to_array(),
        color.extend(1.).to_array(),
    ]
}
