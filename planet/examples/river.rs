//! Inspect the receivers, cuts and contact of a generated course.
mod common;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (terrain, weather, up, _) = common::graph()?;
    let Some(course) = terrain.course(up, &weather).map_err(|e| e.0)? else {
        return Err("no open course".into());
    };
    println!("{:?}", course.coverage);
    let bank = course.banks.compile(&terrain).map_err(|e| e.0)?;
    println!("Sediment {}", serde_json::to_string(&bank.sediment)?);
    let event = course.flow;
    let record = event.inspect(up).map_err(|e| e.0)?;
    println!(
        "{} bytes, residual {} m³",
        serde_json::to_string(&course.banks)?.len(),
        record["residualM3"]
    );
    for id in course.links {
        let reach = event.reach(id).unwrap();
        let field = event
            .inspect(
                course
                    .banks
                    .strips
                    .iter()
                    .find(|s| s.from == id)
                    .unwrap()
                    .knots[0][..3]
                    .try_into()
                    .unwrap(),
            )
            .map_err(|e| e.0)?;
        println!(
            "{id} -> {:?} q {:.3} outlet {} storage {}",
            reach.receiver, reach.discharge_m3_s, reach.outlet, field["channelStorage"]
        );
        if let Some(c) = event.current(id) {
            println!(
                "{} stations, head {}, end {}, min speed {}",
                c.level_m.len(),
                c.level_m[0],
                c.level_m.last().unwrap(),
                c.speed_m_s.iter().copied().fold(f64::INFINITY, f64::min)
            );
        }
    }
    Ok(())
}
