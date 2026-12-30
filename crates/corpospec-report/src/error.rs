//! Typed error surface for the `corpospec-report` library.
//!
//! The report library's callers (`corpospec-cli`, `corpospec-validate`,
//! `corpospec-bridge`, its own `main.rs` binary) all speak `anyhow::Error`
//! at the boundary — `ReportError` bridges via `thiserror`'s blanket
//! `From<E: Error>` impl on `anyhow::Error`.

use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReportError {
    /// IO failure with the path we were acting on. Used for explicit
    /// `read`/`write`/`create_dir` sites where preserving the path helps
    /// the operator diagnose the failure.
    #[error("{operation} failed for {path}")]
    Io {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Bare IO error — used by `#[from]` where the raw `?` has no path
    /// context (nested `walkdir`, `read_dir` entries). Prefer [`Self::Io`]
    /// via [`ReportError::io`] when the path is known.
    #[error("I/O error")]
    IoRaw(#[from] std::io::Error),

    /// YAML parse failure tied to a specific file.
    #[error("parsing YAML from {path}")]
    Yaml {
        path: PathBuf,
        #[source]
        source: serde_yaml::Error,
    },

    /// JSON serialize/deserialize failure.
    #[error("JSON error")]
    Json(#[from] serde_json::Error),

    /// Regex pattern compilation failed — always a programming error
    /// for static patterns, but surfaced typed so the caller can still
    /// match on it.
    #[error("regex compilation failed")]
    Regex(#[from] regex::Error),

    /// Glob pattern construction failed.
    #[error("invalid glob pattern")]
    Glob(#[from] glob::PatternError),

    /// `typst compile` exited non-zero. `stderr` holds the truncated
    /// command output for operator diagnosis.
    #[error("typst compile failed:\n{stderr}")]
    TypstCompile { stderr: String },

    /// Catch-all for domain errors that were expressed as `bail!(...)`
    /// strings before the conversion (invalid period spec, missing
    /// template/fonts dir, missing root, etc.). Keeps the original
    /// error message intact.
    #[error("{0}")]
    Message(String),
}

impl ReportError {
    pub fn io(operation: &'static str, path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            operation,
            path: path.into(),
            source,
        }
    }

    pub fn yaml(path: impl Into<PathBuf>, source: serde_yaml::Error) -> Self {
        Self::Yaml {
            path: path.into(),
            source,
        }
    }

    pub fn msg(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}

pub type ReportResult<T> = std::result::Result<T, ReportError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_contextual_display_contains_path_and_operation() {
        let err = ReportError::io(
            "reading",
            PathBuf::from("/tmp/foo.yaml"),
            std::io::Error::new(std::io::ErrorKind::NotFound, "no such file"),
        );
        let msg = format!("{err}");
        assert!(msg.contains("reading"), "operation missing: {msg}");
        assert!(msg.contains("/tmp/foo.yaml"), "path missing: {msg}");
    }

    #[test]
    fn yaml_constructor_preserves_source_chain() {
        let path = PathBuf::from("/tmp/bad.yaml");
        // Force a YAML parse error by feeding an invalid document.
        let source =
            serde_yaml::from_str::<i32>(": : invalid").expect_err("invalid yaml must not parse");
        let err = ReportError::yaml(path.clone(), source);
        let msg = format!("{err}");
        assert!(msg.contains("/tmp/bad.yaml"));
        assert!(
            std::error::Error::source(&err).is_some(),
            "yaml source chain must be preserved"
        );
    }
}
