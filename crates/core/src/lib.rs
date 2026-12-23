//! Reads, integrates and quantitates chromatography data.
pub mod calibrate;
pub mod demo;
pub mod engine;
pub mod export;
pub mod fit;
pub mod identify;
pub mod integrate;
pub mod io;
pub mod model;
pub mod spectra;
pub mod steady;
pub mod together;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
