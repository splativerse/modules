//! Link the selected providers through a single Rust runtime.
#[cfg(feature = "patch")]
pub use patch::{patch_evaluate, patch_release};
#[cfg(feature = "biosphere")]
mod biosphere;
#[cfg(feature = "habitat")]
mod habitat;
#[cfg(any(feature = "biosphere", feature = "habitat"))]
mod text;
