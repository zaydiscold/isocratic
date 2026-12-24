//! Reads, integrates and quantitates chromatography data.
pub mod assay;
pub mod calibrate;
pub mod demo;
pub mod engine;
pub mod export;
pub mod fit;
pub mod identify;
pub mod integrate;
pub mod io;
pub mod model;
pub mod plan;
pub mod related;
pub mod spectra;
pub mod steady;
mod sums;
mod xlsx;
pub mod together;
pub mod two;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
