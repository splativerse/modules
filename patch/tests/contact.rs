//! Headless contacts between independent providers. No asset paths from the graph.
use serde_json::Value;

#[test]
fn keep_authored_finishes() {
    let attachment: Value = serde_json::from_str(include_str!(
        "../../structures/examples/marker/attachment.json"
    ))
    .unwrap();
    let source: Value = serde_json::from_str(include_str!(
        "../../structures/examples/marker/finishes.json"
    ))
    .unwrap();
    let materials = include_str!("../../structures/examples/marker/marker.mtl");
    let asset = source["asset"].as_str().unwrap();
    assert_eq!(asset, attachment["scene"]["asset"]);
    let finishes = source["finishes"].as_array().unwrap();
    assert_eq!(finishes.len(), 2);
    for row in finishes {
        let name = row["name"].as_str().unwrap();
        assert!(materials
            .lines()
            .any(|line| line.strip_prefix("newmtl ") == Some(name)));
        let id = format!("{asset}/{name}");
        let original = row["roughness"].as_f64().unwrap();
        for moisture in [None, Some(0.), Some(1.)] {
            let result =
                materia::resolve(&id, original, moisture, row["locked"].as_bool().unwrap());
            assert_eq!(result.origin, id);
            assert_eq!(result.roughness, original);
            assert!(result.locked);
        }
    }
}

#[test]
fn same_boulder_two_media() {
    let (mass, volume) = lithos::ice_boulder(0.5, 917.);
    let in_liquid = |density| materia::buoyancy(mass, Some(volume), density, 9.81);
    let water = in_liquid(Some(1000.));
    let methane = in_liquid(Some(422.));
    assert_eq!(water.outcome, "floats");
    assert!((water.submerged_fraction.unwrap() - 0.917).abs() < 1e-12);
    assert_eq!(methane.outcome, "sinks");
    assert_eq!(in_liquid(None).outcome, "unknown");
    assert_eq!(
        materia::buoyancy(mass, None, Some(1000.), 9.81).outcome,
        "unknown"
    );
}
