mod stand;
use splat_provider_dev::{json, sample};

fn main() -> std::process::ExitCode {
    if std::env::args().nth(1).as_deref() == Some("stand") {
        return match stand::run() {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                std::process::ExitCode::FAILURE
            }
        };
    }
    splat_provider_dev::main(&[
        sample::<plantae::foliage::Foliage>(json!({
            "foliage":"Automatic", "extension":"Upright", "stature":18, "support":90, "blade":18,
            "habit":82, "water":0.65, "submerged":0, "reach":12
        })),
        sample::<plantae::prototype::Prototype>(json!({"habit":"Spreading","variant":1})),
        sample::<plantae::provider::Meadow>(json!({"moisture":0.6})),
        sample::<plantae::provider::TallMeadow>(json!({"moisture":0.85})),
        sample::<plantae::grass::GrassEnvelope>(json!({"moisture":0.3,"form":"Buffalograss"})),
    ])
}
