//! Typed error surface for the `corpospec-bridge` library.
//!
//! Callers (cli, tui) bubble these into `anyhow::Error` at the binary
//! boundary via `thiserror`'s blanket `From<E: Error>` bridge.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("Provide a completed financials/model or financials/actuals statement.")]
    ModelNotFound,

    #[error("{0}")]
    InvalidData(&'static str),

    #[error("Could not read the company directory.")]
    Directory(#[from] std::io::Error),

    /// `glob::glob()` rejected the pattern constructed from the
    /// corpospec root path.
    #[error("invalid glob pattern '{pattern}'")]
    GlobPattern {
        pattern: String,
        #[source]
        source: glob::PatternError,
    },

    /// `glob::glob()` returned a pattern match iterator that yielded
    /// an `Err` on a specific entry (permission / IO issue).
    #[error("glob entry read failed")]
    GlobEntry(#[from] glob::GlobError),
}

pub type BridgeResult<T> = std::result::Result<T, BridgeError>;
