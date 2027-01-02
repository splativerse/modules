//! Shared founder geometry. Draw selection never regenerates individual organs.
use plantae::grass::{seed_grass, Grass};
use plantae::provider::{Site, TallMeadow};
use serde_json::{json, Value};
use splat_provider::Provider;
use std::fmt::Write;

pub(super) enum Palette {
    Individuals,
    Forest { pieces: bool },
    Stands { pieces: bool, brush: bool },
    Tall { pieces: bool, fitted: bool },
}

fn brush(key: u64, dense: bool) -> plantae::mesh::GroupedMesh {
    // Sample the two shared regional silhouettes once.
    // The stand represents groups of roots as visual detail.
    let (_, grass) = seed_grass(key, 0.85, 1., TallMeadow::FORM).unwrap();
    let founder = TallMeadow::generate(key, Site { moisture: 0.85 }).unwrap();
    let blooms = botanist::place(
        key,
        0.85,
        1.,
        founder.tuft_radius_m,
        founder.flower_radius_m,
        &[],
    )
    .into_iter()
    .filter(|r| r.admitted && r.flower)
    .take(if dense { 10 } else { 4 })
    .map(|r| {
        (
            [r.x - 0.5, r.y - 0.5],
            TallMeadow::generate(r.id, Site { moisture: 0.85 }).unwrap(),
        )
    })
    .collect::<Vec<_>>();
    plantae::mesh::brush_stand(key, &grass, dense, &blooms)
}

pub(super) fn palette(seed: u64, style: Palette) -> Value {
    let tall = matches!(style, Palette::Tall { .. });
    let fitted = matches!(
        style,
        Palette::Tall {
            pieces: true,
            fitted: true
        }
    );
    let plant = |kind: &str, variant, ((mut obj, mtl), ranges): plantae::mesh::GroupedMesh| {
        if matches!(
            style,
            Palette::Tall { pieces: true, .. } | Palette::Forest { pieces: true }
        ) || (kind == "stand" && matches!(style, Palette::Stands { pieces: true, .. }))
        {
            if fitted && kind == "stand" && variant == 1 {
                writeln!(obj, "# ray-aggregate-v1").unwrap();
            }
            for (first, count) in ranges {
                writeln!(obj, "# ray-piece-v1 {first} {count}").unwrap();
            }
        }
        model(kind, variant, (obj, mtl))
    };
    let tuft = if tall {
        TallMeadow::FORM
    } else {
        Grass::Perennial
    };
    let mut models = Vec::new();
    for variant in 0..2 {
        let key = seed.wrapping_add(variant);
        if matches!(style, Palette::Forest { .. }) {
            use plantae::mesh::forest;
            models.push(plant("fern", variant, forest::fern(key)));
            models.push(plant("shrub", variant, forest::shrub(key, variant == 1)));
            models.push(plant("deadwood", variant, forest::deadwood(key)));
            models.push(plant("litter", variant, forest::litter(key, variant == 1)));
            continue;
        }
        for (kind, form) in [("tuft", tuft), ("short", Grass::Grama)] {
            let (_, organs) = seed_grass(key, 0.85, 1., form).unwrap();
            if !matches!(style, Palette::Individuals) && kind == "tuft" {
                models.push(plant(
                    "stand",
                    variant,
                    if matches!(style, Palette::Stands { brush: true, .. }) {
                        brush(key, variant == 1)
                    } else if variant == 1 && fitted {
                        plantae::mesh::fitted_stand(key, &organs)
                    } else {
                        plantae::mesh::stand_pieces(key, &organs, variant == 1)
                    },
                ));
            }
            models.push(plant(kind, variant, plantae::mesh::ribbons_pieces(&organs)));
        }
        let growth = if tall {
            TallMeadow::generate(key, Site { moisture: 0.85 }).unwrap()
        } else {
            plantae::grow(key, 0.85)
        };
        models.push(plant(
            "flower",
            variant,
            plantae::mesh::wavefront_pieces(key, &growth, true),
        ));
        let stones = lithos::scatter(key, 1., 0.);
        let rock = stones.iter().find(|s| s.admitted).unwrap();
        models.push(model("stone", variant, lithos::mesh::wavefront(rock)));
    }
    json!({"value":models.len(),"models":models})
}

// The stream scales each instance relative to the measured top of its prototype.
// Keep rocks in a common range so even the smallest admitted chips fit the wire.
fn model(kind: &str, variant: u64, (obj, mtl): (String, String)) -> Value {
    let vertex = |line: &str| {
        line.strip_prefix("v ").map(|s| {
            let mut fields = s.split_ascii_whitespace();
            std::array::from_fn::<_, 3, _>(|_| fields.next().unwrap().parse::<f64>().unwrap())
        })
    };
    let top = obj
        .lines()
        .filter_map(vertex)
        .map(|p| p[1])
        .fold(0., f64::max);
    // One shrub prototype serves both forest and open wash recruits.
    // The instance stream can enlarge its measured height at most twice.
    let height = match kind {
        "stone" => 0.1,
        "shrub" => 0.9,
        _ => top,
    };
    let mut mesh = String::new();
    for line in obj.lines() {
        if let Some(p) = vertex(line) {
            let [x, y, z] = p.map(|a| a * height / top);
            writeln!(mesh, "v {x:.8} {y:.8} {z:.8}").unwrap();
        } else {
            writeln!(mesh, "{line}").unwrap();
        }
    }
    json!({"kind":kind,"variant":variant,"height":height,"obj":mesh,"mtl":mtl})
}

// Only the positive-index OBJ subset emitted by the stream adapters.
// Missing detail is always safe. Do not infer a type from a file name.
pub(super) fn spectrum(obj: &str) -> Option<[u8; 2]> {
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    for line in obj.lines() {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("v") => {
                if vertices.len() >= 500_000 {
                    return None;
                }
                let mut p = [0.; 3];
                for x in &mut p {
                    *x = words.next()?.parse::<f64>().ok()?;
                }
                vertices.push(p);
            }
            Some("f") => {
                let mut index = || {
                    let i = words.next()?.split('/').next()?.parse::<usize>().ok()?;
                    vertices.get(i.checked_sub(1)?).copied()
                };
                let t = [index()?, index()?, index()?];
                if words.next().is_some() || faces.len() >= 500_000 {
                    return None;
                }
                faces.push(t);
            }
            _ => {}
        }
    }
    splat_provider::spectrum::fit(&faces)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brush_keeps_heads_and_blooms_in_the_shared_pieces() {
        for dense in [true, false] {
            let mesh = brush(42, dense);
            assert!(mesh == brush(42, dense));
            let ((obj, _), pieces) = mesh;
            assert!(obj.contains("usemtl straw") && obj.contains("usemtl ivory"));
            let faces = obj.lines().filter(|line| line.starts_with("f ")).count();
            assert_eq!(faces, pieces.iter().map(|p| p.1).sum::<usize>());
        }
    }

    #[test]
    fn aggregate_requires_optical_pieces() {
        let plain = |fitted| {
            palette(
                42,
                Palette::Tall {
                    pieces: false,
                    fitted,
                },
            )
        };
        assert!(plain(true) == plain(false));
    }

    #[test]
    fn same_contract_for_all_shapes() {
        let models = palette(
            42,
            Palette::Tall {
                pieces: true,
                fitted: false,
            },
        );
        let mut profiles = std::collections::BTreeSet::new();
        for model in models["models"].as_array().unwrap() {
            let obj = model["obj"].as_str().unwrap();
            let profile = spectrum(obj).unwrap();
            println!("{} {} {:?}", model["kind"], model["variant"], profile);
            profiles.insert(profile);
        }
        assert!(profiles.len() >= 2);
        assert_eq!(spectrum("v 0 0 0\nf 1 2 3"), None);
    }
}
