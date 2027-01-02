//! Compile one prescribed sounding or a spherical survey to an unlit cloud field.
//! Read a JSON prescription on stdin. Angles and geography belong to the caller.
use atmos::{cloud_row, lower_row, sounding, Local, StormBand, Veil, LOWER, UPPER};
use serde::Deserialize;
use weather_grid::{COUNT, V};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Field {
    seed: u32,
    tick: u32,
    revision: String,
    gravity: f64,
    pressure_hpa: f64,
    parcels: Vec<Parcel>,
    convection: Option<Convection>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Convection {
    radius_m: u32,
    parcel: Parcel,
    bands: Vec<StormBand>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Parcel {
    temperature_c: f64,
    humidity_pct: f64,
    lapse_k_per_km: f64,
    lift_km: f64,
    cap_km: f64,
    cover: f64,
    tower: f64,
    loft: f64,
    veil: f64,
    ground_m: f64,
    wind_mps: [f32; 3],
    transport_mps: [f32; 3],
}

impl Parcel {
    fn local(&self) -> Result<Local, &'static str> {
        let p = self;
        if !(0.0..=100.).contains(&p.humidity_pct)
            || !(-70.0..=45.).contains(&p.temperature_c)
            || !(0.1..=15.).contains(&p.lapse_k_per_km)
            || !(0.0..=14.).contains(&p.lift_km)
            || !(0.0..=14.).contains(&p.cap_km)
            || !(0.0..=6000.).contains(&p.ground_m)
            || [p.cover, p.tower, p.loft, p.veil]
                .iter()
                .any(|v| !(0.0..=1.).contains(v))
            || p.wind_mps
                .iter()
                .chain(&p.transport_mps)
                .any(|v| v.abs() > 1e4)
        {
            return Err("invalid parcel");
        }
        Ok(Local {
            wind: V::from_array(p.wind_mps.map(f64::from)),
            temp: p.temperature_c,
            rh: p.humidity_pct,
            lapse: p.lapse_k_per_km,
            lift: p.lift_km,
            cap: p.cap_km,
            cover: p.cover,
            tower: p.tower,
            ground_m: p.ground_m,
        })
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let field: Field = serde_json::from_reader(std::io::stdin().lock())?;
    if !matches!(field.parcels.len(), 1 | COUNT)
        || field.revision.is_empty()
        || field.revision.len() > 512
        || !(0.1..=100.).contains(&field.gravity)
        || !(100.0..=5000.).contains(&field.pressure_hpa)
    {
        return Err("invalid cloud field dimensions, revision, gravity or pressure".into());
    }
    let mut rows = Vec::with_capacity(field.parcels.len());
    for p in field.parcels {
        let local = p.local()?;
        let lower = sounding(&local, field.pressure_hpa, field.gravity, p.loft, p.veil);
        let upper = Veil::from_local(&local, p.loft);
        let row = cloud_row(
            lower_row(lower, p.ground_m),
            p.wind_mps,
            p.veil as f32,
            upper,
            p.transport_mps,
        );
        if !row.iter().all(|v| v.is_finite()) || (p.cover > 0. && lower.is_none()) {
            return Err("requested cloud has no valid column for this sounding".into());
        }
        rows.push(row);
    }
    let mut out = serde_json::json!({"kind":"cloud-field","version":1,"seed":field.seed,
        "tick":field.tick,"revision":field.revision,"condensates":[LOWER,UPPER],"rows":rows});
    if let Some(c) = field.convection {
        let p = c.parcel;
        let column = sounding(
            &p.local()?,
            field.pressure_hpa,
            field.gravity,
            p.loft,
            p.veil,
        )
        .ok_or("convection requires a condensing parcel")?;
        if c.bands.is_empty() || p.cover != 1. {
            return Err("expected bands and a full in-cell sounding".into());
        }
        let mut cells = Vec::new();
        for band in c.bands {
            let offset = cells.len();
            if offset + band.count as usize > 128 {
                return Err("too many storms".into());
            }
            for mut row in band.cells(field.seed, f64::from(c.radius_m), p.ground_m, column)? {
                row[4] += offset as f64;
                cells.push(row);
            }
        }
        out["version"] = 2.into();
        out["radiusM"] = c.radius_m.into();
        out["storms"] = serde_json::to_value(cells)?;
    }
    println!("{}", out);
    Ok(())
}
