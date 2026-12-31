//! Developer composition of two independent generators. The nine-position
//! Stand fixture is a comparison with Studies, never a world placement rule.
mod geometry;
mod glb;
mod preview;
use botanist::prairie::{stand_repeats, Founder, Site};
use plantae::{grass::seed_grass, grow_grass, organ::Organs, Grass};
use serde::Serialize;
use std::{fs, io::Write, path::PathBuf};

#[derive(Default)]
struct Options {
    seed: u32,
    density: u32,
    json: Option<PathBuf>,
    blades: Option<PathBuf>,
    poses: Option<PathBuf>,
    preview: Option<PathBuf>,
    glb: Option<PathBuf>,
}

fn parse() -> Result<Options, String> {
    let mut args = std::env::args().skip(2);
    let mut o = Options {
        density: 100,
        ..Options::default()
    };
    while let Some(key) = args.next() {
        let value = args
            .next()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("missing value for {key}"))?;
        match key.as_str() {
            "--preset" if value == "Prairie grass" => {}
            "--seed" => o.seed = value.parse().map_err(|_| "seed must be a u32")?,
            "--set" if matches!(value.as_str(), "mode=Stand" | "reproduction=Seed heads") => {}
            "--set" if value.starts_with("grassDensity=") => {
                o.density = value[13..]
                    .parse()
                    .ok()
                    .filter(|&d| d <= 150)
                    .ok_or("expected grassDensity=0..150")?
            }
            "--preview" => o.preview = Some(value.into()),
            "--json" => o.json = Some(value.into()),
            "--export" if value.starts_with("poses=") && value.len() > 6 => {
                o.poses = Some(value[6..].into())
            }
            "--export" if value.starts_with("glb=") && value.len() > 4 => {
                o.glb = Some(value[4..].into())
            }
            "--export" if value.starts_with("blades=") && value.len() > 7 => {
                o.blades = Some(value[7..].into())
            }
            _ => return Err(format!("unsupported stand option {key} {value}")),
        }
    }
    Ok(o)
}

#[derive(Serialize)]
struct Plant {
    seed: u32,
    x: f64,
    z: f64,
    water: f64,
    reach_m: f64,
    first_blade: usize,
    #[serde(flatten)]
    organs: Organs,
}

#[derive(Serialize, Clone, Copy)]
struct CopyPose {
    source: usize,
    x: f64,
    z: f64,
    turn: f64,
}

#[derive(Serialize)]
struct Stand {
    seed: u32,
    density: u32,
    side_m: f64,
    plants: Vec<Plant>,
    repeats: Vec<CopyPose>,
}

fn generate(seed: u32, density: u32) -> Stand {
    let water = 38. / 55.;
    let form = Grass::Perennial;
    let spacing = grow_grass(seed.into(), water, form).reach_m * (0.35 + 1.24 * 0.69 + 0.21 * 0.44);
    let side_m = spacing * 2.6;
    let roots = botanist::stand::stand_roots(seed, spacing);
    let crowns = roots.map(|r| {
        let growth = grow_grass(r.seed.into(), water, form);
        let opacity = 0.16 + 0.6 * ((growth.leaves as f64 + 1.).log10() / 3.).min(1.) * 0.59;
        (growth.crown_height_m, growth.crown_radius_m, opacity)
    });
    let resources = botanist::stand::competition(&roots, &crowns, spacing, water);
    let mut plants = vec![];
    let mut founders = vec![];
    let mut first_blade = 0;
    for (i, r) in roots.iter().enumerate() {
        let (water, light) = resources[i];
        let (growth, organs) =
            seed_grass(r.seed.into(), water, light, form).expect("resolved resources");
        let reach_m = growth.reach_m;
        founders.push(Founder {
            id: i as u64,
            x: r.x,
            y: r.z,
            water,
            reach_m,
        });
        let count = organs.blades.len();
        plants.push(Plant {
            seed: r.seed,
            x: r.x,
            z: r.z,
            water,
            reach_m,
            organs,
            first_blade,
        });
        first_blade += count;
    }
    let repeats = stand_repeats(
        seed.into(),
        Site {
            side_m,
            density: density as f64 / 150.,
            founders,
        },
    )
    .expect("validated stand")
    .into_iter()
    .map(|r| CopyPose {
        source: r.source_id as usize,
        x: r.x,
        z: r.y,
        turn: r.turn,
    })
    .collect();
    Stand {
        seed,
        density,
        side_m,
        plants,
        repeats,
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let o = parse()?;
    let stand = generate(o.seed, o.density);
    if let Some(path) = o.blades {
        let mut out = std::io::BufWriter::new(fs::File::create(path)?);
        for p in &stand.plants {
            let green = geometry::green(p.water);
            for blade in &p.organs.blades {
                for v in geometry::record(blade, green).into_iter().flatten() {
                    out.write_all(&v.to_le_bytes())?;
                }
            }
        }
        out.flush()?;
    }
    if let Some(path) = o.poses {
        let mut out = std::io::BufWriter::new(fs::File::create(path)?);
        let founders = stand.plants.iter().enumerate().map(|(source, p)| CopyPose {
            source,
            x: p.x,
            z: p.z,
            turn: 0.,
        });
        for p in founders.chain(stand.repeats.iter().copied()) {
            out.write_all(&(p.source as u32).to_le_bytes())?;
            for v in [p.x, p.z, p.turn] {
                out.write_all(&(v as f32).to_le_bytes())?;
            }
        }
        out.flush()?;
    }
    if o.glb.is_some() || o.preview.is_some() {
        let batches = geometry::model(&stand);
        if let Some(path) = o.glb {
            fs::write(path, glb::encode(&batches))?;
        }
        if let Some(path) = o.preview {
            preview::render(&batches, stand.side_m as f32, path)?;
        }
    }
    if let Some(path) = o.json {
        fs::write(path, serde_json::to_vec(&stand)?)?;
    }
    println!(
        "{} founders, {} repeats, {} blades, {} seed heads",
        stand.plants.len(),
        stand.repeats.len(),
        stand
            .plants
            .iter()
            .map(|p| p.organs.blades.len())
            .sum::<usize>(),
        stand
            .plants
            .iter()
            .map(|p| p.organs.heads.len())
            .sum::<usize>()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    #[test]
    #[ignore = "local CPU comparison, use a release build"]
    fn time_stand() {
        fn measure(name: &str, mut f: impl FnMut()) {
            for _ in 0..8 {
                f()
            }
            let mut samples = Vec::new();
            for _ in 0..101 {
                let start = Instant::now();
                f();
                samples.push(start.elapsed());
            }
            samples.sort();
            println!("{name} median {:?}, p95 {:?}", samples[50], samples[95]);
        }
        measure("growth and placement", || {
            black_box(generate(black_box(42), 70));
        });
        let stand = generate(42, 70);
        measure("pack unique blades", || {
            let mut records =
                Vec::with_capacity(stand.plants.iter().map(|p| p.organs.blades.len()).sum());
            for p in &stand.plants {
                let green = geometry::green(p.water);
                records.extend(p.organs.blades.iter().map(|b| geometry::record(b, green)));
            }
            black_box(records);
        });
        measure("tessellate GLB batches", || {
            black_box(geometry::model(black_box(&stand)));
        });
    }
}
