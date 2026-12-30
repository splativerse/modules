//! Export one inspected square as local Ray objects. Read the JSON from
//! patch/review.py --json on stdin. The output directory must be new.
use serde_json::{json, Value};
use std::{env, error::Error, fs, io, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn number(field: &Value) -> Result<f64> {
    field
        .as_f64()
        .ok_or_else(|| "missing numeric patch field".into())
}

fn id(field: &Value) -> Result<u64> {
    Ok(field.as_str().ok_or("expected decimal ID")?.parse()?)
}

struct Scene {
    instances: String,
    exported: Vec<Value>,
    refused: Vec<Value>,
    closeups: Vec<(String, String)>,
}

impl Scene {
    fn mesh(&mut self, dir: &Path, kind: &str, row: &Value, mesh: (String, String)) -> Result<()> {
        let name = format!("{kind}-{}", id(&row["id"])?);
        let (obj, mtl) = mesh;
        let triangles = obj.lines().filter(|s| s.starts_with("f ")).count();
        // The graph uses east and north from the southwest corner. Ray uses
        // east, up and south. Rebase to the centre of a flat tangent plane.
        let x = number(&row["x"])? - 0.5;
        let z = 0.5 - number(&row["y"])?;
        fs::write(dir.join(format!("{name}.mtl")), mtl)?;
        fs::write(
            dir.join(format!("{name}.obj")),
            format!("mtllib {name}.mtl\n{obj}"),
        )?;
        // Let the renderer sample mineral grains independently of the
        // tessellation. Per-triangle flecks become conspicuous in macro views.
        let material = if kind == "stone" {
            "granite"
        } else {
            "file-materials"
        };
        self.instances.push_str(&format!(
            "(obj-mesh {name} \"{name}.obj\")\n(instance {name} (at {x} 0 {z}) {material})\n"
        ));
        self.exported
            .push(json!({"object":name,"id":row["id"],"position":[x,0,z],"triangles":triangles}));
        Ok(())
    }

    fn camera(&mut self, name: &str, [x, y, z]: [f64; 3], span: f64) {
        self.closeups.push((
            name.into(),
            format!(
                "(camera (at {} {} {}) (target {x} {y} {z}))\n(render (focal-length 55))",
                x + 0.25 * span,
                y + 0.82 * span,
                z + span
            ),
        ));
    }
}

fn main() -> Result<()> {
    let dir = env::args_os().nth(1).ok_or("pass a new scene directory")?;
    let dir = Path::new(&dir);
    let sample: Value = serde_json::from_reader(io::stdin().lock())?;
    let site = &sample["targets"][0];
    let flora = &site["plantae.flower-height"]["patch"];
    let stones = &site["lithos.fragments"]["patch"];
    let roots = &site["botanist.established"]["patch"]["decisions"];
    let finish = &site["materia.ground-roughness"]["patch"]["finish"];
    let dry = number(&finish["source_roughness"])?;
    let wet = number(&finish["roughness"])?;
    let growth = plantae::grow(id(&flora["seed"])?, number(&flora["inputs"]["moisture"])?);
    if json!(growth) != flora["growth"] {
        return Err("growth differs from sample, check generator revision".into());
    }
    let fragments = lithos::scatter(
        id(&stones["seed"])?,
        number(&stones["inputs"]["mineral"])?,
        number(&stones["inputs"]["moisture"])?,
    );
    let decisions = stones["decisions"]
        .as_array()
        .ok_or("missing fragment decisions")?;
    let trials = roots.as_array().ok_or("missing placement decisions")?;
    if fragments.len() != decisions.len() || trials.len() > 64 {
        return Err("unexpected patch budget".into());
    }
    let mut scene = Scene {
        instances: String::new(),
        exported: vec![],
        refused: vec![],
        closeups: vec![],
    };
    fs::create_dir(dir)?;
    for (fragment, row) in fragments.iter().zip(decisions) {
        if fragment.id != id(&row["id"])?
            || row["admitted"] != fragment.admitted
            || fragment.radius_m != number(&row["radius_m"])?
            || fragment.burial_m != number(&row["burial_m"])?
            || fragment.fracture_relief != number(&row["fracture_relief"])?
            || fragment.rounding != number(&row["rounding"])?
            || fragment.x != number(&row["x"])?
            || fragment.y != number(&row["y"])?
        {
            return Err("fragment differs from sample, check generator revision".into());
        }
        if !fragment.admitted {
            scene
                .refused
                .push(json!({"id":row["id"],"reason":row["reason"]}));
            continue;
        }
        scene.mesh(dir, "stone", row, lithos::mesh::wavefront(fragment))?;
        if scene.closeups.is_empty() {
            scene.camera(
                "stone",
                [fragment.x - 0.5, fragment.radius_m, 0.5 - fragment.y],
                (6. * fragment.radius_m).max(0.05),
            );
        }
    }
    for row in trials {
        if !row["admitted"].as_bool().ok_or("missing plant decision")? {
            scene
                .refused
                .push(json!({"id":row["id"],"reason":row["reason"]}));
            continue;
        }
        let flower = row["flower"].as_bool().ok_or("missing plant form")?;
        scene.mesh(
            dir,
            if flower { "flower" } else { "tuft" },
            row,
            plantae::mesh::wavefront(id(&row["id"])?, &growth, flower),
        )?;
        if flower && !scene.closeups.iter().any(|(k, _)| k == "flower") {
            let [east, north, h] = growth.flower_tip_m;
            scene.camera(
                "flower",
                [
                    number(&row["x"])? - 0.5 + east,
                    h,
                    0.5 - number(&row["y"])? - north,
                ],
                growth.bloom_size_m * 5.,
            );
        }
    }
    let wide = "(camera (at -0.72 0.79 1.25) (target -0.05 0.14 0))\n(render (focal-length 36))";
    let save = |name: &str, camera: &str, objects: &str, elevation: u8, roughness: f64| {
        // Noise is diffuse in Ray. Record the roughness request, keeping
        // the palette fixed so the comparison exposes unsupported response.
        fs::write(dir.join(format!("{name}.scene")),format!("(physics off)
{camera}
(sun (azimuth 310) (elevation {elevation}) (intensity 1.4) (ambient 0.24))
(background 0.20 0.28 0.34)
(material granite (type granite) (rgb 0.22 0.19 0.18) (color2 0.55 0.46 0.39) (scale 1600))
(material soil (type noise) (rgb 0.12 0.073 0.031) (color2 0.22 0.145 0.082) (scale 42) (roughness {roughness}))
(floor (y 0) soil)
{objects}"))
    };
    save("patch", wide, &scene.instances, 48, wet)?;
    save("repeat", wide, &scene.instances, 48, wet)?;
    save("source", wide, &scene.instances, 48, dry)?;
    save("ground", wide, "", 48, wet)?;
    save("grazing", wide, &scene.instances, 12, wet)?;
    for (name, camera) in &scene.closeups {
        save(name, camera, &scene.instances, 48, wet)?;
    }
    let trace = json!({"frame":sample["frame"],"metres":sample["metres"],"exported":scene.exported,
        "refused":scene.refused,"finish":finish});
    fs::write(dir.join("trace.json"), serde_json::to_vec_pretty(&trace)?)?;
    Ok(())
}
