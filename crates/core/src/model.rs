//! Shared data types. Times are minutes, areas are signal units times seconds.
use serde::{Deserialize, Serialize};

/// One evenly sampled detector trace.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Signal {
    pub name: String,
    pub units: String,
    /// Time of the first point, in minutes.
    pub start_min: f64,
    /// Spacing between points, in minutes.
    pub step_min: f64,
    pub values: Vec<f64>,
}

impl Signal {
    pub fn time(&self, i: usize) -> f64 {
        self.start_min + i as f64 * self.step_min
    }
}

/// A peak as the instrument's own software reported it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VendorPeak {
    pub number: u32,
    pub retention_min: f64,
    /// Baseline codes, for example "BB" or "VB".
    pub kind: String,
    pub width_min: f64,
    pub area: f64,
    pub height: f64,
    pub area_percent: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VendorSignal {
    pub description: String,
    pub peaks: Vec<VendorPeak>,
}
