//! Typed error surface for the `corpospec-tui` library.
//!
//! The TUI's fallible surface is small: terminal raw-mode toggling,
//! alt-screen enter/leave, crossterm event polling, and ratatui rendering
//! all surface as `std::io::Error`. A thin `TuiError` enum with a
//! `#[from]` bridge to `io::Error` replaces the previous `anyhow::Result`.
//! Callers in `corpospec-cli`'s binary continue to consume via `?` —
//! `anyhow::Error`'s blanket `From<E: Error>` impl lifts `TuiError` at
//! the binary boundary.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TuiError {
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
