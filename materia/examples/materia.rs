use splat_provider_dev::{json, sample};

fn main() -> std::process::ExitCode {
    splat_provider_dev::main(&[
        sample::<materia::provider::Wetting>(json!({
            "origin":"ground.non-ice.v1","roughness":0.94,"moisture":0.07,"locked":false
        })),
        sample::<materia::provider::Tiles>(
            json!({"x_m":-0.3,"z_m":0.2,"tile_m":1,"world":true,"world_sampler":2}),
        ),
    ])
}
