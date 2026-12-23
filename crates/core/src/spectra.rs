//! Diode-array spectra: the picture, one spectrum, one wavelength, and whether a peak is even.
use crate::engine::Engine;
use serde_json::Value;

/// Answers the operations of this part, or nothing when `op` is not one of them.
pub fn call(_engine: &mut Engine, _op: &str, _params: &Value, _data: &[u8]) -> Option<Result<Value, String>> {
    None
}
