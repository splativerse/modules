use super::*;
use std::path::PathBuf;

pub(super) fn mixed() -> Recipe {
    Recipe {
        land_seed: 12,
        feature_seed: 0,
        radius_km: 6371.,
        peak_km: 4.,
        coverage: 61,
        uplift_pct: 28,
        super_uplift_pct: 46,
        basin_pct: 38,
        margin_pct: 50,
        gorge_pct: 65,
        detail_pct: 80,
        relief_model: None,
    }
}

#[test]
#[ignore = "generate the independent reference with tests/reference.mjs"]
fn compare_studies() {
    let dir = PathBuf::from(std::env::var_os("PLANET_REFERENCE").expect("PLANET_REFERENCE"));
    let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let reference: serde_json::Value = serde_json::from_slice(&read("reference.json")).unwrap();
    assert_eq!(
        reference["revision"],
        "e282acb91f6776d5a86b5d99fc41ed8848dd174c"
    );
    assert_eq!(reference["params"]["right"], "mixed");
    assert_eq!(reference["params"]["tick"], 64);
    assert_eq!(reference["params"]["seed"], 1729);
    let p = mixed();
    for (k, v) in serde_json::to_value(p).unwrap().as_object().unwrap() {
        assert_eq!(v.as_f64(), reference["params"][k].as_f64(), "{k}");
    }
    let start = std::time::Instant::now();
    let terrain = Planet::generate(
        7,
        Source {
            recipe: p,
            diffusion: None,
            relief: Some(Arc::new(Relief::decode(&read("coast.i16")).unwrap())),
        },
    )
    .unwrap();
    eprintln!(
        "cold survey {:?}, sea {}",
        start.elapsed(),
        terrain.plates.sea
    );
    assert!((terrain.plates.sea - reference["sea"].as_f64().unwrap()).abs() < 1e-12);
    let (rocks, routes, change) = &terrain.survey;
    let matches = |name: &str, values: &[f32]| {
        let bytes = read(name);
        assert_eq!(bytes.len(), values.len() * 4);
        let mut worst = 0f32;
        let mut mismatch = 0;
        for (a, b) in values.iter().zip(bytes.as_chunks::<4>().0) {
            let error = (a - f32::from_le_bytes(*b)).abs();
            assert!(error.is_finite());
            worst = worst.max(error);
            mismatch += usize::from(error != 0.);
        }
        eprintln!("{name} mismatches {mismatch}, max {worst}");
        worst
    };
    let rock = matches("rock.f32", rocks);
    let erosion = matches("erosion.f32", change);
    let receivers = read("receiver.i32");
    assert_eq!(receivers.len(), 4 * routes.len());
    let different = routes
        .iter()
        .zip(receivers.as_chunks::<4>().0)
        .filter(|(a, b)| a.to_le_bytes() != **b)
        .count();
    eprintln!("{} / {} receivers differ", different, routes.len());
    assert_eq!(different, 0);
    assert!(rock < 0.001 && erosion < 0.001);

    let (wet, km): (Vec<u8>, Vec<_>) = terrain.boundary().map(|(wet, h)| (wet as u8, h)).unzip();
    let boundary = matches("boundary.f32", &km);
    assert_eq!(wet.len(), read("wet.u8").len());
    let different = wet
        .iter()
        .zip(read("wet.u8"))
        .filter(|(a, b)| **a != *b)
        .count();
    eprintln!("wet differences {different}");
    let mut worst = [0.0f64; 10];
    for s in reference["sites"].as_array().unwrap() {
        let up = serde_json::from_value(s["up"].clone()).unwrap();
        let g = terrain
            .observe(up, s["footprint"].as_f64().unwrap())
            .unwrap();
        assert_eq!(g.plate, s["plate"].as_u64().unwrap() as u8);
        if s["footprint"] == 0 {
            assert_eq!(
                serde_json::json!(g.dry_materials()),
                s["dryMaterials"],
                "{up:?}"
            );
        }
        for (err, (key, value)) in worst.iter_mut().zip([
            ("rock", g.rock_m),
            ("delta", g.erosion_m),
            ("incision", g.incision_m),
            ("height", g.height_m),
            ("uplift", g.landforms.uplift_m),
            ("orogen", g.landforms.orogen_m),
            ("subsidence", g.landforms.subsidence_m),
            ("fill", g.landforms.fill_m),
            ("margin", g.landforms.margin_m),
            ("loose", g.landforms.loose_m),
        ]) {
            let d = (value - s[key].as_f64().unwrap()).abs();
            assert!(d.is_finite());
            *err = err.max(d);
        }
    }
    eprintln!("rock, delta, incision, height and landform layers max m: {worst:?}");
    assert!(worst.iter().all(|&e| e < 1e-4));
    assert_eq!(different, 0);
    assert!(boundary < 1e-6);

    let pages: serde_json::Value = serde_json::from_slice(&read("pages.json")).unwrap();
    assert_eq!(pages["terrainId"], p.terrain_id());
    let sites = reference["sites"].as_array().unwrap();
    assert!(sites.len() > 5700);
    let tiles = pages["pages"].as_array().unwrap();
    assert_eq!(tiles.len(), 8);
    let mut cached = Vec::new();
    let mut generation = std::time::Duration::ZERO;
    for (pair, level) in tiles.as_chunks::<2>().0.iter().zip([0, 4, 9, 16]) {
        let mut edges = vec![];
        for (info, face) in pair.iter().zip([4, 0]) {
            let addr: Address = serde_json::from_value(info.clone()).unwrap();
            assert_eq!((addr.face, addr.level), (face, level));
            let start = std::time::Instant::now();
            let tile = terrain.page(addr).unwrap();
            generation += start.elapsed();
            let name = info["file"].as_str().unwrap();
            assert!(matches(name, &tile.height_m) < 1e-4);
            assert_eq!(tile.height_m.len(), 65 * 65);
            edges.push(
                tile.height_m
                    .as_chunks::<65>()
                    .0
                    .iter()
                    .map(|row| row[if face == 4 { 64 } else { 0 }])
                    .collect::<Vec<_>>(),
            );
            assert!(cached.iter().all(|(id, _)| id != &tile.id));
            cached.push((tile.id, tile.height_m));
        }
        assert_eq!(edges[0], edges[1]);
        if level == 0 {
            assert!(edges[0].iter().any(|&h| h > 0.) && edges[0].iter().any(|&h| h <= 0.));
        }
    }
    eprintln!("eight pages {generation:?}");
    let coast = serde_json::from_value(reference["coast"]["up"].clone()).unwrap();
    assert!(terrain.observe(coast, 0.).unwrap().height_m.abs() < 0.001);
    drop(terrain);
    let again = Planet::generate(
        7,
        Source {
            recipe: p,
            diffusion: None,
            relief: Some(Arc::new(Relief::decode(&read("coast.i16")).unwrap())),
        },
    )
    .unwrap();
    for (info, (id, heights)) in tiles.iter().zip(cached).rev() {
        let addr = serde_json::from_value(info.clone()).unwrap();
        let tile = again.page(addr).unwrap();
        assert_eq!(tile.id, id);
        assert_eq!(tile.height_m, heights);
    }
}

#[test]
fn reject_invalid_and_unavailable_inputs() {
    let p = mixed();
    assert!(Relief::decode(&[0; 16]).is_err());
    for recipe in [
        p,
        Recipe {
            radius_km: f64::NAN,
            detail_pct: 0,
            ..p
        },
        Recipe {
            coverage: 100,
            detail_pct: 0,
            ..p
        },
    ] {
        assert!(Planet::generate(
            4,
            Source {
                recipe,
                diffusion: None,
                relief: None
            }
        )
        .is_err());
    }
}

#[test]
fn no_detail_seams_and_parent_samples() {
    let recipe = Recipe {
        detail_pct: 0,
        ..mixed()
    };
    let t = Planet::generate(
        12,
        Source {
            recipe,
            diffusion: None,
            relief: None,
        },
    )
    .unwrap();
    assert!(t.observe([0.; 3], 0.).is_err());
    assert!(t.observe([1., 0., 0.], -1.).is_err());
    assert!(t
        .page(Address {
            face: 4,
            x: 0,
            z: 0,
            level: 17
        })
        .is_err());
    assert!(t
        .page(Address {
            face: 4,
            x: 1,
            z: 0,
            level: 16
        })
        .is_err());
    let weights = |face, x, z, extent| {
        let up = cube::direction(face, x as f64 / extent as f64, z as f64 / extent as f64);
        let w = t.observe(up.to_array(), 0.).unwrap().dry_materials();
        assert_eq!(w.map(u16::from).iter().sum::<u16>(), 255);
        assert_eq!(w[3], 0);
        w
    };
    for e in [64, 32768, 4194304] {
        for i in 0..=64 {
            let k = i * e / 64;
            assert_eq!(t.vertex(0, 0, k, e), t.vertex(4, e, k, e));
            assert_eq!(t.vertex(4, e, k, e), t.vertex(4, 64, i, 64));
            // Top of +X runs north-to-south along the right edge of +Y.
            assert_eq!(weights(0, k, 0, e), weights(2, e, e - k, e));
            assert_eq!(weights(0, k, 0, e), weights(0, i, 0, 64));
        }
    }
    let (wet, heights): (Vec<bool>, Vec<f32>) = t.boundary().unzip();
    assert_eq!(wet.len(), 8320);
    assert!(wet.contains(&true) && wet.contains(&false));
    assert!(heights.iter().all(|v| v.is_finite() && *v >= 0.));
}

#[test]
fn every_cube_edge_and_corner_has_one_direction() {
    // Count the occurrences of each boundary direction, including reversed
    // edges and corners shared by three faces.
    use std::collections::HashMap;
    let mut counts = HashMap::new();
    for f in 0..6 {
        for x in 0..=64 {
            for z in 0..=64 {
                if x != 0 && z != 0 && x != 64 && z != 64 {
                    continue;
                }
                let p = cube::direction(f, x as f64 / 64., z as f64 / 64.);
                let key = p.to_array().map(|v| if v == 0. { 0 } else { v.to_bits() });
                *counts.entry(key).or_insert(0) += 1;
            }
        }
    }
    assert_eq!(counts.len(), 12 * 63 + 8);
    assert_eq!(counts.values().filter(|&&v| v == 3).count(), 8);
    assert_eq!(counts.values().filter(|&&v| v == 2).count(), 12 * 63);
}

#[test]
fn regional_relief_respects_the_survey() {
    let owner = 10964399009835241353;
    let recipe = Recipe::from_body(owner, 3902.524, 0.66).unwrap();
    let t = Planet::generate(owner, Source::local(recipe).unwrap()).unwrap();
    let old = Recipe {
        relief_model: None,
        ..recipe
    };
    assert_ne!(old.terrain_id(), recipe.terrain_id());
    assert!(!serde_json::to_string(&old).unwrap().contains("reliefModel"));
    let conflict = Source {
        recipe: Recipe {
            detail_pct: 80,
            ..recipe
        },
        diffusion: None,
        relief: None,
    };
    assert!(matches!(
        Planet::generate(owner, conflict),
        Err(Invalid("select either procedural or sampled relief"))
    ));
    // A fixed filled basin on 704/p2. A change to the classifier must
    // not silently move this check to some other, still smooth site.
    let lat = 81.7147776_f64.to_radians();
    let lon = 168.1599456_f64.to_radians();
    for east_m in (-2048..=2048).step_by(16) {
        let angle = lon + f64::from(east_m) / (recipe.radius_km * 1000. * lat.cos());
        let up = V::new(lat.cos() * angle.sin(), lat.sin(), lat.cos() * angle.cos());
        let base = t.broad(up).0;
        assert!(base.height_m > 0.);
        assert_eq!(base.landforms.smooth_floor, 1.);
        for footprint in [0., 2., 16., 128., 480., 1000.] {
            let g = t.observe(up.to_array(), footprint).unwrap();
            assert_eq!(g.height_m, base.height_m);
            assert_eq!(g.dry_materials(), base.dry_materials());
        }
        assert_eq!(t.ground(up.to_array()).unwrap(), base.height_m as f32);
    }
    // The eroded margin has a measurable 16 m midpoint residual.
    let lat = 78.1869541_f64.to_radians();
    let lon = 28.8431833_f64.to_radians();
    let height = |east: i32| {
        let a = lon + f64::from(east) / (recipe.radius_km * 1000. * lat.cos());
        t.observe([lat.cos() * a.sin(), lat.sin(), lat.cos() * a.cos()], 0.)
            .unwrap()
            .height_m
    };
    let rms = ((-2040..=2040)
        .map(|i| (height(i) - 0.5 * (height(i - 8) + height(i + 8))).powi(2))
        .sum::<f64>()
        / 4081.)
        .sqrt();
    assert!((0.25..0.35).contains(&rms), "margin RMS {rms}");
    let mut counts = [0; 4];
    let mut energy = [0.; 4];
    for i in 0..16384 {
        let y = 1. - (i as f64 + 0.5) / 8192.;
        let r = (1. - y * y).sqrt();
        let (s, c) = (i as f64 * 2.39996323).sin_cos();
        let up = [s * r, y, c * r];
        let g = t.observe(up, 0.).unwrap();
        let h = t.observe(up, 1000.).unwrap().height_m;
        assert_eq!(h, t.broad(V::from_array(up)).0.height_m);
        assert_eq!(h > 0., g.height_m > 0.);
        let done = t.ground(up).unwrap();
        assert_eq!(done, if h <= 0. { h } else { g.height_m.max(0.01) } as f32);
        let f = g.landforms;
        let index = if h <= 0. || f.smooth_floor == 1. {
            assert_eq!(g.height_m, h);
            usize::from(h > 0.)
        } else if f.ridge > 0.9 && f.smooth_floor < 0.1 {
            2
        } else {
            3
        };
        energy[index] += (g.height_m - h).powi(2);
        counts[index] += 1;
    }
    eprintln!("water, smooth floors, ridges, other {counts:?}");
    assert!(counts.into_iter().all(|n| n > 0));
    let mean_square = |i: usize| energy[i] / f64::from(counts[i]);
    assert!(mean_square(2) > mean_square(3) && mean_square(3) > 0.);
    for i in 0..=64 {
        let k = i * 65536;
        assert_eq!(t.vertex(0, 0, k, 4194304), t.vertex(4, 64, i, 64));
    }
}

#[test]
fn deposit_is_cut_only_where_supplied_and_preserves_the_regional_field() {
    let owner = 5137668740606745166;
    let base = Recipe::from_body(owner, 7366.724, 0.12).unwrap();
    let cut = |axis| Recipe {
        relief_model: Some(ReliefModel::Excavated(axis)),
        ..base
    };
    let p = cut([168, 29, -458]);
    assert_ne!(p.terrain_id(), cut([168, 29, 458]).terrain_id());
    assert_eq!(
        p,
        serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap()
    );
    assert!(Planet::generate(owner, Source::local(cut([0; 3])).unwrap()).is_err());
    let terrain = Planet::generate(owner, Source::local(p).unwrap()).unwrap();
    let mut evidence = [false; 3];
    for i in 0..=600 {
        let t = i as f64 / 600.;
        let a = mix(-2.9878669, -3., t).to_radians();
        let b = mix(69.980685, 70., t).to_radians();
        let up = V::new(a.cos() * b.sin(), a.sin(), a.cos() * b.cos());
        let broad = terrain.broad(up).0;
        let g = terrain.observe(up.to_array(), 0.).unwrap();
        assert_eq!(g.dry_materials().map(u16::from).iter().sum::<u16>(), 255);
        assert_eq!(
            terrain.observe(up.to_array(), 1000.).unwrap().height_m,
            broad.height_m
        );
        let e = g.landforms.excavation.unwrap();
        assert!(g.height_m > 0. && e.talus_m <= e.removed_m && e.removed_m <= 240.);
        evidence[0] |= e.removed_m > 200.;
        evidence[1] |= e.talus_m > 1.;
        evidence[2] |= e.removed_m < 1. && e.exposure > 0.5;
    }
    assert!(evidence.into_iter().all(|e| e));
}

#[test]
#[ignore = "run tests/diffusion.mjs on a generated Planet Lab survey"]
fn compare_diffusion() {
    let path = std::env::var_os("PLANET_DIFFUSION_REFERENCE").unwrap();
    let file = std::fs::read(path).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&file).unwrap();
    let mut p: Recipe = serde_json::from_value(doc["recipe"].clone()).unwrap();
    let owner = doc["owner"].as_str().unwrap().parse().unwrap();
    let baseline = Planet::generate(owner, Source::local(p).unwrap()).unwrap();
    p.relief_model = Some(ReliefModel::Diffusion);
    let t = Planet::generate(owner, Source::local(p).unwrap()).unwrap();
    assert_ne!(t.id(), baseline.id());
    assert!(t.boundary().eq(baseline.boundary()));
    let points = doc["points"].as_array().unwrap();
    let mut worst = [0.0_f64; 2];
    for (i, point) in points.iter().enumerate() {
        let up = serde_json::from_value(point[0].clone()).unwrap();
        let error = (f64::from(t.ground(up).unwrap()) - point[1].as_f64().unwrap()).abs();
        let group = usize::from(i >= 6 * 17 * 17);
        worst[group] = worst[group].max(error);
    }
    eprintln!(
        "{} samples, max difference [globe, region] in m {worst:?}",
        points.len()
    );
    for i in 0..=64 {
        assert_eq!(t.vertex(0, 0, i * 65536, 4194304), t.vertex(4, 64, i, 64));
    }
    assert!(worst.into_iter().all(|m| m < 0.001));
}

#[test]
fn rotated_owner_pages_and_resolved_detail() {
    let owner = 5137668740606745166;
    let recipe = Recipe::from_body(owner, 7366.724, 0.12).unwrap();
    let generate = || Planet::generate(owner, Source::local(recipe).unwrap()).unwrap();
    let terrain = generate();
    let east = Address {
        face: 0,
        x: 32768,
        z: 0,
        level: 0,
    };
    let north = Address {
        face: 2,
        x: 65535,
        z: 32767,
        level: 0,
    };
    let a = terrain.page(east).unwrap();
    let b = terrain.page(north).unwrap();
    let parent = terrain
        .page(Address {
            level: 1,
            x: 16384,
            ..east
        })
        .unwrap();
    for i in 0..65 {
        assert_eq!(a.height_m[i], b.height_m[(64 - i) * 65 + 64]);
        if i % 2 == 0 {
            assert_eq!(a.height_m[i], parent.height_m[i / 2]);
        }
    }
    // The other orientation is the -X/+Y edge flown on 9354/p6.
    let west = terrain.page(Address { face: 1, ..east }).unwrap();
    let polar = terrain
        .page(Address {
            x: 0,
            z: 32768,
            ..north
        })
        .unwrap();
    for i in 0..65 {
        assert_eq!(west.height_m[i], polar.height_m[i * 65]);
    }
    // Explicitly discard all survey state before a reversed query.
    drop(terrain);
    let terrain = generate();
    for original in [polar, west, b, a] {
        let repeated = terrain.page(original.address).unwrap();
        assert_eq!(original.id, repeated.id);
        assert_eq!(original.height_m, repeated.height_m);
    }
    let parent: Vec<_> = terrain.watersheds().unwrap().collect();
    let forcing: Vec<_> = terrain.boundary().collect();
    let mut changed = 0;
    for site in parent.iter().step_by(257) {
        let near = terrain.observe(site.center, 0.).unwrap();
        let filtered = terrain.observe(site.center, 90.).unwrap();
        assert_eq!(filtered.height_m as f32, site.height_m);
        assert_eq!(near.height_m > 0., filtered.height_m > 0.);
        if (near.height_m - filtered.height_m).abs() > 0.01 {
            changed += 1;
        }
    }
    assert!(changed > 0);
    assert!(terrain.watersheds().unwrap().eq(parent));
    assert!(terrain.boundary().eq(forcing));
    eprintln!("65 vertices on each of two rotated seams, 33 shared parent samples, {changed} regional sites with resolved detail");
}
