//! Rank coastal catchments on a graph-generated body, independent of the camera.
//! Read one bodies.sample target from stdin. No authored storm or channel inputs.
use glam::DVec3 as V;
mod common;
use planet::Watershed;
use serde_json::json;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (terrain, weather, _, _) = common::graph()?;
    let cells: Vec<_> = terrain.watersheds().map_err(|e| e.0)?.collect();
    let event = terrain.runoff(&weather, None).map_err(|e| e.0)?;
    let precipitation = weather.precipitation();
    let up = |c: &Watershed| V::from_array(c.center);
    let station = |c: &Watershed| {
        let p = up(c);
        let rain = precipitation(p);
        json!({"cell":c.cell,"latitude":p.y.asin().to_degrees(),
            "longitude":p.x.atan2(p.z).to_degrees(),"heightM":c.height_m,
            "rainKgM2Day":rain.rain_kg_m2_day,"snowKgM2Day":rain.snow_kg_m2_day,
            "dischargeM3S":event.reach(c.cell).unwrap().discharge_m3_s})
    };
    let mut counts = [0; 5];
    let mut candidates = Vec::new();
    for head in &cells {
        if head.height_m <= 0. {
            continue;
        }
        counts[0] += 1;
        let rain = precipitation(up(head)).rain_kg_m2_day;
        if rain <= 0. {
            continue;
        }
        counts[1] += 1;
        // Follow actual event receivers. A depression can interrupt the potential route.
        let mut path = vec![head];
        let mut c = head;
        for _ in 0..6 {
            let flow = event.reach(c.cell).unwrap();
            let Some(id) = flow.receiver else { break };
            if flow.discharge_m3_s <= 0. || flow.basin.is_some() {
                break;
            }
            let next = &cells[id as usize];
            if next.height_m >= c.height_m {
                break;
            }
            path.push(next);
            c = next;
            if c.height_m <= 0. {
                break;
            }
        }
        if path.len() < 3 || c.height_m > 0. {
            continue;
        }
        counts[2] += 1;
        let parcel = weather.observe(0, head.center).map_err(|e| e.0)?.parcel;
        let p = up(head);
        let wind = V::from_array(parcel.wind_ms);
        let Some(bearing) = (wind - p * p.dot(wind)).try_normalize() else {
            continue;
        };
        // Screen for open ocean upwind and a ridge followed by lower, drier land.
        // Great-circle samples test alignment, not the path of a tracked parcel.
        let along = |n: i32| {
            let (s, t) = (n as f64 * std::f64::consts::FRAC_PI_2 / head.width as f64).sin_cos();
            let id = terrain
                .watershed((t * p + s * bearing).to_array())
                .unwrap()
                .cell;
            &cells[id as usize]
        };
        let Some(sea) = (1..=10).map(|i| along(-i)).find(|a| {
            a.height_m <= 0.
                && weather.observe(0, a.center).is_ok_and(|w| {
                    w.water
                        .is_some_and(|v| v.supply > 0. && v.ice_fraction < 0.5)
                })
        }) else {
            continue;
        };
        counts[3] += 1;
        let crest = (0..=4)
            .max_by(|&a, &b| along(a).height_m.total_cmp(&along(b).height_m))
            .unwrap();
        let ridge = along(crest);
        let Some(lee) = (crest + 1..=crest + 8)
            .map(along)
            .filter(|a| a.height_m > 0. && a.height_m < ridge.height_m)
            .min_by(|a, b| {
                precipitation(up(a))
                    .rain_kg_m2_day
                    .total_cmp(&precipitation(up(b)).rain_kg_m2_day)
            })
        else {
            continue;
        };
        let contrast = rain - precipitation(up(lee)).rain_kg_m2_day;
        if contrast <= 0. || parcel.tau <= 0. {
            continue;
        }
        counts[4] += 1;
        let relief = ridge.height_m - lee.height_m;
        let score = contrast * (relief as f64).sqrt();
        candidates.push((score, sea, ridge, lee, path));
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut outlets = std::collections::BTreeSet::new();
    let routes:Vec<_>=candidates.iter().filter(|(_,_,_,_,path)|outlets.insert(path.last().unwrap().cell)).take(12)
        .map(|(score,sea,ridge,lee,path)|json!({"score":score,"upwind":station(sea),
        "ridge":station(ridge),"lee":station(lee),"downstream":path.iter().map(|c|station(c)).collect::<Vec<_>>()})).collect();
    let check = event.inspect(cells[0].center).map_err(|e| e.0)?;
    let report = json!({"terrain":terrain.id(),"weather":weather.revision,"tick":weather.tick(),
        "cells":cells.len(),"land":counts[0],"rain":counts[1],"descendingToSea":counts[2],
        "openUpwind":counts[3],"cloudAndDrierLee":counts[4],"routes":routes,
        "balance":event.balance,"residualM3":check["residualM3"]});
    serde_json::to_writer_pretty(std::io::stdout(), &report)?;
    Ok(())
}
