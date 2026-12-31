//! Compute assets available to a host. No device, world or viewer is opened here.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub struct Stage {
    pub family: &'static str,
    pub name: &'static str,
    pub target: &'static str,
    pub code: &'static [u8],
}
pub static STAGES: &[Stage] = include!(concat!(env!("OUT_DIR"), "/stages.rs"));

// Owner, native kernel family, and camera-independent output contract.
// Shared fields use the same binary. Placement and lighting stay with the host.
const PROVIDERS: &[(&str, &str, &str)] = &[
    ("plantae", "plantae", "primitives-poses-vertices"),
    ("botanist", "claims", "ground-claims"),
    ("lithos", "surface", "surface-moments-22f"),
    ("atmos", "volume", "extinction-per-m"),
    ("planet", "planet", "upper-transfer-veil-2f"),
    ("hydros", "hydros", "height-m-foam-ice"),
    ("orbis", "field", "gaussian-light-22f"),
    ("astra", "field", "gaussian-light-22f"),
    ("cosmos", "field", "gaussian-light-22f"),
    ("nebulae", "field", "gaussian-light-22f"),
    ("sonus", "acoustics", "stereo-24000-hz"),
];

pub fn catalogue() -> Value {
    let mut entries = Vec::new();
    if !STAGES.is_empty() {
        for &(owner, kernel, output) in PROVIDERS {
            let stages: Vec<_> = STAGES
                .iter()
                .filter(|s| s.family == kernel)
                .map(|s| {
                    json!({"name":s.name,"target":s.target,"bytes":s.code.len(),
                                "sha256":format!("{:x}",Sha256::digest(s.code))})
                })
                .collect();
            if kernel == "planet" && stages.is_empty() {
                continue;
            }
            assert!(!stages.is_empty(), "missing stages for {owner}");
            entries.push(json!({"owner":owner,"kernel":kernel,"output":output,"stages":stages}));
        }
    }
    json!({"format":"studies.compute/1","providers":entries})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graph_assets() {
        let list = catalogue();
        let entries = list["providers"].as_array().unwrap();
        if STAGES.is_empty() {
            assert!(entries.is_empty());
            return;
        }
        let planet = STAGES.iter().any(|s| s.name == "planet");
        assert_eq!(entries.len(), 10 + usize::from(planet));
        assert_eq!(STAGES.len(), 17 + usize::from(planet));
        assert_eq!(entries.iter().any(|p| p["owner"] == "planet"), planet);
        for stage in STAGES {
            assert!(stage.code.starts_with(&0x07230203u32.to_le_bytes()));
            assert!(entries.iter().any(|p| p["stages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["name"] == stage.name)));
        }
    }
}
