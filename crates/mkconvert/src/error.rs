//! Errors of the fallible conversions.

/// What can go wrong when HTML is converted to Markdown.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The HTML nests elements deeper than the converter can follow.
    #[error("HTML elements are nested more than {limit} levels deep")]
    TooDeep {
        /// The deepest level that is converted.
        limit: usize,
    },
    /// The converter failed.
    #[error("HTML conversion failed: {0}")]
    Convert(#[from] std::io::Error),
}

/// Result with [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
