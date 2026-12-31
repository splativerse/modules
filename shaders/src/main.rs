use splat_shaders::{catalogue, STAGES};
use std::{env, fs, path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "list" => println!("{}", catalogue()),
        [cmd, dir] if cmd == "export" => {
            if STAGES.is_empty() {
                return Err("build with SPLAT_STUDIES set to the Studies checkout".into());
            }
            let dir = Path::new(dir);
            fs::create_dir(dir)?;
            for stage in STAGES {
                fs::write(dir.join(format!("{}.comp.spv", stage.name)), stage.code)?;
            }
            fs::write(
                dir.join("index.json"),
                serde_json::to_vec_pretty(&catalogue())?,
            )?;
        }
        _ => return Err("usage: splat-shaders list | export NEW_DIRECTORY".into()),
    }
    Ok(())
}
