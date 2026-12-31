use splat_provider_dev::{json, sample};

fn main() -> std::process::ExitCode {
    splat_provider_dev::main(&[
        sample::<plantae::provider::Meadow>(json!({"moisture":0.6})),
        sample::<plantae::grass::GrassEnvelope>(json!({"moisture":0.3,"form":"Buffalograss"})),
    ])
}
