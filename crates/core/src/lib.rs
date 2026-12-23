//! Reads, integrates and quantitates chromatography data.
pub mod calibrate;
pub mod demo;
pub mod engine;
pub mod fit;
pub mod identify;
pub mod integrate;
pub mod io;
pub mod model;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
