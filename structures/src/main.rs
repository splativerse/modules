//! Compose one authored surface scene with an existing projection provider.
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attachment {
    seed: u64,
    scene: Value,
    assets: BTreeMap<String, PathBuf>,
    terrain: Option<String>,
    ground_radius_m: Option<f64>,
    #[serde(default)]
    yaw: f64,
    #[serde(default = "unit")]
    scale: f64,
}

fn unit() -> f64 {
    1.0
}

fn field<'a>(node: &'a Value, key: &str) -> Result<&'a str> {
    node[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing {key}").into())
}

fn asset_path(root: &Path, relative: &Path) -> Result<PathBuf> {
    let file = root.join(relative).canonicalize()?;
    if relative.is_absolute()
        || !file.starts_with(root)
        || !file.is_file()
        || file
            .to_str()
            .is_none_or(|s| s.contains(['"', '\\']) || s.chars().any(char::is_control))
    {
        return Err("expected a local include inside the attachment directory".into());
    }
    Ok(file)
}

// A provider can start writing before it has consumed the entire catalogue.
fn request(command: &mut Command, input: &[u8]) -> Result<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stdin.take().unwrap();
    std::thread::scope(|scope| -> Result<_> {
        let writer = scope.spawn(move || pipe.write_all(input));
        let out = child.wait_with_output()?;
        if !out.status.success() {
            return Err(format!("{:?} returned {}", command.get_program(), out.status).into());
        }
        writer.join().unwrap()?;
        Ok(out.stdout)
    })
}

impl Attachment {
    fn graph(&self, input: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut selected = false;
        let mut duplicate = false;
        for row in serde_json::Deserializer::from_slice(input).into_iter::<Value>() {
            let row = row?;
            selected |= row["kind"] == "star" && row["seed"] == self.seed;
            duplicate |= row["id"] == self.scene["id"];
        }
        if !selected {
            return Ok(None);
        }
        if duplicate || self.scene["kind"] != "scene" || field(&self.scene, "id")?.starts_with('-')
        {
            return Err("expected a new, named scene".into());
        }
        let mut scene = self.scene.clone();
        if scene.get("ground-radius").is_some() {
            return Err("supply ground_radius_m in asset metres on the attachment".into());
        }
        if let Some(radius) = self.ground_radius_m {
            let placed = radius * self.scale;
            if !(1e-4..=1e4).contains(&self.scale) || !placed.is_finite() || placed <= 0. {
                return Err("invalid ground radius or scale".into());
            }
            for key in ["latitude", "longitude", "height"] {
                scene[key]
                    .as_f64()
                    .ok_or("ground reservation requires geographic coordinates")?;
            }
            scene["ground-radius"] = json!(placed);
        }
        let mut graph = input.to_vec();
        graph.push(b'\n');
        serde_json::to_writer(&mut graph, &scene)?;
        graph.push(b'\n');
        Ok(Some(graph))
    }

    fn placement(&self, pose: &Value) -> Result<String> {
        let scene = &self.scene;
        if field(pose, "frame")? != field(scene, "id")?
            || field(pose, "parent")? != field(scene, "parent")?
            || field(pose, "asset")? != field(scene, "asset")?
        {
            return Err("resolved a different attachment".into());
        }
        if let Some(expected) = &self.terrain {
            if pose["shoreline"]["terrain"] != *expected {
                return Err("terrain unavailable or changed since asset preparation".into());
            }
        }
        let axis = |key: &str, min: f64, max: f64| {
            pose["anchor"][key]
                .as_f64()
                .filter(|v| (min..=max).contains(v))
                .ok_or_else(|| format!("expected a geographic scene with valid {key}"))
        };
        let lat = axis("latitudeDeg", -90., 90.)?;
        let lon = axis("longitudeDeg", -180., 180.)?;
        let height = axis("heightM", -1e7, 1e8)?;
        if !(-360.0..=360.0).contains(&self.yaw) || !(1e-4..=1e4).contains(&self.scale) {
            return Err("invalid yaw or scale".into());
        }
        Ok(format!(
            "(placement-origin {lat} {lon} {height} {} {})",
            self.yaw, self.scale
        ))
    }
}

fn project(scene: &str, placement: &str, include: &Path) -> Result<String> {
    // A second planet form adds only previously unspecified fields. Leave
    // the base projection (including sky, weather and camera) byte-for-byte intact.
    let occupied = ["(instance ", "(lamp ", "(clear "];
    if scene.contains("(placement-origin ")
        || scene.contains("(ground off)")
        || scene.lines().any(|line| {
            occupied
                .iter()
                .any(|prefix| line.trim_start().starts_with(prefix))
        })
    {
        return Err("expected an unoccupied surface placement frame".into());
    }
    Ok(format!(
        "{scene}\n(planet {placement})\n(include \"{}\")\n",
        include.display()
    ))
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let inspect = args == ["--graph"];
    let manifest =
        PathBuf::from(env::var_os("SPLATIVERSE_ATTACHMENT").ok_or("set SPLATIVERSE_ATTACHMENT")?)
            .canonicalize()?;
    let attachment: Attachment = serde_json::from_slice(&fs::read(&manifest)?)?;
    let node = &attachment.scene;
    let parent = field(node, "parent")?;
    let provider = env::var_os("SPLATIVERSE_REGION_WORKER").map(PathBuf::from);
    let sampler = env::var_os("SPLATIVERSE_SAMPLE")
        .map(PathBuf::from)
        .or_else(|| provider.as_ref().map(|p| p.with_file_name("sample")));
    let mut surface = if inspect {
        None
    } else {
        let program = provider.ok_or("set SPLATIVERSE_REGION_WORKER")?;
        if program.canonicalize()? == env::current_exe()?.canonicalize()? {
            return Err("select the original surface provider as the region worker".into());
        }
        let mut command = Command::new(program);
        command.args(&args);
        if !args.iter().any(|s| s == parent)
            || args
                .iter()
                .any(|s| matches!(s.as_str(), "--quick" | "--surface-worker" | "--help"))
        {
            let status = command.status()?;
            std::process::exit(status.code().unwrap_or(1));
        }
        Some(command)
    };
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    let graph = attachment.graph(&input)?;
    let mut answer = Value::Null;
    if let Some(command) = &mut surface {
        // Only geographic reservations change the surface catalogue.
        let catalogue = match (&graph, attachment.ground_radius_m) {
            (Some(rows), Some(_)) => rows,
            _ => &input,
        };
        let base = request(command, catalogue)?;
        answer = serde_json::from_slice(&base)?;
        if graph.is_none() || answer["id"] != parent || !answer["scene"].is_string() {
            io::stdout().write_all(&base)?;
            return Ok(());
        }
        if !args.windows(2).any(|a| {
            a[0] == "--ray-forms"
                && a[1].lines().any(|line| {
                    line.starts_with("planet ")
                        && line.split_whitespace().any(|k| k == "placement-origin")
                })
        }) {
            return Err("Ray needs planet placement-origin".into());
        }
    }
    let graph = graph.ok_or("attachment belongs to another system")?;
    let sampler = sampler.ok_or("set SPLATIVERSE_SAMPLE")?;
    let pose: Value = serde_json::from_slice(&request(
        Command::new(sampler).args([field(node, "id")?, "0", "0", "0", "0", "0", parent]),
        &graph,
    )?)?;
    let placement = attachment.placement(&pose)?;
    if inspect {
        io::stdout().write_all(&graph)?;
        return Ok(());
    }
    let relative = attachment
        .assets
        .get(field(&pose, "asset")?)
        .ok_or("asset absent from local catalogue")?;
    let file = asset_path(manifest.parent().unwrap(), relative)?;
    answer["scene"] = json!(project(field(&answer, "scene")?, &placement, &file)?);
    if answer["said"].is_null() {
        answer["said"] = json!([]);
    }
    let unconfirmed = attachment.ground_radius_m.is_some()
        && answer["surfaceStream"]["groundReservations"]
            .as_u64()
            .unwrap_or(0)
            == 0;
    let messages = answer["said"]
        .as_array_mut()
        .ok_or("invalid surface messages")?;
    messages.push(json!(format!(
        "Attached {} to {parent} {placement}",
        field(&pose, "frame")?
    )));
    if unconfirmed {
        messages.push(json!(
            "The surface provider did not confirm a streamed ground reservation."
        ));
    }
    serde_json::to_writer(io::stdout(), &answer)?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("scene-attach: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> Attachment {
        serde_json::from_value(json!({
            "seed":42,
            "scene":{"id":"a","kind":"scene","parent":"p1","asset":"part/a",
                     "latitude":0,"longitude":180,"height":30},
            "assets":{"part/a":"a.inc"}
        }))
        .unwrap()
    }

    #[test]
    fn footprint_scales_once_and_requires_geographic_location() {
        let mut d = descriptor();
        let world = br#"{"kind":"star","seed":42}"#;
        d.scale = 2.5;
        d.ground_radius_m = Some(0.4);
        let bytes = d.graph(world).unwrap().unwrap();
        let scene: Value =
            serde_json::from_slice(bytes.split(|b| *b == b'\n').nth(1).unwrap()).unwrap();
        assert_eq!(scene["ground-radius"], 1.);
        d.ground_radius_m = Some(-1.);
        assert!(d.graph(world).is_err());
        d.ground_radius_m = Some(0.5);
        d.scene["latitude"] = Value::Null;
        assert!(d.graph(world).is_err());
    }

    #[test]
    fn graph_is_scoped_and_uses_logical_assets() {
        let d = descriptor();
        assert!(d.graph(br#"{"kind":"star","seed":7}"#).unwrap().is_none());
        let g = d.graph(br#"{"kind":"star","seed":42}"#).unwrap().unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(g.split(|b| *b == b'\n').nth(1).unwrap()).unwrap(),
            d.scene
        );
        assert!(d.graph(&g).is_err());
    }

    #[test]
    fn anchor_comes_from_the_resolver() {
        let mut d = descriptor();
        let mut pose = json!({"frame":"a","parent":"p1","asset":"part/a",
            "anchor":{"latitudeDeg":-90,"longitudeDeg":180,"heightM":36.75}});
        assert_eq!(
            d.placement(&pose).unwrap(),
            "(placement-origin -90 180 36.75 0 1)"
        );
        d.yaw = 15.;
        d.scale = 2.5;
        assert!(d.placement(&pose).unwrap().ends_with(" 15 2.5)"));
        d.terrain = Some("stable".into());
        assert!(d.placement(&pose).is_err());
        pose["shoreline"] = json!({"terrain":"stable"});
        assert!(d.placement(&pose).is_ok());
        pose["parent"] = json!("p2");
        assert!(d.placement(&pose).is_err());
        pose["parent"] = json!("p1");
        pose["asset"] = json!("part/b");
        assert!(d.placement(&pose).is_err());
        pose["asset"] = json!("part/a");
        pose["anchor"] = Value::Null;
        assert!(d.placement(&pose).is_err());
    }

    #[test]
    fn surface_is_preserved_and_cannot_be_attached_twice() {
        let scene = "(planet (seed 8))\n(camera (at 1 2 3))";
        let place = "(placement-origin 2 3 4 5 6)";
        let path = Path::new("asset.inc");
        let composed = project(scene, place, path).unwrap();
        assert_eq!(
            composed,
            format!("{scene}\n(planet {place})\n(include \"asset.inc\")\n")
        );
        for unavailable in [
            &composed[..],
            "(planet (ground off))",
            "(instance other)",
            "(lamp (at 1 2 3))",
        ] {
            assert!(project(unavailable, place, path).is_err());
        }
    }

    #[test]
    fn catalogue_stays_under_manifest_directory() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .canonicalize()
            .unwrap();
        assert!(asset_path(&root, Path::new("main.rs")).is_ok());
        assert!(asset_path(&root, Path::new("../Cargo.toml")).is_err());
        assert!(asset_path(&root, &root.join("main.rs")).is_err());
    }
}
