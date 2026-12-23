//! Shared data types. Times are minutes, areas are signal units times seconds.
use serde::{Deserialize, Serialize};

/// One evenly sampled detector trace.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Signal {
    pub name: String,
    pub units: String,
    /// Time of the first point, in minutes.
    pub start_min: f64,
    /// Spacing between points, in minutes.
    pub step_min: f64,
    pub values: Vec<f64>,
    /// Stretches where the file holds no points, from and to in minutes. The values there are a
    /// straight line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<[f64; 2]>,
    /// The instrument software's own peaks on this trace, when they came with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vendor: Vec<VendorPeak>,
    /// What the run is measured along when that is not minutes, for example "ml" for a column run
    /// by volume. Everything named `_min` then counts in this unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<String>,
}

/// A whole spectrum for every moment, as a diode-array detector records it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Spectra {
    pub units: String,
    pub start_min: f64,
    pub step_min: f64,
    /// Number of moments.
    pub times: usize,
    pub start_nm: f64,
    pub step_nm: f64,
    /// Number of wavelengths.
    pub wavelengths: usize,
    /// `times` rows of `wavelengths` values each. Long, so it stays inside the engine.
    #[serde(skip)]
    pub values: Vec<f32>,
}

impl Signal {
    pub fn time(&self, i: usize) -> f64 {
        self.start_min + i as f64 * self.step_min
    }
}

/// What the file itself says about the sample, for a method to start from.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hints {
    /// "standard", "check", "blank" or "sample".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dilution: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub file: String,
    pub sha256: String,
}

/// One injection: where it came from and every trace it holds.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Run {
    pub id: u32,
    pub file: String,
    /// SHA-256 of the exact bytes that were opened.
    pub sha256: String,
    pub format: String,
    pub sample: String,
    pub acquired: String,
    pub operator: String,
    pub method: String,
    pub signals: Vec<Signal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectra: Option<Spectra>,
    /// Further files of the same injection, such as other wavelengths.
    #[serde(default)]
    pub also: Vec<Part>,
    /// What had to be assumed, filled in or left out to read the file, in plain words.
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub hints: Hints,
}

/// A peak as the instrument's own software reported it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct VendorPeak {
    pub number: u32,
    pub retention_min: f64,
    /// Baseline codes, for example "BB" or "VB".
    pub kind: String,
    pub width_min: f64,
    pub area: f64,
    pub height: f64,
    pub area_percent: f64,
    /// Where it drew the baseline: time in minutes and level, at the start and at the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<[[f64; 2]; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VendorSignal {
    pub description: String,
    pub peaks: Vec<VendorPeak>,
}
