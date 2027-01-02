use splat_provider_dev::{json, sample};

fn main() -> std::process::ExitCode {
    splat_provider_dev::main(&[
        sample::<botanist::lineage::Lineages>(json!({"world_id":"garden","revision":"1"})),
        sample::<botanist::cover::Cover>(json!({
            "site":{"metres":[0,0,0],"width_m":8,"temperature_k":294,"moisture":0.65,
                    "light_w_m2":180,"rooting":0.8},
            "species":[{"id":"founder","spatial_key":"42","canopy":false,"temperature_k":290,
                        "moisture":0.6,"light_half_w_m2":40,"prevalence":1}]
        })),
        sample::<botanist::community::Community>(json!({
            "moisture":0.065,"rooting":1.0,"light":200.0,"liquid":1.0,"established":true,"temperature_k":294.0
        })),
        sample::<botanist::sward::Sward>(json!({
            "moisture":0.06,"ground":0.13,"canopy":0.01
        })),
        sample::<botanist::provider::RootTrials>(json!({
            "moisture":0.6,"density":0.8,"tuft_radius_m":0.04,"flower_radius_m":0.02
        })),
        sample::<botanist::understory::ShortGrass>(json!({
            "moisture":0.6,"density":0.8,"radius_m":0.02
        })),
        sample::<botanist::prairie::GrassRepeats>(json!({
            "side_m":1.0,"density":0.5,"founders":[{"id":1,"x":0,"y":0,"reach_m":0.8,"water":0.7}]
        })),
    ])
}
