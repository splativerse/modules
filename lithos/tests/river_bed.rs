use lithos::field::{Decision, Habitat, Material, RiverBed, SkippedFines};
use splat_provider::{Invalid, Provider};
use std::f64::consts::PI;

const RIVER: Habitat = Habitat {
    side_m: 1.0,
    available_m2: 1.0,
    wet_share: 0.0,
    source_mm: 200.0,
    counts: [2, 1, 2],
    sorting: 0.55,
    form: 0.32,
    basalt_share: 0.42,
    exposure: 0.93,
    transport: 0.98,
};

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
}

#[test]
fn river_study_draws_and_ground_mix() {
    // aa54ea8 field.js River boulder bar. Omit the centre before bedSurfaces.
    use Material::{Basalt, Granite};
    let bed = RiverBed::generate(1729, RIVER).unwrap();
    let expected = [
        (
            126.28086108168694,
            43.443342158570886,
            5.43193778365769,
            Granite,
        ),
        (
            159.77835755624693,
            36.78133646771312,
            4.920579099287369,
            Basalt,
        ),
        (
            58.45289508578727,
            19.362844637595117,
            3.6430912130520485,
            Granite,
        ),
        (
            10.371749003923794,
            23.27500999160111,
            1.7674281684089328,
            Basalt,
        ),
        (
            10.421646855502372,
            39.451761960051954,
            4.15525395084585,
            Granite,
        ),
    ];
    assert_eq!(bed.trials.len(), expected.len());
    for (stone, (mm, form, yaw, material)) in bed.trials.iter().zip(expected) {
        assert_eq!(stone.decision, Decision::Admitted);
        close(stone.radius_m * 2000.0, mm);
        close(stone.form * 100.0, form);
        close(stone.yaw_rad, yaw);
        assert_eq!(stone.material, material);
    }
    let [granite, basalt] = bed.sediment.as_slice() else {
        panic!("expected two materials")
    };
    assert_eq!((granite.material, granite.count), (Granite, 3));
    assert_eq!((basalt.material, basalt.count), (Basalt, 2));
    close(granite.fines_share, 0.17482677053545365);
    close(granite.gravel_share, 0.25684426782369113);
    close(basalt.fines_share, 0.2301732294645464);
    close(basalt.gravel_share, 0.33815573217630884);
}

#[test]
fn study_grain_floor_and_large_block_cap() {
    let sand = Habitat {
        source_mm: 0.24,
        sorting: 0.0,
        ..RIVER
    };
    let bed = RiverBed::generate(7, sand).unwrap();
    close(bed.trials[2].radius_m * 2000.0, 0.08916916837656703);
    close(bed.trials[3].radius_m * 2000.0, 0.0625);
    let blocks = Habitat {
        source_mm: 64000.0,
        side_m: 100.0,
        available_m2: 10000.0,
        sorting: 1.0,
        ..RIVER
    };
    let bed = RiverBed::generate(42, blocks).unwrap();
    close(bed.trials[3].radius_m * 2000.0, 237.9149850621854);
    close(bed.trials[1].rounding, 0.8726881024295848);
    close(bed.trials[1].fracture_relief, 0.025169293428459083);
}

#[test]
fn coarse_ground_stays_fixed_when_fines_are_skipped_or_added() {
    let mut site = RIVER;
    site.counts[2] = 0;
    let coarse = RiverBed::generate(1729, site).unwrap();
    site.counts[2] = 360;
    let dry = RiverBed::generate(1729, site).unwrap();
    assert_eq!(dry, RiverBed::generate(1729, site).unwrap());
    site.wet_share = 0.95;
    let wet = RiverBed::generate(1729, site).unwrap();
    site.wet_share = 0.0;
    site.available_m2 = coarse.occupied_m2 + 1e-8;
    let full = RiverBed::generate(1729, site).unwrap();
    assert_eq!(dry.trials.len(), 363);
    assert_eq!(&dry.trials[..3], coarse.trials);
    assert_eq!(wet.trials, coarse.trials);
    assert_eq!(full.trials, coarse.trials);
    assert_eq!(wet.skipped_fines, Some(SkippedFines::Saturated(360)));
    assert_eq!(
        full.skipped_fines,
        Some(SkippedFines::InsufficientArea(360))
    );
    assert_eq!(full.sediment, coarse.sediment);

    site.available_m2 = coarse.occupied_m2 + PI * dry.trials[3].radius_m.powi(2);
    let one_more = RiverBed::generate(1729, site).unwrap();
    assert_eq!(one_more.trials, &dry.trials[..4]);
    assert_eq!(
        one_more.skipped_fines,
        Some(SkippedFines::InsufficientArea(359))
    );
}

#[test]
fn only_admitted_disks_contribute_to_sediment() {
    let site = Habitat {
        counts: [24, 96, 20],
        available_m2: 0.18,
        ..RIVER
    };
    let bed = RiverBed::generate(u64::MAX, site).unwrap();
    let mut count = 0;
    let mut occupied = 0.0;
    for (i, stone) in bed.trials.iter().enumerate() {
        if stone.decision == Decision::Admitted {
            count += 1;
            occupied += PI * stone.radius_m.powi(2);
            assert!(bed.trials[..i]
                .iter()
                .all(|b| b.decision != Decision::Admitted
                    || (b.x - stone.x).hypot(b.y - stone.y) >= b.radius_m + stone.radius_m));
        }
    }
    assert!(bed
        .trials
        .iter()
        .any(|s| matches!(s.decision, Decision::Occupied(_))));
    assert!(bed
        .trials
        .iter()
        .any(|s| s.decision == Decision::InsufficientArea));
    assert!(occupied <= site.available_m2);
    assert_eq!(bed.sediment.iter().map(|p| p.count).sum::<usize>(), count);
    close(bed.occupied_m2, occupied);
    close(bed.sediment.iter().map(|p| p.occupied_m2).sum(), occupied);
    let empty = RiverBed::generate(
        7,
        Habitat {
            available_m2: 0.0,
            ..site
        },
    )
    .unwrap();
    assert!(empty.sediment.is_empty());
    assert_eq!(empty.occupied_m2, 0.0);
}

#[test]
fn malformed_habitat_is_rejected() {
    let invalid = |site, name| assert_eq!(RiverBed::generate(0, site), Err(Invalid(name)));
    invalid(
        Habitat {
            counts: [2, 1, 361],
            ..RIVER
        },
        "counts",
    );
    invalid(
        Habitat {
            side_m: 0.1,
            ..RIVER
        },
        "side_m",
    );
    invalid(
        Habitat {
            available_m2: 2.0,
            ..RIVER
        },
        "available_m2",
    );
    invalid(
        Habitat {
            source_mm: 0.01,
            ..RIVER
        },
        "source_mm",
    );
    invalid(
        Habitat {
            sorting: f64::NAN,
            ..RIVER
        },
        "sorting",
    );
}
