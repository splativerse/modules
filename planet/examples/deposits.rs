//! Find representative eroding and accumulating sites on a generated course.
//! Compare nine probes per one-metre square at identical spacing.
mod common;
use glam::DVec3 as V;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (terrain, weather, up, km) = common::graph()?;
    let radius = 1000. * km;
    let course = terrain
        .course(up, &weather)
        .map_err(|e| e.0)?
        .ok_or("no open course")?;
    let field = course.banks.compile(&terrain).map_err(|e| e.0)?;
    let mut best = [0.; 4];
    let mut sites = json!({});
    for cell in &course.links {
        let strip = course
            .banks
            .strips
            .iter()
            .find(|s| s.from == *cell)
            .unwrap();
        let Some(flow) = course.flow.current(*cell) else {
            continue;
        };
        for (i, w) in strip.knots[..flow.level_m.len()]
            .windows(2)
            .enumerate()
            .step_by(3)
        {
            let point = |v: [f64; 4]| V::new(v[0], v[1], v[2]);
            let a = point(w[0]);
            let b = point(w[1]);
            let axis = (b - a).normalize();
            let side = a.cross(b).normalize();
            let p = (a + b).normalize() * radius;
            let stage_at = |t: f64| flow.level_m[i] + t * (flow.level_m[i + 1] - flow.level_m[i]);
            for j in -24..=24 {
                let center = p + side * (j as f64 / 24. * (strip.width_m * 0.5 + strip.ramp_m));
                let dir = center.normalize().to_array();
                let h = terrain.ground(dir).map_err(|e| e.0)?;
                let (z, Some(c)) = field.contact(dir, h) else {
                    continue;
                };
                if c.deposit.cell != *cell || c.deposit.interval != i {
                    continue;
                }
                let stage = stage_at(c.t);
                let g = terrain
                    .grains(dir, Some(&field), |_| Some(stage))
                    .map_err(|e| e.0)?;
                let dry = f64::from(z) > stage;
                let scores = [
                    c.wall * g.exposed * f64::from(dry),
                    c.toe * g.gravel * f64::from(dry),
                    c.bar * g.gravel,
                    c.bar * g.fines / (1. + 100. * c.deposit.grade),
                ];
                for (k, name) in ["scarp", "toe", "bar", "quiet"].into_iter().enumerate() {
                    if scores[k] <= best[k] {
                        continue;
                    }
                    let mut probes = Vec::new();
                    for m in -1..=1 {
                        for n in -1..=1 {
                            let u = (center + 0.5 * (side * m as f64 + axis * n as f64))
                                .normalize()
                                .to_array();
                            let grains = terrain
                                .grains(u, Some(&field), |contact| Some(stage_at(contact.t)))
                                .map_err(|e| e.0)?;
                            probes.push(json!({"up":u,"grains":grains}));
                        }
                    }
                    sites[name] = json!({"widthM":1,"stageM":stage,"contact":c,"probes":probes,
                           "channelWidthM":strip.width_m,"axis":axis.to_array(),"baseM":h});
                    best[k] = scores[k];
                }
            }
        }
    }
    if best.contains(&0.) {
        return Err("incomplete transect".into());
    }
    println!("{}", serde_json::to_string_pretty(&sites)?);
    Ok(())
}
