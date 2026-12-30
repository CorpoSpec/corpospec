//! Typed error surface for the validation pipeline.
//!
//! Validation layers accumulate per-file diagnostic strings and never abort
//! the run, so most fallible operations inside a layer are already caught
//! with `match`/`?` and re-emitted as an error message. `ValidationError`
//! exists so internal helpers that do need to surface a fault (registry
//! setup, schema compilation, frontmatter parsing) can do so with a typed
//! error and `?` rather than `.unwrap()` or ad-hoc wrapping.
//!
//! The runner boundary speaks `ValidationResult<T>` (aliased to
//! `Result<T, ValidationError>`); layers propagate typed errors with `?`.

use std::path::PathBuf;
use thiserror::Error;

/// Top-level error type for the validation pipeline.
#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("I/O error reading {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Bare IO — used by `#[from]` where `?` has no path context
    /// (nested `walkdir`, `read_dir` entries). Prefer [`Self::Io`] via
    /// [`ValidationError::io`] when the path is known.
    #[error("I/O error")]
    IoRaw(#[from] std::io::Error),

    #[error("YAML parse error in {path}")]
    Yaml {
        path: PathBuf,
        #[source]
        source: serde_yaml::Error,
    },

    #[error("JSON error")]
    Json(#[from] serde_json::Error),

    #[error("JSON Schema error: {0}")]
    Schema(String),

    #[error("Glob pattern error: {0}")]
    Glob(#[from] glob::PatternError),

    #[error("Regex compilation error")]
    Regex(#[from] regex::Error),

    #[error("{0}")]
    Other(String),
}

impl ValidationError {
    /// Convenience constructor for `Io` variants that attaches the failing
    /// path before the `io::Error` is dropped into the variant.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// Convenience constructor for `Yaml` variants.
    pub fn yaml(path: impl Into<PathBuf>, source: serde_yaml::Error) -> Self {
        Self::Yaml {
            path: path.into(),
            source,
        }
    }

    /// Convenience constructor for the `Other(String)` catch-all, used
    /// where a `bail!(...)` string was the clearest expression of the
    /// failure mode (missing dir, malformed period, etc.).
    pub fn msg(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }
}

pub type ValidationResult<T> = std::result::Result<T, ValidationError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_variant_display_includes_path() {
        let err = ValidationError::io(
            "fixture.yaml",
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        );
        assert!(format!("{err}").contains("fixture.yaml"));
        assert!(std::error::Error::source(&err).is_some());
    }
}
