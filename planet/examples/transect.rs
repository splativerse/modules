//! Follow the lower wind beyond a supplied site on the spherical survey.
//! Steps measure distance, not elapsed parcel time.
mod common;
use glam::DVec3 as V;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (t, w, up, radius) = common::graph()?;
    let mut p = V::from_array(up);
    let mut points = vec![];
    let step = 0.5f64.to_radians();
    for i in 0..=32 {
        let parcel = w.observe(0, p.to_array()).map_err(|e| e.0)?.parcel;
        let h = t.ground(p.to_array()).map_err(|e| e.0)?;
        let wind = V::from_array(parcel.wind_ms);
        points.push(
            json!({"latitude":p.y.asin().to_degrees(),"longitude":p.x.atan2(p.z).to_degrees(),
            "heightM":h,"distanceKm":i as f64*step*radius,"parcel":parcel}),
        );
        let Some(dir) = (wind - p * wind.dot(p)).try_normalize() else {
            break;
        };
        p = (p * step.cos() + dir * step.sin()).normalize();
    }
    println!("{}", json!(points));
    Ok(())
}
