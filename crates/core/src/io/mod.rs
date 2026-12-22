//! File readers. Every reader checks bounds and reports what is wrong with a file.
pub mod chemstation;
pub mod chemstation_report;
pub mod netcdf;
pub mod table;

#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    /// The file is not the format this reader handles.
    NotThisFormat(String),
    /// The file is the right format but is cut short or inconsistent.
    Damaged(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NotThisFormat(m) => write!(f, "not this format: {m}"),
            ReadError::Damaged(m) => write!(f, "damaged file: {m}"),
        }
    }
}
impl std::error::Error for ReadError {}
