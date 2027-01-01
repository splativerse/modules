//! Shared, root-local surface forms. Dry material occupies a small
//! ground contact. A living shrub reserves its root, not its crown.
use super::*;
mod fern;
pub use fern::fern;

const FINISH: &str = "newmtl bark
Kd 0.148 0.072 0.033
newmtl wood
Kd 0.39 0.214 0.094
newmtl leaf
Kd 0.074 0.208 0.027
newmtl tip
Kd 0.188 0.332 0.048
newmtl dry
Kd 0.308 0.157 0.044
newmtl russet
Kd 0.198 0.081 0.026
newmtl berry
Kd 0.52 0.018 0.014
";

fn stem(o: &mut Obj, root: Vector, angle: f64, length: f64, rise: f64, radius: f64) {
    o.material("bark");
    let norm = length.hypot(rise);
    o.grid(3, 5, |t, u| {
        let (s, c) = (TAU * u).sin_cos();
        let r = radius * (1. - 0.8 * t);
        offset(
            root,
            angle,
            length * t - s * r * rise / norm,
            rise * t + s * r * length / norm,
            c * r,
        )
    });
}

// A curved blade with a raised midrib, tapered at each end.
fn leaf(o: &mut Obj, root: Vector, angle: f64, len: f64, spread: f64, rise: f64) {
    o.grid(3, 2, |t, u| {
        let edge = 2. * u - 1.;
        let arc = (PI * t).sin();
        offset(
            root,
            angle,
            t * len,
            t * rise + spread * arc * (0.6 - 0.35 * edge.abs()),
            spread * edge * (0.035 + arc),
        )
    });
}

pub fn shrub(seed: u64, fruit: bool) -> GroupedMesh {
    let mut o = Obj::default();
    let mut rng = Stream((seed ^ (seed >> 32)) as u32);
    for i in 0..9 {
        let a = i as f64 * 2.4 + rng.draw() * 0.5;
        // Carry the same 24 leaves per stem on lateral shoots. A tall
        // recruit gains woody structure without enlarging every leaf.
        let h = 0.52 + 0.34 * rng.draw();
        let reach = 0.11 + 0.34 * rng.draw();
        stem(&mut o, [0.; 3], a, reach, h, 0.012);
        for j in 0..6 {
            let t = 0.35 + 0.13 * j as f64;
            let p = offset([0.; 3], a, t * reach, t * h, 0.);
            let dir = a + 2.4 * j as f64 + 0.45 * rng.draw();
            let length = 0.075 + 0.11 * rng.draw();
            let rise = 0.04 + 0.085 * rng.draw();
            o.material("bark");
            o.grid(1, 3, |v, u| {
                let (s, c) = (TAU * u).sin_cos();
                let r = 0.004 * (1. - 0.65 * v);
                offset(p, dir, length * v, rise * v + s * r, c * r)
            });
            o.material(if j >= 4 { "tip" } else { "leaf" });
            for k in 0..4 {
                let v = 0.34 + 0.22 * k as f64;
                let q = offset(p, dir, length * v, rise * v, 0.);
                let side = if k % 2 == 0 { -1. } else { 1. };
                leaf(
                    &mut o,
                    q,
                    dir + side * (1.5 - v),
                    0.047 + 0.045 * rng.draw(),
                    0.014 + 0.01 * rng.draw(),
                    0.065 * rng.draw() - 0.022,
                );
            }
            if fruit && j == 4 {
                o.material("berry");
                for k in 0..3 {
                    let q = offset(
                        p,
                        dir,
                        length * 0.8,
                        rise * 0.8 - 0.006,
                        (k as f64 - 1.) * 0.016,
                    );
                    o.dome(q, 0.009, 0.010, 6);
                    o.dome(q, 0.009, -0.010, 6);
                }
            }
        }
    }
    finish(o)
}

pub fn deadwood(seed: u64) -> GroupedMesh {
    let mut o = Obj::default();
    let mut rng = Stream(seed as u32);
    let root = [-0.08, 0.009, 0.];
    stem(&mut o, root, 0., 0.16, 0.009, 0.009);
    o.material("wood");
    o.dome(root, 0.007, 0.007, 5);
    for i in 0..4 {
        let p = offset(root, 0., 0.044 + 0.024 * i as f64, 0.005, 0.);
        let angle = if i % 2 == 0 { 1. } else { -1. };
        stem(
            &mut o,
            p,
            angle,
            0.04 + rng.draw() * 0.02,
            0.026 + 0.007 * rng.draw(),
            0.004,
        );
    }
    finish(o)
}

pub fn litter(seed: u64, needle: bool) -> GroupedMesh {
    let mut o = Obj::default();
    let mut rng = Stream(seed as u32);
    for i in 0..if needle { 4 } else { 6 } {
        let a = rng.draw() * TAU;
        let p = offset(
            [0.; 3],
            a,
            -0.03,
            0.001 * i as f64,
            0.035 * (rng.draw() - 0.5),
        );
        o.material(if i % 2 == 0 { "dry" } else { "russet" });
        if needle {
            for j in 0..12 {
                let q = offset(p, a, 0.005 * j as f64, 0.0007 * j as f64, 0.);
                leaf(
                    &mut o,
                    q,
                    a + if j % 2 == 0 { 0.85 } else { -0.85 },
                    0.035,
                    0.0015,
                    0.005,
                );
            }
        } else {
            leaf(&mut o, p, a, 0.076, 0.022, 0.008);
        }
    }
    finish(o)
}

fn finish(o: Obj) -> GroupedMesh {
    let ((text, _), pieces) = o.finish();
    ((text, FINISH.into()), pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deposits_fit_contacts_after_scaling() {
        for seed in 0..32 {
            for (mesh, max_height, radius) in [
                (deadwood(seed), 0.04, 0.10),
                (litter(seed, true), 0.017, 0.075),
                (litter(seed, false), 0.017, 0.075),
            ] {
                let ((obj, _), _) = mesh;
                let mut reach = 0_f64;
                let mut top = 0_f64;
                for line in obj.lines().filter_map(|s| s.strip_prefix("v ")) {
                    let mut coords = line.split_ascii_whitespace();
                    let [x, y, z] =
                        std::array::from_fn(|_| coords.next().unwrap().parse::<f64>().unwrap());
                    top = top.max(y);
                    reach = reach.max(x.hypot(z));
                }
                assert!(max_height / top <= 2.);
                assert!(reach * max_height / top <= radius);
            }
        }
    }
}
