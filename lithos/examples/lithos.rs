use splat_provider_dev::{json, sample};

fn main() -> std::process::ExitCode {
    splat_provider_dev::main(&[
        sample::<lithos::surface::Granite>(json!({"reflectance":[0.27,0.21,0.15],"exposure":0.3})),
        sample::<lithos::provider::FragmentTrials>(json!({"mineral_share":0.2,"wet_share":0.1})),
        sample::<lithos::field::RiverBed>(json!({
            "side_m":1,"available_m2":0.4,"wet_share":0.4,"source_mm":240,
            "counts":[1,2,3],"sorting":0.6,"form":0.2,"basalt_share":0.25,"exposure":0.4,"transport":0.7
        })),
    ])
}
