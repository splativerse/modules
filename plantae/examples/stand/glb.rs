//! Indexed, double-sided vertex colours and shared instance poses.
use super::geometry::Batch;
use glam::Vec3;
use serde_json::{json, Value};

#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffer {
    fn append(
        &mut self,
        words: impl Iterator<Item = u32>,
        component: u32,
        shape: &str,
        n: usize,
    ) -> usize {
        let offset = self.bytes.len();
        self.bytes.extend(words.flat_map(u32::to_le_bytes));
        let i = self.views.len();
        self.views
            .push(json!({"buffer":0,"byteOffset":offset,"byteLength":self.bytes.len()-offset}));
        self.accessors
            .push(json!({"bufferView":i,"componentType":component,"count":n,"type":shape}));
        i
    }
    fn vectors(&mut self, v: &[Vec3]) -> usize {
        self.append(
            v.iter().flat_map(|p| p.to_array().map(f32::to_bits)),
            5126,
            "VEC3",
            v.len(),
        )
    }
}

pub fn encode(batches: &[Batch]) -> Vec<u8> {
    let mut buffer = Buffer::default();
    let mut nodes = vec![];
    let mut meshes = vec![];
    for batch in batches {
        let m = &batch.mesh;
        let position = buffer.vectors(&m.points);
        buffer.accessors[position]["min"] = json!(m
            .points
            .iter()
            .copied()
            .reduce(Vec3::min)
            .unwrap()
            .to_array());
        buffer.accessors[position]["max"] = json!(m
            .points
            .iter()
            .copied()
            .reduce(Vec3::max)
            .unwrap()
            .to_array());
        let color = buffer.vectors(&m.colors);
        let indices = buffer.append(
            m.triangles.iter().flatten().copied(),
            5125,
            "SCALAR",
            m.triangles.len() * 3,
        );
        meshes.push(json!({"primitives":[{"attributes":{"POSITION":position,"COLOR_0":color},"indices":indices,"material":0}]}));
        let mut node = json!({"mesh":nodes.len()});
        if let [(pos, rot)] = batch.poses.as_slice() {
            node["translation"] = json!(pos.to_array());
            node["rotation"] = json!(rot.to_array());
        } else {
            let t = buffer.vectors(&batch.poses.iter().map(|p| p.0).collect::<Vec<_>>());
            let q = buffer.append(
                batch
                    .poses
                    .iter()
                    .flat_map(|p| p.1.to_array().map(f32::to_bits)),
                5126,
                "VEC4",
                batch.poses.len(),
            );
            node["extensions"] =
                json!({"EXT_mesh_gpu_instancing":{"attributes":{"TRANSLATION":t,"ROTATION":q}}});
        }
        nodes.push(node);
    }
    let mut scene = json!({"asset":{"version":"2.0","generator":"Splativerse Plantae"},
        "scene":0,"scenes":[{"nodes":(0..nodes.len()).collect::<Vec<_>>()}],
        "nodes":nodes,"meshes":meshes,
        "materials":[{"doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0.85}}],
        "buffers":[{"byteLength":buffer.bytes.len()}],"bufferViews":buffer.views,"accessors":buffer.accessors});
    if batches.iter().any(|b| b.poses.len() > 1) {
        scene["extensionsUsed"] = json!(["EXT_mesh_gpu_instancing"]);
        scene["extensionsRequired"] = scene["extensionsUsed"].clone();
    }
    let mut header = serde_json::to_vec(&scene).unwrap();
    header.resize(header.len().div_ceil(4) * 4, b' ');
    let mut bytes = b"glTF".to_vec();
    bytes.extend(2_u32.to_le_bytes());
    bytes.extend(((28 + header.len() + buffer.bytes.len()) as u32).to_le_bytes());
    for (tag, data) in [(b"JSON", header), (b"BIN\0", buffer.bytes)] {
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(tag);
        bytes.extend(data);
    }
    bytes
}
