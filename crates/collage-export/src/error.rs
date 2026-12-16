//! Fehler beim Export.

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("invalid export settings: {0}")]
    Invalid(String),
    #[error("the output file would overwrite an original image")]
    OverwritesSource,
    #[error("export cancelled")]
    Cancelled,
    #[error("cannot encode image: {0}")]
    Encode(String),
    #[error("cannot write file: {0}")]
    Io(#[from] std::io::Error),
}
