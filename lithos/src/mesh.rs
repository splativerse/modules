//! Illustrative granite geometry for the local patch.

use super::{Fragment, Stream};
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

const SIDES: usize = 20;
const RINGS: usize = 11;

/// OBJ and MTL for an admitted disk. Coordinates are metres with Y up.
/// Translate the origin to the terrain at the disk centre and supply mtllib.
pub fn wavefront(fragment: &Fragment) -> (String, String) {
    assert!(fragment.admitted);
    let mut rng = Stream((fragment.id ^ (fragment.id >> 32)) as u32);
    let (sin, cos) = (TAU * rng.unit()).sin_cos();
    let depth = 0.68 + 0.26 * rng.unit();
    let height = 1.35 + 0.35 * rng.unit();

    // As in rock.js, clip radial samples by joint planes and additional
    // fracture faces. Transport blends the facets back toward a sphere.
    let mut planes = Vec::new();
    for _ in 0..13 {
        let y = 2.0 * rng.unit() - 1.0;
        let r = (1.0 - y * y).sqrt();
        let (s, c) = (TAU * rng.unit()).sin_cos();
        planes.push((r * c, y, r * s, 0.79 + 0.44 * rng.unit()));
    }
    let mut points = Vec::new();
    for ring in 0..=RINGS + 1 {
        let latitude = PI * (ring as f64 / (RINGS + 1) as f64 - 0.5);
        let (y, r) = latitude.sin_cos();
        let pole = ring == 0 || ring == RINGS + 1;
        for side in 0..if pole { 1 } else { SIDES } {
            let azimuth = TAU * (side as f64 + 0.5 * (ring % 2) as f64) / SIDES as f64;
            let (x, z) = (r * azimuth.cos(), r * azimuth.sin());
            let mut face = x.abs().max(y.abs()).max(z.abs()) / 0.9;
            for &(a, b, c, distance) in &planes {
                face = face.max((x * a + y * b + z * c) / distance);
            }
            let facet = (1.0 / face - 1.0) * 0.87 * (1.0 - fragment.rounding);
            let scale = 1.0 + facet + fragment.fracture_relief * (rng.unit() - 0.5);
            points.push([scale * x, scale * y, scale * z * depth]);
        }
    }

    let extent = points
        .iter()
        .map(|[x, _, z]| x.hypot(*z))
        .fold(0., f64::max);
    let low = points.iter().map(|p| p[1]).fold(0., f64::min);
    let high = points.iter().map(|p| p[1]).fold(0., f64::max);
    let mut obj = String::new();
    for [x, y, z] in points {
        let u = (x * cos - z * sin) * fragment.radius_m / extent;
        let v = (x * sin + z * cos) * fragment.radius_m / extent;
        let h = (y - low) / (high - low) * height * fragment.radius_m - fragment.burial_m;
        writeln!(obj, "v {u} {h} {v}").unwrap();
    }

    let mut face = |a: usize, b: usize, c: usize| {
        let material = match rng.next() % 20 {
            0 => "lithos_mica",
            1..=3 => "lithos_quartz",
            _ => "lithos_granite",
        };
        writeln!(obj, "usemtl {material}\nf {a} {b} {c}").unwrap();
    };
    let top = 2 + SIDES * RINGS;
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        face(1, 2 + side, 2 + next);
        for ring in 0..RINGS - 1 {
            let a = 2 + SIDES * ring + side;
            let b = 2 + SIDES * ring + next;
            face(a, a + SIDES, b);
            face(b, a + SIDES, b + SIDES);
        }
        face(top - SIDES + side, top, top - SIDES + next);
    }
    let mtl = "newmtl lithos_granite\nKd 0.46 0.37 0.30\n\
               newmtl lithos_quartz\nKd 0.68 0.61 0.53\n\
               newmtl lithos_mica\nKd 0.15 0.13 0.12\n";
    (obj, mtl.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emitted_triangles_fit_the_admitted_disk() {
        for f in crate::scatter(1729, 1.0, 0.0).iter().filter(|f| f.admitted) {
            let (obj, mtl) = wavefront(f);
            let mut points = Vec::<[f64; 3]>::new();
            let mut triangles = 0;
            for line in obj.lines() {
                let mut words = line.split_whitespace();
                match words.next().unwrap() {
                    "v" => {
                        let p =
                            std::array::from_fn(|_| words.next().unwrap().parse::<f64>().unwrap());
                        assert!(p[0].hypot(p[2]) <= f.radius_m + 1e-12);
                        points.push(p);
                    }
                    "usemtl" => {
                        assert!(mtl.contains(&format!("newmtl {}\n", words.next().unwrap())))
                    }
                    "f" => {
                        let [a, b, c] = std::array::from_fn(|_| {
                            points[words.next().unwrap().parse::<usize>().unwrap() - 1]
                        });
                        let area =
                            |i, j| (b[i] - a[i]) * (c[j] - a[j]) - (b[j] - a[j]) * (c[i] - a[i]);
                        let winding: f64 = a[0] * area(1, 2)
                            + (a[1] + f.burial_m - 0.75 * f.radius_m) * area(2, 0)
                            + a[2] * area(0, 1);
                        assert!(winding > 0.0);
                        triangles += 1;
                    }
                    _ => panic!("unexpected OBJ line"),
                }
            }
            assert_eq!(triangles, 440);
            let bottom = points.iter().map(|p| p[1]).fold(0., f64::min);
            assert!((bottom + f.burial_m).abs() < 1e-12);
            assert!(points.iter().any(|p| p[1] > 0.0));
        }
    }
}
