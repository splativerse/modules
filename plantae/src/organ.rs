//! Geometric inputs for an upright grass. Metres, right-handed Y up.
//! Rendering consumers choose tessellation and detail independently.
use super::{cross, unit, Stream, Vector};
use serde::Serialize;
use std::{
    array::from_fn,
    f64::consts::{PI, TAU},
};

#[derive(Debug, Serialize, Default)]
pub struct Organs {
    pub shoots: Vec<[Vector; 19]>,
    pub blades: Vec<Blade>,
    pub heads: Vec<Head>,
}

#[derive(Debug, Serialize)]
pub struct Blade {
    pub origin: Vector,
    pub dir: Vector,
    pub side: Vector,
    pub len: f64,
    pub half: f64,
    pub bend: f64,
    pub twist: f64,
    pub brightness: f64,
    pub tint: f64,
}

pub(super) fn side(dir: Vector, turn: f64) -> Vector {
    let reference = if dir[1].abs() > 0.98 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    rotate(unit(cross(dir, reference)), dir, turn)
}

// v is perpendicular to the rotation axis.
fn rotate(v: Vector, axis: Vector, angle: f64) -> Vector {
    let (s, c) = angle.sin_cos();
    let tangent = cross(axis, v);
    from_fn(|i| c * v[i] + s * tangent[i])
}

impl Blade {
    /// Reference for Studies bladePoint on land. t ranges from base (0)
    /// to tip (1), u from left (-1) to right (+1).
    pub fn point(&self, t: f64, u: f64) -> Vector {
        let width = if t == 1. {
            0.
        } else {
            self.half * (PI * t).sin().powf(0.72) * (1. - 0.33 * t)
        };
        let lateral = rotate(self.side, self.dir, self.twist * t * 0.49);
        let normal = cross(lateral, self.dir);
        let crease = width * u.abs() * (0.24 + 0.12 * (t * 8.).sin());
        let mut p = from_fn(|i| {
            self.origin[i]
                + self.dir[i] * (t * self.len)
                + lateral[i] * (u * width)
                + normal[i] * crease
        });
        p[1] = (p[1] - self.bend * t * t * self.len).max(0.);
        p
    }
}

#[derive(Debug, Serialize)]
pub struct Head {
    pub parent: usize,
    pub dir: Vector,
    pub size: f64,
    pub turn: f64,
}

impl Organs {
    pub(super) fn ripen(&mut self, seed: u32, reach: f64) {
        let mut pick = Stream(seed ^ 0x8174);
        for (parent, pts) in self.shoots.iter().enumerate() {
            pick.draw(); // One terminal bud per upright shoot.
            if parent > 0 && pick.draw() > 0.37 {
                continue;
            }
            let mut dir = unit(from_fn(|i| pts[18][i] - pts[17][i])).map(|v| v * 0.48);
            dir[1] += 0.52;
            self.heads.push(Head {
                parent,
                dir: unit(dir),
                size: (reach * (0.23 + 0.15 * pick.draw())).min(0.32),
                turn: TAU * pick.draw(),
            });
        }
    }
}
