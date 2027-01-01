use atmos::Climate;
fn other_world() -> Climate {
    Climate {
        seed: 311,
        gravity: 7.1,
        pressure_hpa: 910.,
        temperature_c: 17.,
        humidity: 63.,
        jet: -0.7,
        bands: 1.5,
        eddies: 9,
        spin: 0.8,
        projection_pct: 20.,
    }
}
#[test]
fn cold_seek_and_inputs() {
    let climate = other_world();
    let at = |tick| climate.generate(4_200_000., tick).unwrap();
    let a = at(24);
    let b = at(1_000_001);
    let c = at(24);
    assert_ne!(a.air, b.air);
    assert_eq!(a.air, c.air);
    assert_eq!(a.history, c.history);
    assert_eq!(a.daily_c, c.daily_c);
    assert_ne!(a.daily_c, b.daily_c);
    let start = at(0);
    let next = at(1);
    for (i, t) in start.daily_c.iter().enumerate() {
        assert_eq!(*t, start.air[i][3]);
        assert!((next.daily_c[i] - 0.5 * (*t + next.air[i][3])).abs() < 1e-5);
    }
    let seeded = Climate {
        seed: 312,
        ..climate
    }
    .generate(4_200_000., 24)
    .unwrap();
    assert_ne!(seeded.air, a.air);
    assert!(Climate {
        pressure_hpa: 0.,
        ..climate
    }
    .generate(4_200_000., 0)
    .is_none());
    assert!(at(0).history.iter().flatten().all(|v| *v == [0.; 3]));
}
#[test]
#[ignore = "run atmos/tests/flow.mjs first"]
fn compare_flow() {
    let root = std::path::PathBuf::from(std::env::var_os("ATMOS_REFERENCE").unwrap());
    for tick in [0, 23, 24, 31, 32, 1_000_001] {
        let wind = other_world().generate(4_200_000., tick).unwrap();
        let data = std::fs::read(root.join(format!("{tick}.bin"))).unwrap();
        let all = wind
            .air
            .iter()
            .flatten()
            .chain(wind.daily.iter().flatten())
            .chain(wind.history.iter().flatten().flatten());
        let mut max = 0f64;
        let mut n = 0;
        for (&value, word) in all.zip(data.as_chunks::<4>().0) {
            let diff = (value as f64 - f32::from_le_bytes(*word) as f64).abs();
            assert!(diff.is_finite());
            max = max.max(diff);
            n += 4;
        }
        assert_eq!(n, 8320 * 36 * 4);
        assert_eq!(data.len(), n);
        eprintln!("tick {tick} maximum absolute error {max}");
        assert!(max < 1e-5);
    }
}

#[test]
fn rotation_changes_weather_without_reseeding() {
    let body = atmos::BodyClimate {
        gravity: 7.1,
        pressure_bar: 0.91,
        warmth_k: 290.15,
        day_hours: 24.,
        tilt_deg: 12.,
    };
    let climate = body.resolve(311, 4200.).unwrap();
    let fast = atmos::BodyClimate {
        day_hours: 12.,
        ..body
    }
    .resolve(311, 4200.)
    .unwrap();
    let reverse = atmos::BodyClimate {
        tilt_deg: 168.,
        ..body
    }
    .resolve(311, 4200.)
    .unwrap();
    assert_eq!(fast.seed, climate.seed);
    assert_eq!(reverse.seed, climate.seed);
    assert!(fast.bands > climate.bands && fast.eddies > climate.eddies);
    assert_eq!(reverse.jet, -climate.jet);
    assert_eq!(reverse.spin, -climate.spin);
    let flow = |c: Climate| c.generate(4_200_000., 64).unwrap().air;
    assert_ne!(flow(fast), flow(climate));
    assert_ne!(flow(reverse), flow(climate));
    assert!(atmos::BodyClimate {
        day_hours: 0.,
        ..body
    }
    .resolve(311, 4200.)
    .is_none());
}
