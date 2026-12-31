//! Fixed orthographic inspection view. Rasterizes the same batches as GLB.
use super::geometry::Batch;
use glam::Vec3;
use std::{fs::File, io::BufWriter, path::PathBuf};

const SIZE: usize = 768;
const AA: usize = 3;
const W: usize = SIZE * AA;
struct View {
    depth: Vec<f32>,
    color: Vec<Vec3>,
}

impl View {
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], colors: [Vec3; 3]) {
        let lo = a.min(b).min(c).ceil().max(Vec3::ZERO);
        let hi = a.max(b).max(c).floor().min(Vec3::splat((W - 1) as f32));
        if hi.x < lo.x || hi.y < lo.y {
            return;
        }
        let e = b - a;
        let f = c - a;
        let det = e.x * f.y - e.y * f.x;
        if det.abs() < 1e-7 {
            return;
        }
        for y in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let dx = x as f32 - a.x;
                let dy = y as f32 - a.y;
                let u = (dx * f.y - dy * f.x) / det;
                let v = (dy * e.x - dx * e.y) / det;
                if u < 0. || v < 0. || u + v > 1. {
                    continue;
                }
                let k = y * W + x;
                let z = a.z + u * e.z + v * f.z;
                if z > self.depth[k] {
                    self.depth[k] = z;
                    self.color[k] = colors[0] * (1. - u - v) + colors[1] * u + colors[2] * v;
                }
            }
        }
    }
}
pub fn render(
    batches: &[Batch],
    side: f32,
    path: PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut view = View {
        depth: vec![f32::NEG_INFINITY; W * W],
        color: vec![Vec3::new(0.69, 0.72, 0.66); W * W],
    };
    let eye = Vec3::new(0.42, 0.42, 1.).normalize();
    let right = Vec3::Y.cross(eye).normalize();
    let up = eye.cross(right);
    let light = Vec3::new(-0.65, 1., 0.28).normalize();
    let project = |p: Vec3| {
        let p = p - Vec3::Y * 0.42;
        let k = W as f32 / (1.54 * side);
        Vec3::new(
            W as f32 * 0.5 + right.dot(p) * k,
            W as f32 * 0.5 - up.dot(p) * k,
            eye.dot(p),
        )
    };
    let g = [
        -Vec3::X - Vec3::Z,
        Vec3::X - Vec3::Z,
        Vec3::X + Vec3::Z,
        -Vec3::X + Vec3::Z,
    ]
    .map(|p| project(p * side * 0.5));
    for tri in [[0, 1, 2], [0, 2, 3]] {
        view.triangle(tri.map(|i| g[i]), [Vec3::new(0.093, 0.056, 0.028); 3]);
    }
    for batch in batches {
        let m = &batch.mesh;
        for &(origin, rot) in &batch.poses {
            let points: Vec<_> = m
                .points
                .iter()
                .map(|&v| project(origin + rot * v))
                .collect();
            for tri in &m.triangles {
                let [a, b, c] = tri.map(|i| m.points[i as usize]);
                let normal = rot * (b - a).cross(c - a).normalize_or_zero();
                let brightness = 0.48 + normal.dot(light).abs() * 1.06;
                view.triangle(
                    tri.map(|i| points[i as usize]),
                    tri.map(|i| m.colors[i as usize] * brightness),
                );
            }
        }
    }
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 3);
    for y in (0..W).step_by(AA) {
        for x in (0..W).step_by(AA) {
            let mut c = Vec3::ZERO;
            for j in y..y + AA {
                for i in x..x + AA {
                    c += view.color[j * W + i];
                }
            }
            pixels.extend(
                (c / (AA * AA) as f32)
                    .to_array()
                    .map(|f| (255. * f.powf(1. / 2.2)).round() as u8),
            );
        }
    }
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        SIZE as u32,
        SIZE as u32,
    );
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(())
}
