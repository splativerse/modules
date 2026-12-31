use splat_provider_dev::{json, sample};

fn main() -> std::process::ExitCode {
    splat_provider_dev::main(&[
        sample::<botanist::provider::RootTrials>(json!({
            "moisture":0.6,"density":0.8,"tuft_radius_m":0.04,"flower_radius_m":0.02
        })),
        sample::<botanist::prairie::GrassRepeats>(json!({
            "side_m":1.0,"density":0.5,"founders":[{"id":1,"x":0,"y":0,"reach_m":0.8,"water":0.7}]
        })),
    ])
}
