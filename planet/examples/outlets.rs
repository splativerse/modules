//! Distribution of regional receiver distances for land cells reaching sea.
//! Each source cell counts once, without selection on rain or discharge.
mod common;
use glam::DVec3 as V;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (terrain, sky, _, km) = common::graph()?;
    let cells: Vec<_> = terrain.watersheds().map_err(|e| e.0)?.collect();
    let rain = sky.precipitation();
    let mut counts = [0; 3];
    for cell in &cells {
        let delivery = rain(V::from_array(cell.center));
        counts[0] += usize::from(delivery.rain_kg_m2_day > 0.);
        counts[1] += usize::from(delivery.rain_kg_m2_day > 0. && cell.height_m > 0.);
        counts[2] += usize::from(delivery.rain_kg_m2_day + delivery.snow_kg_m2_day > 0.);
    }
    println!("Cells with rain globally, rain on land and any precipitation {counts:?}");
    let mut paths = vec![];
    let mut upstream = vec![false; cells.len()];
    let mut missing = 0;
    for source in cells.iter().filter(|c| c.height_m > 0.) {
        let mut p = source;
        let mut d = 0.;
        if let Some(id) = p.receiver {
            upstream[id as usize] = true;
        }
        for _ in 0..cells.len() {
            let Some(id) = p.receiver else { break };
            let q = &cells[id as usize];
            d += km * V::from_array(p.center).angle_between(V::from_array(q.center));
            p = q;
            if p.height_m <= 0. {
                break;
            }
        }
        if p.height_m > 0. {
            missing += 1;
        } else {
            paths.push((d, source.cell));
        }
    }
    paths.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!(
        "{} land cells drain to sea, {} unresolved. Median {:.3} km",
        paths.len(),
        missing,
        paths[paths.len() / 2].0
    );
    paths.retain(|(_, i)| !upstream[*i as usize]);
    println!(
        "{} head cells. Median {:.3} km",
        paths.len(),
        paths[paths.len() / 2].0
    );
    Ok(())
}
