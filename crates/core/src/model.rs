//! Shared data types. Times are minutes and areas are signal units times seconds, unless a run is
//! measured along something else, such as millilitres. Then `Signal::axis` says so.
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
    /// Which part of the spectra this trace was taken from, when it was not recorded by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<Band>,
}

/// A stretch of wavelengths whose mean makes a trace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    /// The middle, in nm.
    pub nm: f64,
    /// From one end to the other, in nm.
    #[serde(default = "usual_width")]
    pub width: f64,
    /// Chosen while reading, because the file holds no trace of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
}
fn usual_width() -> f64 {
    4.0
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
    /// The time of every row, where the detector changed its pace. Empty when `step_min` tells.
    #[serde(skip)]
    pub at: Vec<f64>,
    /// The wavelength of every column, where the diodes do not stand at even steps. Empty when
    /// `step_nm` tells.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nms: Vec<f64>,
}

impl Spectra {
    pub fn time(&self, i: usize) -> f64 {
        self.at.get(i).copied().unwrap_or(self.start_min + i as f64 * self.step_min)
    }
    pub fn nm(&self, j: usize) -> f64 {
        // 210.21 and 73 make 283.21, and not 283.21000000000004.
        self.nms.get(j).copied().unwrap_or_else(|| ((self.start_nm + j as f64 * self.step_nm) * 1e6).round() / 1e6)
    }
    /// Where a wavelength falls among the columns, counted from 0. Between two of them it is a fraction.
    pub fn column(&self, nm: f64) -> f64 {
        if self.nms.len() < 2 {
            return (nm - self.start_nm) / self.step_nm;
        }
        let i = self.nms.partition_point(|x| *x <= nm).clamp(1, self.nms.len() - 1);
        (i - 1) as f64 + (nm - self.nms[i - 1]) / (self.nms[i] - self.nms[i - 1])
    }
    /// The row nearest to a time.
    pub fn row_at(&self, t: f64) -> usize {
        let last = self.times.saturating_sub(1);
        if self.at.is_empty() {
            return (((t - self.start_min) / self.step_min).round().max(0.0) as usize).min(last);
        }
        let i = self.at.partition_point(|x| *x < t).min(last);
        if i > 0 && t - self.at[i - 1] <= self.at[i] - t { i - 1 } else { i }
    }
    /// The wavelength nearest to one asked for.
    pub fn column_at(&self, nm: f64) -> usize {
        (self.column(nm).round().max(0.0) as usize).min(self.wavelengths.saturating_sub(1))
    }
    pub fn row(&self, i: usize) -> &[f32] {
        &self.values[i * self.wavelengths..(i + 1) * self.wavelengths]
    }
}

impl Signal {
    pub fn time(&self, i: usize) -> f64 {
        self.start_min + i as f64 * self.step_min
    }

    /// What the run is measured along, as it stands behind a number.
    pub fn along(&self) -> &str {
        self.axis.as_deref().unwrap_or("min")
    }

    /// What makes an area out of signal times step: seconds in a minute, and nothing for a volume.
    pub fn area_factor(&self) -> f64 {
        if self.axis.is_some() { 1.0 } else { 60.0 }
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

/// Something the instrument did at one moment of the run, counted along the same axis as the signals.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub at: f64,
    /// "injection" or "fraction".
    pub kind: String,
    /// The name of the fraction that starts here.
    pub text: String,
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
    /// Where the sample went in and where each fraction starts, when the file tells.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// Further files of the same injection, such as other wavelengths.
    #[serde(default)]
    pub also: Vec<Part>,
    /// Which injection of an archive that holds a whole sequence, counted from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub injection: Option<usize>,
    /// Files in the same folder that hold something of this run no reader here shows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<String>,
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
