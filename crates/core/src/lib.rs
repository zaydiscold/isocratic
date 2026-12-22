//! Reads, integrates and quantitates chromatography data.
pub mod integrate;
pub mod io;
pub mod model;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
