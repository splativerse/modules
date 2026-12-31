use materia::tiling::patch_samples;
use std::f64::consts::TAU;

#[test]
fn both_triangles_match_the_study() {
    // Direct patchSamples output from studies aa54ea8, in the original vertex order.
    for (x, z, tile, seed, expected) in [
        (
            -0.3,
            0.2,
            1.0,
            1729,
            [
                [0.697467041015625, 1.2677947998046875, 0.07629339532606973],
                [1.1173583984375, 1.0085174560546875, 0.7365449057792541],
                [0.3729736328125, 0.96275634765625, 0.18716169889467613],
            ],
        ),
        (
            3.6,
            -2.85,
            1.25,
            u32::MAX,
            [
                [
                    3.7068890380859374,
                    -1.4424145507812502,
                    0.0014138655413501176,
                ],
                [3.9683026123046874, -0.8334973144531252, 0.8810486902497795],
                [3.791468505859375, -1.0401776123046877, 0.11753744420887044],
            ],
        ),
    ] {
        let taps = patch_samples(x, z, tile, seed, true).unwrap();
        assert_eq!(taps.taps().len(), 3);
        for (tap, [u, v, weight]) in taps.taps().iter().zip(expected) {
            assert_eq!((tap.u, tap.v), (u, v));
            assert!((tap.weight - weight).abs() < 1e-12);
        }
        assert_eq!(taps.dominant(), &taps.taps()[1]);
    }
}

#[test]
fn channels_share_coordinates_and_discrete_ties_keep_the_first_tap() {
    let grid = patch_samples(-1.0, 2.0, 2.0, 1729, false).unwrap();
    assert_eq!(grid.taps().len(), 1);
    assert_eq!(grid.blend(|u, v| [u, v, u * v]), [0.0, 1.5, 0.0]);
    let world = patch_samples(-0.3, 0.2, 1.0, 1729, true).unwrap();
    let expected = [0.9460031437460225, 1.0197338781493446, 0.9646629660664086];
    for (value, reference) in world.blend(|u, v| [u, v, u * v]).into_iter().zip(expected) {
        assert!((value - reference).abs() < 1e-12);
    }
    let tie = patch_samples(0.5 / 1.35, 0.0, 1.0, 1, true).unwrap();
    assert_eq!(tie.dominant().weight, 0.5);
    assert_eq!(tie.dominant(), &tie.taps()[0]);
}

fn signal(x: f64, z: f64, world: bool) -> f64 {
    patch_samples(x, z, 1.0, 1729, world)
        .unwrap()
        .blend(|u, v| [(u * TAU).sin() * (v * TAU).cos()])[0]
}

#[test]
fn seams_and_tile_scale_match_tiling_tests() {
    // Cross the diagonal inside a cell, where both shared vertices contribute.
    let z = 3.375 / 1.55884572681;
    let x = -1.375 / 1.35 + z * 0.57735026919;
    assert!((signal(x - 1e-7, z, true) - signal(x + 1e-7, z, true)).abs() < 1e-5);
    for x in [-1e5, -20.0 / 1.35, 0.0, 1.0 / 1.35, 1e5] {
        for seed in [0, u32::MAX] {
            let taps = patch_samples(x, 0.0, 1.0, seed, true).unwrap();
            assert!(taps.taps().iter().all(|tap| tap.weight >= 0.0));
            assert!((taps.blend(|_, _| [1.0])[0] - 1.0).abs() < 1e-10);
            assert_eq!(taps, patch_samples(2.0 * x, 0.0, 2.0, seed, true).unwrap());
        }
        assert!((signal(x - 1e-7, 0.0, true) - signal(x + 1e-7, 0.0, true)).abs() < 1e-5);
        assert!((signal(x, -1e-7, true) - signal(x, 1e-7, true)).abs() < 1e-5);
    }
}

#[test]
fn one_tile_correlation_matches_the_study_transect() {
    for (world, reference) in [(false, 1.0), (true, 0.03167796048174956)] {
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for i in 0..8192 {
            let x = f64::from(i) / 8.0 - 512.0;
            let z = 0.3 * (x * 0.1).sin();
            let a = signal(x, z, world);
            let b = signal(x + 1.0, z, world);
            xy += a * b;
            xx += a * a;
            yy += b * b;
        }
        let similarity = xy / (xx * yy).sqrt();
        assert!((similarity - reference).abs() < 1e-10, "{similarity}");
    }
}

#[test]
fn invalid_scale_or_coordinates_have_no_samples() {
    for world in [false, true] {
        for tile in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            assert!(patch_samples(0.0, 0.0, tile, 0, world).is_none());
        }
        assert!(patch_samples(f64::NAN, 0.0, 1.0, 0, world).is_none());
        assert!(patch_samples(0.0, f64::INFINITY, 1.0, 0, world).is_none());
    }
    assert!(patch_samples(1e20, 0.0, 1.0, 0, true).is_none());
}

#[test]
fn rotated_sampler_matches_studies_and_preserves_grid_mode() {
    use materia::tiling::rotated_samples;
    // Studies 572616e, materials/tiling.js patchSamples, worldSampler 2.
    let patch = rotated_samples(-0.3, 0.2, 1., 263056, true).unwrap();
    let expected = [
        [1.3165224298616802, 0.3241935851112454, 0.11371035230742023],
        [0.18024550382870314, 0.3781347842900877, 0.8787169413800511],
        [
            0.26343191612202516,
            -0.30875730662741036,
            0.007572706312528632,
        ],
    ];
    for (tap, [u, v, w]) in patch.taps().iter().zip(expected) {
        assert!((tap.u - u).abs() < 1e-12 && (tap.v - v).abs() < 1e-12);
        assert!((tap.weight - w).abs() < 1e-12);
        assert!(tap.rotation_rad.abs() <= 0.86);
    }
    assert_eq!(
        rotated_samples(-0.3, 0.2, 1., 263056, false),
        patch_samples(-0.3, 0.2, 1., 263056, false)
    );
    assert!(rotated_samples(f64::MAX, 0., 1., 1, true).is_none());
}
