//! Search around the supplied station by fetch and wind, without using
//! the resulting wave heights in the selection.
mod common;
use glam::DVec3 as V;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (t, w, up, radius) = common::graph()?;
    let anchor = V::from_array(up);
    let mut candidates = vec![];
    for c in t.watersheds().map_err(|e| e.0)? {
        if c.height_m >= -10. {
            continue;
        }
        let p = V::from_array(c.center);
        let km = radius * anchor.angle_between(p);
        if km > 5000. {
            continue;
        }
        let obs = w.observe(0, c.center).map_err(|e| e.0)?;
        let Some(o) = obs.water else { continue };
        if o.ice_fraction > 0.01 || o.surface_speed_ms < 1. {
            continue;
        }
        let station = json!({"cell":c.cell,"latitude":p.y.asin().to_degrees(),"longitude":p.x.atan2(p.z).to_degrees(),
            "heightM":c.height_m,"distanceKm":km,"water":o});
        candidates.push((km, o.fetch_m, o.surface_speed_ms, station));
    }
    eprintln!(
        "{} candidates, fetch {:?}..{:?}",
        candidates.len(),
        candidates.iter().map(|c| c.1).reduce(f64::min),
        candidates.iter().map(|c| c.1).reduce(f64::max)
    );
    let mut best = None;
    for a in &candidates {
        for b in &candidates {
            if b.1 >= 0.4 * b.2 * planet::conditions::TICK_SECONDS
                || a.1 < 3. * b.1
                || a.1 - b.1 < 100_000.
                || (a.2 - b.2).abs() > 0.05 * a.2
            {
                continue;
            }
            let score = (a.1 - b.1) / (200. + a.0 + b.0);
            if best.as_ref().is_none_or(|&(s, _, _)| score > s) {
                best = Some((score, &a.3, &b.3));
            }
        }
    }
    let (_, open, shelter) = best.ok_or("no matched open and sheltered water")?;
    println!(
        "{}",
        json!({"sampleCount":candidates.len(),"open":open,"shelter":shelter})
    );
    Ok(())
}
