//! Typed error surface for the `corpospec-tui` library.
//!
//! Return a bounded diagnostic before entering the terminal for an unavailable
//! explicit review. Never copy plan contents or company fields to stderr.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TuiError {
    #[error(
        "Measures unavailable. Check the company and --measure-plan with corpospec report measures."
    )]
    Measures,
    /// Terminal IO failure (raw-mode toggle, alt-screen enter/leave,
    /// ratatui draw, crossterm event poll or read).
    #[error("terminal IO error")]
    Io(#[from] std::io::Error),
}

pub type TuiResult<T> = std::result::Result<T, TuiError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_display_stable() {
        let err: TuiError =
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, "boom").into();
        assert_eq!(format!("{err}"), "terminal IO error");
        // Source chain preserves the inner io::Error per `#[from]`.
        let src = std::error::Error::source(&err).expect("source chain present");
        assert!(src.to_string().contains("boom"));
    }
}
