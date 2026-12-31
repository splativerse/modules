use splat_provider_dev::{json, sample};
fn main() -> std::process::ExitCode {
    splat_provider_dev::main(&[
        sample::<life::Occurrence>(
            json!({"world_id":"garden","eligible":true,"age_gyr":4.5,"minimum_age_gyr":0.5,"fraction":0.5}),
        ),
        sample::<life::Lineages>(json!({"world_id":"garden","revision":"1"})),
    ])
}
