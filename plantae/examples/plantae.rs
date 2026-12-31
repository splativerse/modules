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
        sample::<plantae::prototype::Prototype>(json!({"habit":"Spreading","variant":1})),
        sample::<plantae::provider::Meadow>(json!({"moisture":0.6})),
        sample::<plantae::grass::GrassEnvelope>(json!({"moisture":0.3,"form":"Buffalograss"})),
    ])
}
