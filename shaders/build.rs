// Compile the native compute stages only. Preview shaders have their own renderer.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=SPLAT_STUDIES");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut stages = String::from("&[\n");
    if let Some(root) = env::var_os("SPLAT_STUDIES").filter(|path| !path.is_empty()) {
        let root = PathBuf::from(root)
            .canonicalize()
            .expect("Studies checkout");
        for (dir, target, kernels) in [
            (
                "vulkan",
                "vulkan1.1",
                "claims surface volume hydros field acoustics planet",
            ),
            (
                "plantae/vulkan",
                "vulkan1.3",
                "bounds buds environment expand finish forms grow lichen litter palm roots",
            ),
        ] {
            let plant = dir == "plantae/vulkan";
            let dir = root.join(dir);
            for entry in fs::read_dir(&dir).expect("Studies shaders") {
                let path = entry.unwrap().path();
                if matches!(
                    path.extension().and_then(|x| x.to_str()),
                    Some("glsl" | "h")
                ) {
                    println!("cargo:rerun-if-changed={}", path.display());
                }
            }
            for name in kernels.split_whitespace() {
                let src = dir.join(format!("{name}.comp"));
                println!("cargo:rerun-if-changed={}", src.display());
                // Older Studies checkouts predate the Planet Lab kernel name.
                if name == "planet" && !src.try_exists().expect("checking planet.comp") {
                    continue;
                }
                let path = out.join(format!("{name}.comp.spv"));
                assert!(
                    Command::new("glslc")
                        .arg(format!("--target-env={target}"))
                        .arg(&src)
                        .arg("-o")
                        .arg(&path)
                        .status()
                        .expect("glslc")
                        .success(),
                    "compiling {name}"
                );
                assert!(
                    Command::new("spirv-val")
                        .args(["--target-env", target])
                        .arg(&path)
                        .status()
                        .expect("spirv-val")
                        .success(),
                    "validating {name}"
                );
                let family = if plant { "plantae" } else { name };
                stages.push_str(&format!("Stage {{ family: {family:?}, name: {name:?}, target: {target:?}, code: include_bytes!({path:?}) }},\n"));
            }
        }
    }
    stages.push(']');
    fs::write(out.join("stages.rs"), stages).unwrap();
}
